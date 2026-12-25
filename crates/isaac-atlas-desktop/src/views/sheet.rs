//! 数据工作台。滚动范围只覆盖数据行，表头和提交栏保留在视口中。
use crate::{
    app_state::{ActiveTab, WorkshopSubTab},
    style::Palette,
    ui::AtlasApp,
    views::{pages::*, studio::*},
};
use gpui_kit::{component::input::Input, prelude::*, *};
use isaac_atlas_core::{workbench::counters, CHALLENGES};

#[derive(Clone)]
struct Record {
    id: u32,
    title: String,
    group: String,
    old: i64,
    new: i64,
    editable: bool,
    goal: Option<u32>,
    reward: Option<u32>,
}

impl AtlasApp {
    fn records(&self, filter: &str) -> Vec<Record> {
        let mut data = vec![];
        let Some(s) = &self.state.active_snapshot else {
            return data;
        };
        let patch = &self.state.editor_patch;
        match self.pages.sheet {
            0 => {
                let stats = self.state.effective_stats();
                for d in counters() {
                    let id = d.id;
                    let Some(&raw) = s.event_counters.get(id as usize) else {
                        continue;
                    };
                    let mut old = raw as i64;
                    let new = match id {
                        20 => stats.shop_donation_coins as i64,
                        21 => stats.eden_tokens as i64,
                        22 => {
                            old = s.stats.win_streak as i64;
                            stats.win_streak as i64
                        }
                        23 => stats.best_streak as i64,
                        115 => stats.greed_donation_coins as i64,
                        _ => patch.counters.get(&id).copied().unwrap_or(raw) as i64,
                    };
                    data.push(Record {
                        id,
                        title: d.name.clone(),
                        group: d.group.clone(),
                        old,
                        new,
                        editable: d.editable || matches!(id, 20..=23 | 115),
                        goal: d.goal.filter(|_| d.editable),
                        reward: d.achievement.filter(|_| d.editable),
                    });
                }
                data.sort_by_key(|r| (!r.editable, !matches!(r.id, 20..=23 | 115), r.id));
            }
            1 => {
                for a in &self.state.catalog.achievements {
                    data.push(Record {
                        id: a.id,
                        title: a.name_zh.clone(),
                        group: a.unlock_method_zh.clone(),
                        old: s.is_achievement_unlocked(a.id) as i64,
                        new: self.state.effective_achievement(a.id) as i64,
                        editable: true,
                        goal: None,
                        reward: None,
                    });
                }
            }
            2 => {
                for a in &self.state.catalog.items {
                    data.push(Record {
                        id: a.id,
                        title: a.name_zh.clone(),
                        group: format!(
                            "{} · {}",
                            Palette::quality_label(a.quality_rep_plus),
                            a.item_type
                        ),
                        old: s.is_item_collected(a.id) as i64,
                        new: self.state.effective_item_collected(a.id) as i64,
                        editable: true,
                        goal: None,
                        reward: None,
                    });
                }
            }
            _ => {
                for a in CHALLENGES {
                    data.push(Record {
                        id: a.id,
                        title: a.name_zh.into(),
                        group: a.reward_zh.into(),
                        old: s.completed_challenges.contains(&a.id) as i64,
                        new: self.state.effective_challenge_completed(a.id) as i64,
                        editable: true,
                        goal: None,
                        reward: None,
                    });
                }
            }
        }
        let query = filter.trim().to_lowercase();
        data.retain(|r| {
            (!self.pages.only_changes || r.old != r.new)
                && (query.is_empty()
                    || format!(
                        "{} {} {} {} {}",
                        r.id,
                        r.title,
                        r.group,
                        if r.editable { "可编辑" } else { "只读" },
                        if self.pages.sheet == 0 {
                            counters()[r.id as usize].symbol.as_str()
                        } else {
                            ""
                        }
                    )
                    .to_lowercase()
                    .contains(&query))
        });
        data
    }
    fn apply_value(&mut self, ids: &[u32], value: i64) {
        if !self
            .state
            .active_snapshot
            .as_ref()
            .is_some_and(|s| s.layout.writable())
        {
            self.studio_error("请载入可编辑的忏悔+ 存档");
            return;
        }
        if ids.is_empty() {
            self.studio_error("请先勾选需要修改的行");
            return;
        }
        for &k in ids {
            let (lo, hi) = if self.pages.sheet > 0 {
                (0, 1)
            } else {
                match k {
                    22 => (-(i32::MAX as i64), i32::MAX as i64),
                    20 => (0, 999),
                    115 => (0, 1000),
                    _ => (0, i32::MAX as i64),
                }
            };
            if !(lo..=hi).contains(&value) {
                self.studio_error(format!(
                    "编号 {k} 的取值范围为 {lo} 到 {hi}，本次未改动任何行。"
                ));
                return;
            }
        }
        for &k in ids {
            match self.pages.sheet {
                0 => match k {
                    20 => self.state.set_draft_shop_donation(value as u32),
                    21 => self.state.set_draft_eden_tokens(value as u32),
                    22 => self.state.set_draft_win_streak(value as i32),
                    23 => self.state.set_draft_best_streak(value as u32),
                    115 => self.state.set_draft_greed_donation(value as u32),
                    _ => {
                        let Some(s) = self.state.active_snapshot.as_ref() else {
                            return;
                        };
                        if s.event_counters.get(k as usize) == Some(&(value as u32)) {
                            self.state.editor_patch.counters.remove(&k);
                        } else {
                            self.state.editor_patch.counters.insert(k, value as u32);
                        }
                    }
                },
                1 => self.state.set_draft_achievement(k, value != 0),
                2 => {
                    if self.state.effective_item_collected(k) != (value != 0) {
                        self.state.toggle_draft_item_collected(k);
                    }
                }
                _ => {
                    if self.state.effective_challenge_completed(k) != (value != 0) {
                        self.state.toggle_draft_challenge(k);
                    }
                }
            }
        }
        self.pages.editing = None;
        self.state.pending_write = None;
        self.state.editor_feedback = None;
        self.studio.preview_page = 0;
    }
    pub fn commit_bar(&self, p: Palette, cx: &mut Context<Self>, review: bool) -> AnyElement {
        let count = self.state.editor_patch.change_count();
        let locked = self.state.isaac_running
            || !self
                .state
                .active_snapshot
                .as_ref()
                .is_some_and(|s| s.layout.writable());
        let flag = if self.state.isaac_running {
            "游戏运行中"
        } else if self.state.active_snapshot.is_none() {
            "未载入存档"
        } else if locked {
            "只读布局"
        } else if self.state.merge_draft {
            "合并副本"
        } else {
            "已启用备份"
        };
        let mut out = row()
            .w_full()
            .flex_shrink_0()
            .bg(p.card)
            .rounded(px(14.))
            .px(px(14.))
            .py(px(8.))
            .child(div().w(px(7.)).h(px(7.)).rounded(px(999.)).bg(if locked {
                p.warning
            } else {
                p.success
            }))
            .child(label(p, flag))
            .child(
                div()
                    .flex_1()
                    .font_family(crate::design::tokens::FONT_MONO)
                    .font_features(crate::design::tabular_nums())
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(format!("待提交 {count} 项")),
            );
        if self.state.active_snapshot.is_none() {
            return out
                .child(act(
                    p,
                    cx,
                    "sheet-import",
                    "载入存档",
                    true,
                    |a, _, cx| a.open_file_picker(cx),
                ))
                .into_any_element();
        }
        if count == 0 {
            return out
                .child(label(p, "改动先记入草稿，确认后写入"))
                .into_any_element();
        }
        out = out
            .child(act(p, cx, "bar-reset", "撤销全部", false, |a, _, _| {
                a.state.editor_patch.clear();
                a.pages.review = false;
                a.state.pending_write = None;
                a.state.merge_draft = false;
                a.state.editor_feedback = None;
                a.pages.editing = None;
            }))
            .child(act(
                p,
                cx,
                "bar-review",
                if review {
                    "返回表格"
                } else {
                    "查看变更"
                },
                review,
                move |a, _, _| {
                    a.pages.review = !review;
                    a.state.pending_write = None;
                    a.state.editor_feedback = None;
                    a.studio.preview_page = 0;
                    if review {
                        a.state.workshop_tab = WorkshopSubTab::Advanced;
                    }
                },
            ));
        if !locked {
            if self.state.pending_write.is_some() {
                out = out.child(label(p, "请在预览中核对文件和差异"));
            } else {
                out = out.child(act(
                    p,
                    cx,
                    "bar-copy",
                    "另存副本",
                    self.state.merge_draft,
                    |a, _, cx| a.open_save_as_picker(cx),
                ));
                if !self.state.merge_draft {
                    out = out.child(act(p, cx, "bar-write", "预览提交", true, |a, _, _| {
                        if let Some(f) = a.state.active_save_path.clone() {
                            a.state
                                .commit_editor_patch_to_path(&f, true, "工作台提交前备份");
                        }
                    }));
                }
            }
        }
        out.into_any_element()
    }
    pub fn data_sheet(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.state.active_snapshot.is_none() {
            return surface(p)
                .flex_1()
                .justify_center()
                .items_center()
                .child(heading(p, "载入存档，开始编辑"))
                .child(label(
                    p,
                    "可拖入 DAT 文件或从本机槽位选择。只读布局仍可查看数值。",
                ))
                .into_any_element();
        }
        let writable = self
            .state
            .active_snapshot
            .as_ref()
            .is_some_and(|s| s.layout.writable());
        let kind = self.pages.sheet;
        let mut tools = row();
        for (i, name) in ["事件计数", "成就", "道具收集", "挑战"].iter().enumerate() {
            tools = tools.child(choice(
                p,
                cx,
                format!("sheet-tab{i}"),
                *name,
                kind == i,
                move |a, w, cx| {
                    a.pages.sheet = i;
                    a.pages.selected.clear();
                    a.pages.sheet_page = 0;
                    a.pages.editing = None;
                    a.pages.only_changes = false;
                    a.sheet_search.update(cx, |v, c| v.set_value("", w, c));
                },
            ));
        }
        tools = tools
            .child(choice(
                p,
                cx,
                "go-matrix",
                "角色标记",
                false,
                |a, _, _| {
                    a.state.active_tab = ActiveTab::Characters;
                    a.pages.character_notes = false;
                },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(136.))
                    .child(Input::new(&self.sheet_search).cleanable(true)),
            )
            .child(choice(
                p,
                cx,
                "only-changed",
                "只看改动",
                self.pages.only_changes,
                |a, _, _| {
                    a.pages.only_changes = !a.pages.only_changes;
                    a.pages.selected.clear();
                    a.pages.editing = None;
                    a.pages.sheet_page = 0;
                },
            ));
        let rows = self.records(self.sheet_search.read(cx).value().as_ref());
        let ids = rows
            .iter()
            .filter(|r| r.editable)
            .map(|r| r.id)
            .collect::<Vec<_>>();
        let chosen = ids
            .iter()
            .filter(|k| self.pages.selected.contains(k))
            .copied()
            .collect::<Vec<_>>();
        let all = !ids.is_empty() && chosen.len() == ids.len();
        let n = rows.len();
        let lim = 36;
        let page = self.pages.sheet_page.min(n.saturating_sub(1) / lim);
        let has_selection = !chosen.is_empty();
        // 动态批量工具栏：未勾选时仅展示轻盈计数与翻页；勾选行后浮出上下文批量编辑条
        let mut batch = row().px(px(4.)).child(
            mono(
                p,
                if has_selection {
                    format!("共 {n} 条  ·  已选 {} 项", chosen.len())
                } else {
                    format!("共 {n} 条  ·  点击任意数值即可行内编辑，勾选行可唤出批量工具栏")
                },
            ),
        );
        batch = batch
            .child(div().flex_1())
            .child(mono(
                p,
                format!("{} / {} 页", page + 1, n.div_ceil(lim).max(1)),
            ))
            .child(choice(
                p,
                cx,
                "prev-rows",
                "上一页",
                false,
                move |a, _, _| {
                    a.pages.sheet_page = page.saturating_sub(1);
                    a.pages.editing = None;
                },
            ))
            .child(choice(
                p,
                cx,
                "next-rows",
                "下一页",
                false,
                move |a, _, _| {
                    a.pages.sheet_page = (page + 1).min(n.saturating_sub(1) / lim);
                    a.pages.editing = None;
                },
            ));

        let dynamic_batch_bar: Option<Div> = if writable && has_selection {
            let mut bar = row()
                .w_full()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(12.))
                .bg(p.card_selected)
                .shadow(p.floating_shadows())
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(format!("批量操作 ({} 项)", chosen.len())),
                );
            if kind == 0 {
                bar = bar
                    .child(
                        div()
                            .w(px(140.))
                            .rounded(px(8.))
                            .overflow_hidden()
                            .child(Input::new(&self.studio_value).cleanable(true)),
                    )
                    .child(act(
                        p,
                        cx,
                        "sheet-fill",
                        "批量填入",
                        true,
                        move |a, _, cx| match a.input_value(cx).parse::<i64>() {
                            Ok(v) => a.apply_value(&chosen, v),
                            Err(_) => a.studio_error("请先填写批量数值"),
                        },
                    ));
            } else {
                for (v, t) in [(1, "选中设为是"), (0, "选中设为否")] {
                    let set = chosen.clone();
                    bar = bar.child(act(
                        p,
                        cx,
                        format!("fill{v}"),
                        t,
                        v == 1,
                        move |a, _, _| a.apply_value(&set, v),
                    ));
                }
            }
            bar = bar.child(div().flex_1()).child(choice(
                p,
                cx,
                "sheet-clear-sel",
                "取消勾选",
                false,
                |a, _, _| a.pages.selected.clear(),
            ));
            Some(bar)
        } else {
            None
        };

        let mut head = line(p)
            .h(px(34.))
            .border_b_1()
            .border_color(p.hairline)
            .child(div().w(px(29.)).child(check(
                p,
                cx,
                "all-rows",
                all,
                writable,
                move |a, _, _| {
                    for &k in &ids {
                        if all {
                            a.pages.selected.remove(&k);
                        } else {
                            a.pages.selected.insert(k);
                        }
                    }
                },
            )))
            .child(label(p, "编号").w(px(46.)))
            .child(label(p, ["事件名称", "成就名", "道具", "挑战"][kind]).flex_1());
        if !self.pages.narrow {
            head = head.child(label(p, ["分组", "条件", "品质与类型", "奖励"][kind]).w(px(150.)));
        }
        head = head
            .child(label(p, "存档值").w(px(69.)).text_right())
            .child(label(p, "当前 / 草稿").w(px(96.)).text_right())
            .child(label(p, "快捷动作").w(px(if self.pages.narrow { 144. } else { 192. })));
        let mut body = div()
            .id(SharedString::from(format!("rows-{kind}-{page}")))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(6.))
            .py(px(4.));
        if rows.is_empty() {
            body = body.child(label(p, "没有符合当前条件的行").p(px(24.)));
        }
        for i in range(page, n, lim) {
            let r = &rows[i];
            let k = r.id;
            let new = r.new;
            let old = r.old;
            let changed = new != old;
            let editable = r.editable && writable;
            let selected = self.pages.selected.contains(&k);
            // 弱化斑马纹：开放连续表面 + 柔角悬停高亮，仅变更/选中行着色
            let mut bar = line(p)
                .h(px(40.))
                .rounded(px(9.))
                .bg(if changed {
                    p.accent_soft
                } else if selected {
                    p.info_soft
                } else {
                    rgba(0x00000000)
                })
                .hover(move |s| s.bg(p.card_hover))
                .child(div().w(px(29.)).child(check(
                    p,
                    cx,
                    format!("pick{k}"),
                    selected,
                    editable,
                    move |a, _, _| {
                        if !a.pages.selected.remove(&k) {
                            a.pages.selected.insert(k);
                        }
                    },
                )))
                .child(mono(p, format!("{k:03}")).w(px(46.)).text_color(p.text_muted));
            let mut name = div()
                .min_w_0()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_sm()
                .overflow_hidden();
            if kind == 2 {
                if let Some(im) = self.state.item_image(k) {
                    name = name.child(img(im).w(px(24.)).h(px(24.)));
                }
            }
            name = name.child(div().min_w_0().truncate().child(r.title.clone()));
            if let Some(goal) = r.goal {
                name = name.child(
                    mono(p, format!("目标 {goal}"))
                        .text_size(px(11.))
                        .text_color(p.text_muted)
                        .flex_shrink_0(),
                );
            }
            bar = bar.child(name);
            if !self.pages.narrow {
                bar = bar.child(label(p, r.group.clone()).truncate().w(px(150.)));
            }
            let fmt = |x: i64| {
                if kind == 0 {
                    x.to_string()
                } else if x == 0 {
                    "否".into()
                } else {
                    "是".into()
                }
            };
            bar = bar.child(mono(p, fmt(old)).w(px(69.)).text_right().text_color(p.text_muted));
            let mut action = row()
                .w(px(if self.pages.narrow { 144. } else { 192. }))
                .gap(px(4.));
            let edit = self.pages.editing == Some(k) && editable;
            if edit {
                bar = bar.child(
                    div()
                        .w(px(96.))
                        .rounded(px(8.))
                        .overflow_hidden()
                        .child(Input::new(&self.inline_value)),
                );
                action = action
                    .child(choice(
                        p,
                        cx,
                        format!("accept{k}"),
                        "暂存",
                        true,
                        move |a, _, cx| {
                            let v = a.inline_value.read(cx).value().trim().parse::<i64>();
                            match v {
                                Ok(v) => a.apply_value(&[k], v),
                                Err(_) => a.studio_error("请输入整数"),
                            }
                        },
                    ))
                    .child(choice(
                        p,
                        cx,
                        format!("cancel{k}"),
                        "取消",
                        false,
                        |a, _, _| a.pages.editing = None,
                    ));
            } else {
                // 取消常驻白色数字输入框：默认仅绘制纯净等宽数字，保留完整 96px 点击热区，悬停/变更时柔显轮廓
                let val = div()
                    .id(SharedString::from(format!("cell{k}")))
                    .w(px(96.))
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(7.))
                    .bg(if changed { p.card } else { rgba(0x00000000) })
                    .font_family(crate::design::tokens::FONT_MONO)
                    .font_features(crate::design::tabular_nums())
                    .text_right()
                    .text_sm()
                    .font_weight(if changed { FontWeight::BOLD } else { FontWeight::SEMIBOLD })
                    .text_color(if changed {
                        p.accent
                    } else if editable {
                        p.text
                    } else {
                        p.text_muted
                    })
                    .when(editable, |e| {
                        e.cursor_pointer()
                            .hover(move |s| s.bg(p.card_alt).text_color(p.accent))
                            .on_click(cx.listener(move |a, _, w, cx| {
                                if kind == 0 {
                                    a.pages.editing = Some(k);
                                    a.inline_value
                                        .update(cx, |inp, c| inp.set_value(new.to_string(), w, c));
                                    w.focus(&a.inline_value.focus_handle(cx), cx);
                                } else {
                                    a.apply_value(&[k], 1 - new);
                                }
                                cx.notify();
                            }))
                    })
                    .child(fmt(new));
                bar = bar.child(val);
                if !editable {
                    action = action.child(mono(p, "只读").text_size(px(11.)).text_color(p.text_muted));
                } else if changed {
                    action = action
                        .child(choice(
                            p,
                            cx,
                            format!("restore{k}"),
                            "还原",
                            false,
                            move |a, _, _| a.apply_value(&[k], old),
                        ))
                        .child(
                            div()
                                .w(px(6.))
                                .h(px(6.))
                                .rounded(px(999.))
                                .bg(p.accent),
                        );
                } else if let Some(goal) = r.goal {
                    for (name, v) in [("差一次", goal.saturating_sub(1)), ("达标", goal)] {
                        action = action.child(choice(
                            p,
                            cx,
                            format!("quick{k}{v}"),
                            name,
                            false,
                            move |a, _, _| a.apply_value(&[k], v as i64),
                        ));
                    }
                    if !self.pages.narrow {
                        if let Some(aid) = r.reward {
                            action = action.child(choice(
                                p,
                                cx,
                                format!("award{k}"),
                                format!("#{aid}"),
                                false,
                                move |a, _, _| {
                                    a.state.set_draft_achievement(aid, true);
                                    a.state.editor_feedback =
                                        Some((true, format!("成就 #{aid} 已加入解锁草稿")));
                                },
                            ));
                        }
                    }
                }
            }
            body = body.child(bar.child(action));
        }
        surface(p)
            .flex_1()
            .child(
                stack()
                    .gap(px(8.))
                    .p(px(14.))
                    .flex_shrink_0()
                    .child(tools)
                    .child(batch)
                    .when_some(dynamic_batch_bar, |el, db| el.child(db)),
            )
            .child(head)
            .child(body)
            .into_any_element()
    }
}
