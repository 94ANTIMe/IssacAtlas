//! 各页面按阅读任务组织，复用主题、编辑状态与既有详情入口。
use crate::{
    app_state::{
        ActiveTab, CharacterFilter, CollectedFilter, ItemsViewMode, QualityFilter, WorkshopSubTab,
    },
    style::Palette,
    ui::{mark_short_zh, AtlasApp},
    views::studio::*,
};
use gpui_kit::{component::input::Input, prelude::*, *};
use isaac_atlas_core::{
    library::{lab, notes},
    ItemState, MarkCompletion, MarkKind,
};
use std::collections::BTreeSet;

pub struct PageState {
    pub narrow: bool,
    source: Option<(std::path::PathBuf, String)>,
    pub sheet: usize,
    pub sheet_page: usize,
    pub editing: Option<u32>,
    pub selected: BTreeSet<u32>,
    pub only_changes: bool,
    pub review: bool,
    pub character_notes: bool,
    pub marked: BTreeSet<u32>,
    pub focus_mark: Option<MarkKind>,
    pub item: Option<u32>,
    pub list: bool,
    pub ach_cards: bool,
    pub settings: usize,
    pub plan: usize,
    pub ach: Option<u32>,
    pub group: usize,
    // v2.0 Radical Editorial 状态
    pub inspector_open: bool,
    pub full_object_item: Option<u32>,
    pub hovered_item: Option<u32>,
    /// 百科视图形态：0=矩阵 Matrix, 1=索引 Index, 2=对比 Compare, 3=关系 Relationship
    pub enc_view: usize,
    /// 百科对比视图选中的道具（最多 4 件）
    pub compare_items: Vec<u32>,
    /// 战史多局对比选中的对局 ID（最多 3 局）
    pub compare_runs: Vec<String>,
    /// 总览时间线内联展开态（取代普通浏览居中弹窗）
    pub show_timeline_inline: bool,
    /// 实验室专家原始参数串展开态
    pub lab_expert_raw: bool,
}

impl Default for PageState {
    fn default() -> Self {
        Self {
            narrow: false,
            source: None,
            sheet: 0,
            sheet_page: 0,
            editing: None,
            selected: BTreeSet::new(),
            only_changes: false,
            review: false,
            character_notes: false,
            marked: BTreeSet::new(),
            focus_mark: None,
            item: None,
            list: false,
            ach_cards: false,
            settings: 0,
            plan: 0,
            ach: None,
            group: 0,
            inspector_open: true,
            full_object_item: None,
            hovered_item: None,
            enc_view: 0,
            compare_items: Vec::new(),
            compare_runs: Vec::new(),
            show_timeline_inline: false,
            lab_expert_raw: false,
        }
    }
}
impl PageState {
    // 勾选与行内输入仅属于当前文件的当前版本，不能带到另一个槽位。
    pub fn bind_source(&mut self, path: Option<&std::path::Path>, hash: Option<&str>) {
        let next = path.zip(hash);
        if self.source.as_ref().map(|(p, h)| (p.as_path(), h.as_str())) == next {
            return;
        }
        self.source = next.map(|(p, h)| (p.to_owned(), h.to_owned()));
        self.selected.clear();
        self.marked.clear();
        self.editing = None;
        self.review = false;
        self.only_changes = false;
        self.sheet_page = 0;
        self.plan = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::PageState;
    use std::path::Path;

    #[test]
    fn selections_belong_to_one_save_revision() {
        let mut page = PageState::default();
        let a = Some(Path::new("slot-1.dat"));
        let b = Some(Path::new("slot-2.dat"));
        page.bind_source(a, Some("x"));
        page.marked.insert(0);
        page.selected.insert(20);
        page.editing = Some(20);
        page.list = true;
        page.bind_source(a, Some("x"));
        assert_eq!(page.editing, Some(20));
        page.bind_source(b, Some("x"));
        assert!(page.marked.is_empty() && page.selected.is_empty() && page.editing.is_none());
        page.review = true;
        page.only_changes = true;
        page.bind_source(b, Some("y"));
        assert!(!page.review && !page.only_changes && page.list);
    }
}

pub fn stack() -> Div {
    div().min_h_0().min_w_0().flex().flex_col()
}
/// 大型独立表面：18px 柔性圆角、无四边描边，凭色调阶差自然浮现于画布之上。
pub fn surface(p: Palette) -> Div {
    stack()
        .overflow_hidden()
        .bg(p.card)
        .rounded(px(18.))
        .text_color(p.text)
        .text_sm()
}
/// 开放式行容器：去冗余底线，靠间距与悬停色阶分组。
pub fn line(p: Palette) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .text_color(p.text)
}
pub fn mono(p: Palette, t: impl Into<String>) -> Div {
    label(p, t)
        .font_family(crate::design::tokens::FONT_MONO)
        .font_features(crate::design::tabular_nums())
        .text_color(p.text_secondary)
}
/// 紧凑筛选控件（6px 圆角，默认无边框，悬停柔显）。
pub fn choice(
    p: Palette,
    cx: &mut Context<AtlasApp>,
    id: impl Into<String>,
    title: impl Into<String>,
    on: bool,
    f: impl Fn(&mut AtlasApp, &mut Window, &mut Context<AtlasApp>) + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(id.into()))
        .rounded(px(6.))
        .flex_shrink_0()
        .cursor_pointer()
        .whitespace_nowrap()
        .py(px(5.))
        .px(px(9.))
        .text_xs()
        .font_weight(if on {
            FontWeight::BOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(if on { p.on_accent } else { p.text_secondary })
        .bg(if on { p.accent } else { rgba(0x00000000) })
        .hover(move |s| {
            s.bg(if on { p.accent_hover } else { p.card_alt })
                .text_color(if on { p.on_accent } else { p.text })
        })
        .on_click(cx.listener(move |a, _, w, c| {
            f(a, w, c);
            c.notify();
        }))
        .child(title.into())
        .into_any_element()
}
pub fn check(
    p: Palette,
    cx: &mut Context<AtlasApp>,
    id: impl Into<String>,
    on: bool,
    enabled: bool,
    f: impl Fn(&mut AtlasApp, &mut Window, &mut Context<AtlasApp>) + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(id.into()))
        .size(px(16.))
        .rounded(px(5.))
        .flex_shrink_0()
        .border_1()
        .border_color(if on { p.accent } else { p.border_strong })
        .bg(if on { p.accent } else { rgba(0x00000000) })
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .text_color(p.on_accent)
        .when(enabled, |e| {
            e.cursor_pointer()
                .hover(move |s| s.border_color(p.accent))
                .on_click(cx.listener(move |a, _, w, c| {
                    f(a, w, c);
                    c.notify();
                }))
        })
        .when(!enabled, |e| e.opacity(0.30))
        .child(if on { "✓" } else { "" })
        .into_any_element()
}
/// 开放式区块头（去厚重背景条与 2px 黑墙）。
pub fn pane_title(p: Palette, t: impl Into<String>) -> Div {
    line(p).h(px(36.)).pt(px(4.)).child(
        div()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(p.text_muted)
            .child(t.into()),
    )
}
pub fn meter(p: Palette, n: usize, d: usize) -> Div {
    div()
        .w_full()
        .h(px(5.))
        .rounded(px(999.))
        .bg(p.card_alt)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .rounded(px(999.))
                .bg(p.accent)
                .w(relative(n as f32 / d.max(1) as f32)),
        )
}

impl AtlasApp {
    pub fn item_index(&mut self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        use crate::design::{
            editorial::{index_number, section_marker},
            foundation::{kbd_hint, status_badge},
            functional::{inspector_header, quick_preview_strip, resizable_inspector_workspace},
            tokens::{space, type_scale, EditorialTokens, FONT_MONO},
        };
        use isaac_atlas_core::library::{book, pairs};

        let et = EditorialTokens::from_palette(p);

        // Level 3：工作区内联完整对象档案视图（严禁普通浏览使用居中弹窗）
        if let Some(full_id) = self.pages.full_object_item {
            if let Some(it) = self.state.display_item_by_id(full_id) {
                let (q_fg, q_bg) = p.quality_colors(it.quality);
                let in_compare = self.pages.compare_items.contains(&full_id);
                let item_pairs: Vec<_> = pairs()
                    .iter()
                    .filter(|pr| pr.a == full_id || pr.b == full_id)
                    .collect();
                let related_sets: Vec<_> = book()
                    .iter()
                    .filter(|e| e.items.contains(&full_id))
                    .collect();
                let weights = lab().weights.get(&full_id);
                let tags = lab().tags.get(&full_id);
                let note = notes().get(&full_id);

                let breadcrumb = div()
                    .w_full()
                    .flex_shrink_0()
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(px(14.))
                    .bg(p.card)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(space::S2)
                    .child(act(
                        p,
                        cx,
                        "full-obj-back",
                        "← 返回百科 (Esc)",
                        true,
                        |a, _, _| {
                            a.pages.full_object_item = None;
                        },
                    ))
                    .child(index_number(p, format!("C{full_id:03}"), true))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(type_scale::H2)
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child(format!("{} · {}", it.name_zh, it.name_en)),
                    )
                    .child(act(
                        p,
                        cx,
                        "full-obj-compare",
                        if in_compare { "✓ 已在对比" } else { "+ 加入对比" },
                        in_compare,
                        move |a, _, _| {
                            if let Some(pos) = a.pages.compare_items.iter().position(|&x| x == full_id) {
                                a.pages.compare_items.remove(pos);
                            } else {
                                if a.pages.compare_items.len() >= 4 {
                                    a.pages.compare_items.remove(0);
                                }
                                a.pages.compare_items.push(full_id);
                            }
                        },
                    ))
                    .child(act(
                        p,
                        cx,
                        "full-obj-rel",
                        "关系图阵",
                        false,
                        move |a, _, _| {
                            a.pages.item = Some(full_id);
                            a.pages.enc_view = 3;
                            a.pages.full_object_item = None;
                        },
                    ))
                    .child(act(
                        p,
                        cx,
                        "full-obj-lab",
                        "在实验室查组合",
                        false,
                        move |a, w, cx| {
                            a.pages.full_object_item = None;
                            a.open_lab(11, full_id.to_string(), w, cx);
                        },
                    ));

                let mut left_col = surface(p)
                    .w(px(if self.pages.narrow { 260. } else { 340. }))
                    .flex_shrink_0()
                    .p(space::S4)
                    .gap(space::S3);
                let mut sprite_box = div()
                    .w_full()
                    .p(space::S4)
                    .rounded(px(16.))
                    .bg(p.card_alt)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(space::S3);
                if let Some(im) = self.state.item_image(full_id) {
                    sprite_box = sprite_box.child(img(im).size(px(72.)));
                }
                sprite_box = sprite_box.child(
                    stack()
                        .flex_1()
                        .gap(px(4.))
                        .child(status_badge(
                            Palette::quality_label(it.quality),
                            q_fg,
                            q_bg,
                            q_fg,
                        ))
                        .child(status_badge(
                            it.state.map(|x| x.display_zh()).unwrap_or("离线图鉴"),
                            p.text,
                            p.card,
                            p.border_strong,
                        ))
                        .child(mono(
                            p,
                            match it.item_type.as_str() {
                                "active" => "主动道具 · ACTIVE",
                                "passive" => "被动道具 · PASSIVE",
                                "familiar" => "跟班 · FAMILIAR",
                                other => other,
                            },
                        )),
                );
                left_col = left_col.child(sprite_box);

                if let Some(wmap) = weights.filter(|w| !w.is_empty()) {
                    let mut pool_box = stack().gap(px(5.)).child(heading(p, "道具池权重"));
                    for (pool_name, weight) in wmap {
                        pool_box = pool_box.child(
                            div()
                                .w_full()
                                .px(space::S2)
                                .py(px(4.))
                                .bg(p.card_alt)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_row()
                                .justify_between()
                                .child(label(p, pool_name.clone()))
                                .child(mono(p, format!("×{weight:.2}"))),
                        );
                    }
                    left_col = left_col.child(pool_box);
                }

                if let Some(tlist) = tags.filter(|t| !t.is_empty()) {
                    let mut tag_row = row();
                    for t in tlist {
                        tag_row = tag_row.child(status_badge(
                            t.clone(),
                            p.text_secondary,
                            p.card_alt,
                            p.border,
                        ));
                    }
                    left_col = left_col.child(heading(p, "物品标签")).child(tag_row);
                }

                if self.state.active_snapshot.is_some() {
                    let collected_now = self.state.effective_item_collected(full_id);
                    left_col = left_col
                        .child(heading(p, "存档快捷操作（进入底栏事务草稿）"))
                        .child(
                            row()
                                .child(act(
                                    p,
                                    cx,
                                    "full-stage-col",
                                    if collected_now { "标为未收集" } else { "标为已收集" },
                                    !collected_now,
                                    move |a, _, _| {
                                        a.state.toggle_draft_item_collected(full_id);
                                        a.show_toast_text(true, format!("已加入草稿：C{full_id} 收集状态变更"));
                                    },
                                ))
                                .child(act(
                                    p,
                                    cx,
                                    "full-stage-unlock",
                                    "解锁关联成就",
                                    false,
                                    move |a, _, _| {
                                        a.stage(&[full_id], 0);
                                    },
                                )),
                        );
                }

                let mut right_col = surface(p)
                    .flex_1()
                    .p(space::S4)
                    .gap(space::S4)
                    .child(section_marker(p, "A", "效果与解锁条件", None))
                    .child(crate::design::editorial::semantic_effect_block(
                        p,
                        &it.effect_zh,
                        false,
                    ))
                    .child(
                        div()
                            .p(space::S3)
                            .rounded(px(12.))
                            .bg(if it.unlocked == Some(false) {
                                p.danger_soft
                            } else if it.unlocked == Some(true) {
                                p.success_soft
                            } else {
                                p.card_alt
                            })
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(mono(p, "解锁条件 // UNLOCK REQUIREMENT"))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if it.unlocked == Some(false) {
                                        p.danger
                                    } else if it.unlocked == Some(true) {
                                        p.success
                                    } else {
                                        p.text
                                    })
                                    .child(it.unlock_method_zh.clone()),
                            ),
                    );

                if let Some(n) = note {
                    right_col = right_col
                        .child(section_marker(p, "B", "高阶机制与取舍（Q3/Q4 详解）", None))
                        .child(crate::design::editorial::semantic_mechanics_callout(p, n));
                }

                if !item_pairs.is_empty() {
                    let mut pair_list = stack().gap(px(6.));
                    for (idx, pr) in item_pairs.iter().enumerate() {
                        let other_id = if pr.a == full_id { pr.b } else { pr.a };
                        let other_name = self
                            .state
                            .catalog
                            .items
                            .iter()
                            .find(|x| x.id == other_id)
                            .map(|x| x.name_zh.clone())
                            .unwrap_or_else(|| format!("C{other_id}"));
                        pair_list = pair_list.child(
                            div()
                                .id(SharedString::from(format!("full-pair-{idx}-{other_id}")))
                                .cursor_pointer()
                                .p(space::S2)
                                .rounded(px(12.))
                                .bg(p.card_alt)
                                .hover(move |s| s.bg(p.card_hover))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(space::S2)
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    a.pages.item = Some(other_id);
                                    a.pages.full_object_item = Some(other_id);
                                    cx.notify();
                                }))
                                .when_some(self.state.item_image(other_id), |el, im| {
                                    el.child(img(im).size(px(28.)))
                                })
                                .child(index_number(p, format!("C{other_id:03}"), false))
                                .child(
                                    div()
                                        .w(px(120.))
                                        .flex_shrink_0()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text)
                                        .truncate()
                                        .child(other_name),
                                )
                                .child(status_badge(
                                    pr.kind.clone(),
                                    p.accent,
                                    p.accent_soft,
                                    p.accent,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(pr.detail.clone()),
                                ),
                        );
                    }
                    right_col = right_col
                        .child(section_marker(
                            p,
                            "C",
                            format!("协同与交互组合 ({})", item_pairs.len()),
                            None,
                        ))
                        .child(pair_list);
                }

                if !related_sets.is_empty() {
                    let mut set_row = row();
                    for entry in related_sets {
                        set_row = set_row.child(status_badge(
                            format!("{} · {}", entry.category, entry.name),
                            p.info,
                            p.info_soft,
                            p.info,
                        ));
                    }
                    right_col = right_col
                        .child(section_marker(p, "D", "所属套装与关联百科", None))
                        .child(set_row);
                }

                return stack()
                    .size_full()
                    .gap(space::S2)
                    .child(breadcrumb)
                    .child(
                        div()
                            .id(SharedString::from(format!("full-obj-scroll-{full_id}")))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_start()
                                    .gap(space::S3)
                                    .child(left_col)
                                    .child(right_col),
                            ),
                    )
                    .into_any_element();
            }
        }

        // Level 1 + Level 2：主工作区（矩阵 / 索引 / 对比 / 关系）+ 右侧可拖拽调宽/可折叠 Inspector
        let entries = self.state.filtered_items_arc();
        let page_size = if self.pages.narrow { 48 } else { 80 };
        let total = entries.len();
        let pages = total.div_ceil(page_size).max(1);
        let page = self.state.page_index.min(pages - 1);
        self.state.page_index = page;
        let slice = &entries[range(page, total, page_size)];
        let current = self
            .pages
            .item
            .and_then(|id| self.state.display_item_by_id(id))
            .or_else(|| slice.first().cloned());
        let selected = current.as_ref().map(|x| x.id);
        let preview_item = self
            .pages
            .hovered_item
            .and_then(|id| self.state.display_item_by_id(id))
            .or_else(|| current.clone());
        // 仅保留「矩阵 / 索引」两视图；「对比」已移除，「关系」已内嵌至右侧道具详情与完整档案
        let enc_view = if self.pages.enc_view == 1 || self.pages.list {
            1
        } else {
            0
        };

        let mut top = row().child(
            div()
                .min_w(px(175.))
                .flex_1()
                .child(Input::new(&self.search_input).cleanable(true)),
        );
        for (rank, t) in [
            (None, "全品质"),
            (Some(4), "Q4"),
            (Some(3), "Q3"),
            (Some(2), "Q2"),
            (Some(1), "Q1"),
            (Some(0), "Q0"),
        ] {
            let q = rank.map_or(QualityFilter::All, QualityFilter::Exact);
            top = top.child(choice(
                p,
                cx,
                format!("index-{t}"),
                t,
                self.state.quality_filter == q,
                move |a, _, _| {
                    a.state.quality_filter = q;
                    a.state.page_index = 0;
                },
            ));
        }
        top = top.child(choice(p, cx, "index-reset", "重置", false, |a, w, cx| {
            a.state.reset_item_filters();
            a.search_input.update(cx, |v, c| v.set_value("", w, c));
            a.pages.item = None;
            a.pages.hovered_item = None;
        }));

        let mut tools = row()
            .child(index_number(p, format!("{total:03}"), true))
            .child(choice(
                p,
                cx,
                "index-grid",
                "矩阵",
                enc_view == 0,
                |a, _, _| {
                    a.pages.enc_view = 0;
                    a.pages.list = false;
                },
            ))
            .child(choice(
                p,
                cx,
                "index-list",
                "索引",
                enc_view == 1,
                |a, _, _| {
                    a.pages.enc_view = 1;
                    a.pages.list = true;
                },
            ));
        if self.state.active_snapshot.is_some() {
            tools = tools
                .child(choice(
                    p,
                    cx,
                    "index-locked",
                    "未解锁",
                    self.state.state_filter == Some(ItemState::Locked),
                    |a, _, _| {
                        a.state.state_filter = if a.state.state_filter == Some(ItemState::Locked) {
                            None
                        } else {
                            Some(ItemState::Locked)
                        };
                        a.state.page_index = 0;
                    },
                ))
                .child(choice(
                    p,
                    cx,
                    "index-missing",
                    "未收集",
                    self.state.collected_filter == CollectedFilter::Uncollected,
                    |a, _, _| {
                        a.state.collected_filter =
                            if a.state.collected_filter == CollectedFilter::Uncollected {
                                CollectedFilter::All
                            } else {
                                CollectedFilter::Uncollected
                            };
                        a.state.page_index = 0;
                    },
                ));
        }
        tools = tools.child(div().flex_1());
        if enc_view <= 1 {
            tools = tools
                .child(mono(p, format!("{:02} / {pages:02}", page + 1)))
                .child(choice(
                    p,
                    cx,
                    "index-prev",
                    "上一页",
                    false,
                    move |a, _, _| a.state.page_index = page.saturating_sub(1),
                ))
                .child(choice(
                    p,
                    cx,
                    "index-next",
                    "下一页",
                    false,
                    move |a, _, _| a.state.page_index = (page + 1).min(pages - 1),
                ));
        }
        if !self.pages.inspector_open {
            tools = tools.child(choice(
                p,
                cx,
                "index-open-insp",
                "展开 Inspector [",
                true,
                |a, _, _| a.pages.inspector_open = true,
            ));
        }

        let main_body: AnyElement = match enc_view {
            // 对比视图（Compare View）：2-4 件道具并排机制/属性/权重对照
            2 => {
                let cmp_ids = self.pages.compare_items.clone();
                let mut bar = row()
                    .p(space::S2)
                    .border_b_1()
                    .border_color(p.border)
                    .child(mono(p, format!("对比槽位 {}/4", cmp_ids.len())));
                if let Some(sel_id) = selected {
                    if !cmp_ids.contains(&sel_id) {
                        bar = bar.child(act(
                            p,
                            cx,
                            "cmp-add-sel",
                            format!("+ 加入当前 C{sel_id:03}"),
                            true,
                            move |a, _, _| {
                                if a.pages.compare_items.len() >= 4 {
                                    a.pages.compare_items.remove(0);
                                }
                                if !a.pages.compare_items.contains(&sel_id) {
                                    a.pages.compare_items.push(sel_id);
                                }
                            },
                        ));
                    }
                }
                for (pid, pname) in [(105, "D6"), (118, "硫磺火"), (331, "神性"), (562, "谷底石")] {
                    if !cmp_ids.contains(&pid) && cmp_ids.len() < 4 {
                        bar = bar.child(choice(
                            p,
                            cx,
                            format!("cmp-seed-{pid}"),
                            format!("+ {pname}"),
                            false,
                            move |a, _, _| {
                                if a.pages.compare_items.len() < 4 && !a.pages.compare_items.contains(&pid) {
                                    a.pages.compare_items.push(pid);
                                }
                            },
                        ));
                    }
                }
                if !cmp_ids.is_empty() {
                    bar = bar.child(div().flex_1()).child(choice(
                        p,
                        cx,
                        "cmp-clear",
                        "清空对比",
                        false,
                        |a, _, _| a.pages.compare_items.clear(),
                    ));
                }

                let mut cols = div()
                    .w_full()
                    .p(space::S3)
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .gap(space::S2);
                if cmp_ids.is_empty() {
                    cols = cols.child(
                        div()
                            .p(space::S6)
                            .text_sm()
                            .text_color(p.text_muted)
                            .child("对比槽位为空：点击上方快捷样本，或在矩阵/索引页选中道具后点击「+ 加入对比」（最多 4 件并排对比）。"),
                    );
                } else {
                    for id in cmp_ids {
                        if let Some(it) = self.state.display_item_by_id(id) {
                            let (q_fg, q_bg) = p.quality_colors(it.quality);
                            let pools_text = lab()
                                .weights
                                .get(&id)
                                .map(|w| {
                                    w.iter()
                                        .map(|(n, v)| format!("{n} ×{v}"))
                                        .collect::<Vec<_>>()
                                        .join(" · ")
                                })
                                .unwrap_or_else(|| "无池权重记录".into());
                            let note_text = notes()
                                .get(&id)
                                .cloned()
                                .unwrap_or_else(|| "常规机制".into());
                            let pair_count = pairs().iter().filter(|x| x.a == id || x.b == id).count();
                            let mut col = div()
                                .flex_1()
                                .min_w(px(180.))
                                .rounded(px(18.))
                                .bg(p.card)
                                .p(space::S4)
                                .flex()
                                .flex_col()
                                .gap(space::S2)
                                .child(
                                    row()
                                        .justify_between()
                                        .child(index_number(p, format!("C{id:03}"), true))
                                        .child(choice(
                                            p,
                                            cx,
                                            format!("cmp-rm-{id}"),
                                            "移除",
                                            false,
                                            move |a, _, _| {
                                                a.pages.compare_items.retain(|&x| x != id);
                                            },
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(space::S2)
                                        .when_some(self.state.item_image(id), |el, im| {
                                            el.child(img(im).size(px(44.)))
                                        })
                                        .child(
                                            stack()
                                                .flex_1()
                                                .child(heading(p, it.name_zh.clone()))
                                                .child(label(p, it.name_en.clone())),
                                        ),
                                )
                                .child(
                                    row()
                                        .child(status_badge(
                                            Palette::quality_label(it.quality),
                                            q_fg,
                                            q_bg,
                                            q_fg,
                                        ))
                                        .child(status_badge(
                                            format!("协同 {pair_count} 组"),
                                            p.info,
                                            p.info_soft,
                                            p.info,
                                        )),
                                )
                                .child(mono(p, "效果"))
                                .child(crate::design::editorial::semantic_effect_block(
                                    p,
                                    &it.effect_zh,
                                    true,
                                ))
                                .child(mono(p, "解锁条件"))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if it.unlocked == Some(false) {
                                            p.danger
                                        } else {
                                            p.text_secondary
                                        })
                                        .child(it.unlock_method_zh.clone()),
                                )
                                .child(mono(p, "初始道具池"))
                                .child(label(p, pools_text))
                                .child(mono(p, "高阶机制"))
                                .child(crate::design::editorial::semantic_mechanics_callout(
                                    p,
                                    &note_text,
                                ))
                                .child(div().flex_1())
                                .child(act(
                                    p,
                                    cx,
                                    format!("cmp-open-{id}"),
                                    "完整档案",
                                    false,
                                    move |a, _, _| {
                                        a.pages.item = Some(id);
                                        a.pages.full_object_item = Some(id);
                                    },
                                ));
                            col = col.on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |a, _, _, cx| {
                                    a.pages.item = Some(id);
                                    cx.notify();
                                }),
                            );
                            cols = cols.child(col);
                        }
                    }
                }
                stack()
                    .flex_1()
                    .min_h_0()
                    .child(bar.flex_shrink_0())
                    .child(
                        div()
                            .id("enc-compare-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(cols),
                    )
                    .into_any_element()
            }
            // 关系视图（Relationship View）：选中道具的协同组合、关联套装与同池邻居
            3 => {
                let pivot_id = selected.unwrap_or(105);
                let pivot_item = self.state.display_item_by_id(pivot_id);
                let item_pairs: Vec<_> = pairs()
                    .iter()
                    .filter(|pr| pr.a == pivot_id || pr.b == pivot_id)
                    .collect();
                let sets: Vec<_> = book()
                    .iter()
                    .filter(|e| e.items.contains(&pivot_id))
                    .collect();
                let my_pools: Vec<String> = lab()
                    .weights
                    .get(&pivot_id)
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                let mut co_pool_ids: Vec<u32> = Vec::new();
                if let Some(first_pool) = my_pools.first() {
                    for (&oid, wmap) in &lab().weights {
                        if oid != pivot_id && wmap.contains_key(first_pool) {
                            co_pool_ids.push(oid);
                            if co_pool_ids.len() >= 18 {
                                break;
                            }
                        }
                    }
                }

                let mut body = stack().p(space::S3).gap(space::S4);
                if let Some(piv) = pivot_item {
                    body = body.child(
                        div()
                            .w_full()
                            .p(space::S4)
                            .rounded(px(20.))
                            .bg(p.card)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(space::S3)
                            .when_some(self.state.item_image(pivot_id), |el, im| {
                                el.child(img(im).size(px(52.)))
                            })
                            .child(
                                stack()
                                    .flex_1()
                                    .gap(px(2.))
                                    .child(mono(p, format!("关系中心节点 · C{pivot_id:03}")))
                                    .child(heading(p, format!("{} ({})", piv.name_zh, piv.name_en)))
                                    .child(label(
                                        p,
                                        format!(
                                            "协同组合 {} 组 · 关联套装/条目 {} 项 · 所属道具池：{}",
                                            item_pairs.len(),
                                            sets.len(),
                                            if my_pools.is_empty() {
                                                "特殊/未入常规池".into()
                                            } else {
                                                my_pools.join(" / ")
                                            }
                                        ),
                                    )),
                            )
                            .child(act(
                                p,
                                cx,
                                "rel-open-full",
                                "展开完整档案",
                                true,
                                move |a, _, _| a.pages.full_object_item = Some(pivot_id),
                            )),
                    );
                }

                body = body.child(section_marker(
                    p,
                    "01",
                    format!("直接协同 / 冲突组合 ({})", item_pairs.len()),
                    Some("点击任意节点切换关系中心".into()),
                ));
                if item_pairs.is_empty() {
                    body = body.child(label(
                        p,
                        "当前道具暂无收录的专项双道具组合，可切换至其他高交互道具（如 硫磺火 C118 / 科技X C395 / 妈刀 C114）或查看下方同池关联。",
                    ));
                } else {
                    let mut plist = stack().gap(px(6.));
                    for (idx, pr) in item_pairs.iter().enumerate() {
                        let other = if pr.a == pivot_id { pr.b } else { pr.a };
                        let oname = self
                            .state
                            .catalog
                            .items
                            .iter()
                            .find(|x| x.id == other)
                            .map(|x| x.name_zh.clone())
                            .unwrap_or_else(|| format!("C{other}"));
                        plist = plist.child(
                            div()
                                .id(SharedString::from(format!("rel-pair-{idx}-{other}")))
                                .cursor_pointer()
                                .px(space::S3)
                                .py(space::S2)
                                .rounded(px(12.))
                                .bg(p.card)
                                .hover(move |s| s.bg(p.card_hover))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(space::S2)
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    a.pages.item = Some(other);
                                    cx.notify();
                                }))
                                .when_some(self.state.item_image(other), |el, im| {
                                    el.child(img(im).size(px(30.)))
                                })
                                .child(index_number(p, format!("C{other:03}"), false))
                                .child(
                                    div()
                                        .w(px(120.))
                                        .flex_shrink_0()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text)
                                        .truncate()
                                        .child(oname),
                                )
                                .child(status_badge(
                                    pr.kind.clone(),
                                    p.accent,
                                    p.accent_soft,
                                    p.accent,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(pr.detail.clone()),
                                ),
                        );
                    }
                    body = body.child(plist);
                }

                if !sets.is_empty() {
                    body = body.child(section_marker(p, "02", "所属套装与百科关联", None));
                    for entry in sets {
                        let mut members = row();
                        for &mid in entry.items.iter().take(12) {
                            members = members.child(choice(
                                p,
                                cx,
                                format!("rel-set-{}-{mid}", entry.key),
                                format!("C{mid:03}"),
                                mid == pivot_id,
                                move |a, _, _| a.pages.item = Some(mid),
                            ));
                        }
                        body = body.child(
                            div()
                                .p(space::S3)
                                .rounded(px(14.))
                                .bg(p.card)
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .child(heading(p, format!("{} · {}", entry.category, entry.name)))
                                .child(label(p, entry.detail.clone()))
                                .child(members),
                        );
                    }
                }

                if let Some(first_pool) = my_pools.first() {
                    body = body.child(section_marker(
                        p,
                        "03",
                        format!("同池共现道具 · {first_pool}"),
                        None,
                    ));
                    let mut pool_grid = div().flex().flex_row().flex_wrap().gap(px(6.));
                    for oid in co_pool_ids {
                        let oname = self
                            .state
                            .catalog
                            .items
                            .iter()
                            .find(|x| x.id == oid)
                            .map(|x| x.name_zh.clone())
                            .unwrap_or_else(|| format!("C{oid}"));
                        pool_grid = pool_grid.child(
                            div()
                                .id(SharedString::from(format!("rel-pool-{oid}")))
                                .cursor_pointer()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(10.))
                                .bg(p.card)
                                .hover(move |s| s.bg(p.card_hover))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(5.))
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    a.pages.item = Some(oid);
                                    cx.notify();
                                }))
                                .when_some(self.state.item_image(oid), |el, im| {
                                    el.child(img(im).size(px(20.)))
                                })
                                .child(mono(p, format!("C{oid:03}")))
                                .child(div().text_xs().text_color(p.text).child(oname)),
                        );
                    }
                    body = body.child(pool_grid);
                }

                div()
                    .id(SharedString::from(format!("enc-rel-scroll-{pivot_id}")))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body)
                    .into_any_element()
            }
            // 0 = 矩阵 Matrix / 1 = 索引 Index
            _ => {
                let is_list = enc_view == 1;
                let mut grid = div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(if is_list { 2. } else { 5. }))
                    .p(px(8.));
                if slice.is_empty() {
                    grid = grid.child(
                        label(p, "未找到匹配的条目。可重置筛选或改用编号、效果词。").p(px(18.)),
                    );
                }
                for it in slice {
                    let id = it.id;
                    let sel = Some(id) == selected;
                    let (fg, bg) = p.quality_colors(it.quality);
                    let mut tile = div()
                        .id(SharedString::from(format!("idx-{id}")))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .rounded(px(if is_list { 10. } else { 12. }))
                        .bg(if sel { p.card_selected } else { rgba(0x00000000) })
                        .when(sel, |el| el.border_2().border_color(et.accent_primary))
                        .hover(move |s| {
                            if sel {
                                s.bg(p.card_selected)
                            } else {
                                s.bg(p.card_hover)
                            }
                        })
                        .on_hover(cx.listener(move |a, hovered: &bool, _, cx| {
                            if *hovered {
                                if a.pages.hovered_item != Some(id) {
                                    a.pages.hovered_item = Some(id);
                                    cx.notify();
                                }
                            } else if a.pages.hovered_item == Some(id) {
                                a.pages.hovered_item = None;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |a, _, _, cx| {
                            if a.pages.item == Some(id) && !a.pages.inspector_open {
                                a.pages.inspector_open = true;
                            } else {
                                a.pages.item = Some(id);
                            }
                            cx.notify();
                        }));
                    let icon = if let Some(im) = self.state.item_image(id) {
                        img(im)
                            .size(px(if is_list { 28. } else { 40. }))
                            .into_any_element()
                    } else {
                        mono(p, format!("C{id}")).into_any_element()
                    };
                    let status_col = match (it.unlocked, it.collected) {
                        (_, Some(true)) => p.success,
                        (Some(false), _) => p.danger,
                        (Some(true), _) => p.warning,
                        _ => p.border_strong,
                    };
                    let status = div().size(px(6.)).rounded(px(999.)).bg(status_col);
                    if is_list {
                        // 索引视图：严格单行无换行 + 语义化 ↑绿 ↓红 胶囊摘要，杜绝多行重叠
                        tile = tile
                            .w_full()
                            .h(px(40.))
                            .px(px(12.))
                            .gap(px(10.))
                            .overflow_hidden()
                            .child(mono(p, format!("C{id:03}")).w(px(44.)).flex_shrink_0())
                            .child(icon)
                            .child(
                                div()
                                    .w(px(if self.pages.narrow { 112. } else { 148. }))
                                    .flex_shrink_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(if sel { FontWeight::BOLD } else { FontWeight::SEMIBOLD })
                                    .text_color(p.text)
                                    .child(it.name_zh.clone()),
                            )
                            .child(crate::design::editorial::semantic_inline_effect_row(
                                p,
                                &it.effect_zh,
                            ))
                            .child(status_badge(
                                Palette::quality_label(it.quality),
                                fg,
                                bg,
                                fg,
                            ))
                            .child(status);
                    } else {
                        // 分离视觉形状与交互热区：保留完整 72×78 点击热区，默认无四边描边、纯内容悬浮于连续画布
                        tile = tile
                            .w(px(if self.pages.narrow { 64. } else { 72. }))
                            .h(px(78.))
                            .flex_col()
                            .justify_center()
                            .gap(px(3.))
                            .child(icon)
                            .child(
                                div()
                                    .text_xs()
                                    .w_full()
                                    .px(px(3.))
                                    .truncate()
                                    .text_center()
                                    .font_weight(if sel { FontWeight::BOLD } else { FontWeight::NORMAL })
                                    .text_color(if sel { p.text } else { p.text_secondary })
                                    .child(it.name_zh.clone()),
                            )
                            .child(
                                row()
                                    .gap(px(4.))
                                    .child(status)
                                    .child(mono(p, format!("{id:03}")).text_size(px(10.)))
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(px(10.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(fg)
                                            .child(format!("Q{}", it.quality.unwrap_or(0))),
                                    ),
                            );
                    }
                    grid = grid.child(tile);
                }
                div()
                    .id(SharedString::from(format!("matrix-items-{page}-{enc_view}")))
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .child(grid)
                    .into_any_element()
            }
        };

        // 左侧内容区直接落在连续画布之上（无多余外框包裹）
        let mut left = stack()
            .size_full()
            .child(tools.px(px(4.)).py(px(6.)).flex_shrink_0())
            .child(main_body);

        // Inspector 展开且未悬停其他对象时，不重复展示底部快速预览条
        let show_quick_preview = !self.pages.inspector_open
            || (self.pages.hovered_item.is_some() && self.pages.hovered_item != selected);
        if show_quick_preview {
            if let Some(prev) = preview_item {
                let one_line: String = prev
                    .effect_zh
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty() && !l.starts_with("类型：") && !l.starts_with("类型:"))
                    .map(|l| l.trim_start_matches(['•', '·', '-', ' ']))
                    .collect::<Vec<_>>()
                    .join(" · ");
                left = left.child(quick_preview_strip(
                    p,
                    format!("C{:03}", prev.id),
                    prev.name_zh.clone(),
                    format!(
                        "{} · {}",
                        Palette::quality_label(prev.quality),
                        prev.state.map(|s| s.display_zh()).unwrap_or("离线")
                    ),
                    one_line,
                ));
            }
        }

        // Level 2：右侧柔和悬浮上下文 Inspector（20px 圆角，无重框，靠轻柔投影浮起）
        let mut right = surface(p)
            .size_full()
            .rounded(px(20.))
            .shadow(p.floating_shadows());
        if let Some(it) = current {
            let k = it.id;
            let (fg, bg) = p.quality_colors(it.quality);
            let pair_cnt = pairs().iter().filter(|x| x.a == k || x.b == k).count();
            let mut hero = div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(space::S4)
                .py(space::S2)
                .flex_shrink_0();
            if let Some(im) = self.state.item_image(k) {
                hero = hero.child(img(im).size(px(54.)));
            }
            hero = hero.child(
                stack()
                    .flex_1()
                    .gap(px(3.))
                    .child(mono(
                        p,
                        format!(
                            "C{k:03} · {}",
                            match it.item_type.as_str() {
                                "active" => "主动道具",
                                "passive" => "被动道具",
                                "familiar" => "跟班",
                                other => other,
                            }
                        ),
                    ))
                    .child(heading(p, it.name_zh.clone()))
                    .child(label(p, it.name_en.clone())),
            );
            let unlock_locked = it.unlocked == Some(false);
            let unlock_open = it.unlocked == Some(true) || it.unlock_method_zh.contains("初始可用");
            let mut doc = stack()
                .gap(px(12.))
                .p(px(14.))
                .child(
                    row()
                        .child(status_badge(Palette::quality_label(it.quality), fg, bg, fg))
                        .child(status_badge(
                            it.state.map(|x| x.display_zh()).unwrap_or("离线浏览"),
                            if unlock_locked {
                                p.danger
                            } else if it.collected == Some(true) {
                                p.success
                            } else {
                                p.text_secondary
                            },
                            if unlock_locked {
                                p.danger_soft
                            } else if it.collected == Some(true) {
                                p.success_soft
                            } else {
                                p.card_alt
                            },
                            p.border,
                        ))
                        .when(pair_cnt > 0, |el| {
                            el.child(status_badge(
                                format!("协同 {pair_cnt}"),
                                p.info,
                                p.info_soft,
                                p.info,
                            ))
                        }),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(et.accent_primary)
                        .child("效果 // EFFECT"),
                )
                .child(crate::design::editorial::semantic_effect_block(
                    p,
                    &it.effect_zh,
                    true,
                ))
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if unlock_locked { p.danger } else { p.text_muted })
                        .child("解锁条件 // UNLOCK"),
                )
                .child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(9.))
                        .bg(if unlock_locked {
                            p.danger_soft
                        } else if unlock_open {
                            p.success_soft
                        } else {
                            p.card_alt
                        })
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if unlock_locked {
                            p.danger
                        } else if unlock_open {
                            p.success
                        } else {
                            p.text
                        })
                        .child(it.unlock_method_zh.clone()),
                );
            if let Some(note) = notes().get(&k) {
                doc = doc
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.warning)
                            .child("机制与取舍 // MECHANICS"),
                    )
                    .child(crate::design::editorial::semantic_mechanics_callout(p, note));
            }
            if let Some(w) = lab().weights.get(&k).filter(|v| !v.is_empty()) {
                let mut pool_chips = div().flex().flex_row().flex_wrap().gap(px(6.));
                for (n, v) in w {
                    pool_chips = pool_chips.child(
                        div()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(7.))
                            .bg(p.card_alt)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(n.clone()),
                            )
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(et.accent_primary)
                                    .child(format!("×{v}")),
                            ),
                    );
                }
                doc = doc
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.info)
                            .child("初始池权重 // POOLS"),
                    )
                    .child(pool_chips);
            }
            // 内嵌「协同与关系」（直接置于道具详情中，无需切换独立关系页签）
            let item_pairs: Vec<_> = pairs()
                .iter()
                .filter(|pr| pr.a == k || pr.b == k)
                .collect();
            let item_sets: Vec<_> = book()
                .iter()
                .filter(|e| e.items.contains(&k))
                .collect();
            if !item_pairs.is_empty() || !item_sets.is_empty() {
                doc = doc.child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(et.accent_primary)
                        .child(format!(
                            "协同与关系 // RELATIONS ({} 组合 · {} 套装)",
                            item_pairs.len(),
                            item_sets.len()
                        )),
                );
                if !item_sets.is_empty() {
                    let mut set_row = div().flex().flex_row().flex_wrap().gap(px(5.));
                    for s in &item_sets {
                        set_row = set_row.child(status_badge(
                            format!("{} · {}", s.category, s.name),
                            p.info,
                            p.info_soft,
                            p.info,
                        ));
                    }
                    doc = doc.child(set_row);
                }
                if !item_pairs.is_empty() {
                    let mut rel_list = stack().gap(px(5.));
                    for (idx, pr) in item_pairs.iter().take(6).enumerate() {
                        let other = if pr.a == k { pr.b } else { pr.a };
                        let oname = self
                            .state
                            .catalog
                            .items
                            .iter()
                            .find(|x| x.id == other)
                            .map(|x| x.name_zh.clone())
                            .unwrap_or_else(|| format!("C{other}"));
                        let is_conflict = crate::design::editorial::is_negative_clause(&pr.kind)
                            || crate::design::editorial::is_negative_clause(&pr.detail);
                        rel_list = rel_list.child(
                            div()
                                .id(SharedString::from(format!("insp-rel-{k}-{idx}-{other}")))
                                .cursor_pointer()
                                .px(px(8.))
                                .py(px(6.))
                                .rounded(px(9.))
                                .bg(p.card_alt)
                                .hover(move |s| s.bg(p.card_hover))
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    a.pages.item = Some(other);
                                    cx.notify();
                                }))
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.))
                                        .when_some(self.state.item_image(other), |el, im| {
                                            el.child(img(im).size(px(22.)))
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.text)
                                                .child(oname),
                                        )
                                        .child(status_badge(
                                            pr.kind.clone(),
                                            if is_conflict { p.danger } else { p.success },
                                            if is_conflict { p.danger_soft } else { p.success_soft },
                                            if is_conflict { p.danger } else { p.success },
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .line_height(relative(1.4))
                                        .text_color(if is_conflict {
                                            p.danger
                                        } else {
                                            p.text_secondary
                                        })
                                        .child(pr.detail.clone()),
                                ),
                        );
                    }
                    doc = doc.child(rel_list);
                }
            }

            let mut footer = row()
                .flex_shrink_0()
                .p(px(10.))
                .bg(p.card_alt)
                .border_t_1()
                .border_color(p.border)
                .child(act(
                    p,
                    cx,
                    "open-doc",
                    "完整档案",
                    true,
                    move |a, _, _| {
                        a.pages.full_object_item = Some(k);
                    },
                ))
                .child(act(
                    p,
                    cx,
                    "lookup-pair",
                    "02.6 实验室",
                    false,
                    move |a, w, cx| a.open_lab(11, k.to_string(), w, cx),
                ));
            if self.state.active_snapshot.is_some() {
                let col_now = self.state.effective_item_collected(k);
                footer = footer.child(choice(
                    p,
                    cx,
                    "insp-toggle-col",
                    if col_now { "改未收集" } else { "标已收集" },
                    false,
                    move |a, _, _| {
                        a.state.toggle_draft_item_collected(k);
                        a.show_toast_text(true, format!("已暂存至底栏事务条：C{k} 收集状态"));
                    },
                ));
            }
            right = right
                .child(inspector_header(
                    p,
                    cx,
                    format!("C{k:03}"),
                    it.name_zh.clone(),
                    "enc-insp-collapse",
                    |a, _, _| a.pages.inspector_open = false,
                ))
                .child(hero)
                .child(
                    div()
                        .id(SharedString::from(format!("file-doc-{k}")))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(doc),
                )
                .child(footer);
        } else {
            right = right
                .child(inspector_header(
                    p,
                    cx,
                    "INSP",
                    "上下文检视器",
                    "enc-insp-collapse-empty",
                    |a, _, _| a.pages.inspector_open = false,
                ))
                .child(
                    stack()
                        .p(space::S4)
                        .gap(space::S2)
                        .child(label(p, "点击左侧矩阵或索引条目查看档案详情。"))
                        .child(row().child(kbd_hint(p, "Ctrl+K")).child(label(p, "快速搜索全库道具"))),
                );
        }

        stack()
            .flex_1()
            .gap(space::S2)
            .child(top.flex_shrink_0())
            .child(
                div().min_h_0().flex_1().w_full().child(
                    resizable_inspector_workspace(
                        "enc-resizable-split",
                        &self.items_split,
                        left.into_any_element(),
                        right.into_any_element(),
                        self.pages.inspector_open,
                        if self.pages.narrow { 320. } else { 380. },
                    ),
                ),
            )
            .into_any_element()
    }
}

impl AtlasApp {
    pub fn character_matrix(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        use MarkCompletion::*;
        let chars = self
            .state
            .catalog
            .characters
            .iter()
            .filter(|c| match self.state.char_filter {
                CharacterFilter::All => true,
                CharacterFilter::Regular => !c.is_tainted,
                CharacterFilter::Tainted => c.is_tainted,
            })
            .collect::<Vec<_>>();
        let writable = self
            .state
            .active_snapshot
            .as_ref()
            .is_some_and(|s| s.layout.writable());
        let active = chars
            .iter()
            .find(|c| Some(c.id) == self.state.selected_character_id)
            .or_else(|| chars.first())
            .copied();
        let selected = active.map(|c| c.id);
        let total_hard_done: usize = chars
            .iter()
            .map(|c| {
                MarkKind::ALL_POST_IT
                    .iter()
                    .filter(|&&m| self.state.effective_mark(c.id, m).is_hard())
                    .count()
            })
            .sum();
        let total_slots = chars.len() * MarkKind::ALL_POST_IT.len();
        let mut strip = row()
            .child(crate::design::editorial::index_number(p, "04", true))
            .child(heading(p, "角色通关矩阵"))
            .child(mono(p, format!("困难 {total_hard_done}/{total_slots}")));
        for (key, t) in [
            (CharacterFilter::All, "全部 34"),
            (CharacterFilter::Regular, "表角色 17"),
            (CharacterFilter::Tainted, "堕化 17"),
        ] {
            strip = strip.child(choice(
                p,
                cx,
                format!("cf{key:?}"),
                t,
                key == self.state.char_filter,
                move |a, _, _| {
                    a.state.char_filter = key;
                    a.pages.marked.clear();
                },
            ));
        }
        strip = strip
            .child(div().flex_1())
            .child(mono(p, "— 未通"))
            .child(mono(p, "○ 普通").text_color(p.warning))
            .child(mono(p, "★ 困难").text_color(p.danger));
        if !self.pages.inspector_open {
            strip = strip.child(choice(
                p,
                cx,
                "char-open-insp",
                "展开 Inspector [",
                true,
                |a, _, _| a.pages.inspector_open = true,
            ));
        }
        let compact = self.pages.narrow;
        let span = if compact { 109. } else { 142. };
        let focus_mark = self.pages.focus_mark;
        let mut head = line(p)
            .h(px(54.))
            .px(px(10.))
            .gap(px(2.))
            .border_b_1()
            .border_color(p.hairline);
        let ids = chars.iter().map(|c| c.id).collect::<Vec<_>>();
        let all = ids.iter().all(|k| self.pages.marked.contains(k));
        head = head.child(
            div()
                .w(px(span))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(check(
                    p,
                    cx,
                    "all-characters",
                    all,
                    writable,
                    move |a, _, _| {
                        a.pages.marked.clear();
                        if !all {
                            a.pages.marked.extend(ids.iter().copied());
                        }
                    },
                ))
                .child(label(p, "角色 / 首领")),
        );
        for mark in MarkKind::ALL_POST_IT {
            let is_col = focus_mark == Some(mark);
            let mut cell = stack()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .py(px(4.))
                .rounded(px(8.))
                .when(is_col, |el| el.bg(p.accent_soft));
            if let Some(im) = self.state.boss_image(mark) {
                cell = cell.child(img(im).size(px(if compact { 17. } else { 22. })));
            }
            let caption = match mark {
                MarkKind::MomsHeart => "心脏",
                MarkKind::BlueBaby => "???",
                MarkKind::MegaSatan => "超撒",
                MarkKind::Greedier => "贪婪",
                MarkKind::Delirium => "精神",
                MarkKind::BossRush => "BR",
                _ => mark_short_zh(mark),
            };
            head = head.child(
                cell.child(
                    label(p, caption)
                        .text_size(px(if compact { 9. } else { 10. }))
                        .text_color(if is_col { p.accent } else { p.text_muted })
                        .font_weight(if is_col { FontWeight::BOLD } else { FontWeight::MEDIUM })
                        .whitespace_nowrap(),
                ),
            );
        }
        let mut body = div()
            .id("marks-rows")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(4.))
            .py(px(4.));
        for c in &chars {
            let cid = c.id;
            let picked = Some(cid) == selected;
            let checked = self.pages.marked.contains(&cid);
            // 开放式行高亮（无密集网格线）
            let mut bar = line(p)
                .px(px(6.))
                .gap(px(2.))
                .h(px(36.))
                .rounded(px(10.))
                .bg(if picked {
                    p.card_selected
                } else if checked {
                    p.info_soft
                } else {
                    rgba(0x00000000)
                })
                .hover(move |s| s.bg(p.card_hover));
            let mut avatar = div()
                .id(SharedString::from(format!("ch-profile{cid}")))
                .cursor_pointer()
                .flex_1()
                .min_w_0()
                .flex()
                .gap(px(4.))
                .items_center()
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.state.selected_character_id = Some(cid);
                    cx.notify();
                }));
            if let Some(im) = self.state.char_image(cid) {
                avatar = avatar.child(img(im).size(px(if compact { 20. } else { 25. })));
            }
            avatar = avatar.child(
                div()
                    .text_xs()
                    .truncate()
                    .text_color(if picked { p.accent } else { p.text })
                    .font_weight(if picked {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .child(c.name_zh.clone()),
            );
            bar = bar.child(
                div()
                    .w(px(span))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(check(
                        p,
                        cx,
                        format!("mark-sel{cid}"),
                        checked,
                        writable,
                        move |a, _, _| {
                            if !a.pages.marked.remove(&cid) {
                                a.pages.marked.insert(cid);
                            }
                            a.state.selected_character_id = Some(cid);
                        },
                    ))
                    .child(avatar),
            );
            for mark in MarkKind::ALL_POST_IT {
                let val = self.state.effective_mark(cid, mark);
                let changed = self.state.editor_patch.marks.contains_key(&(cid, mark));
                let is_col = focus_mark == Some(mark);
                // 取消 408 个标记格子的独立矩形背景与四边描边：
                // 保留完整矩形点击热区，仅绘制圆点/空心环/星形状态图标 + 轻柔行列高亮
                let symbol: AnyElement = if self.state.active_snapshot.is_none() {
                    div()
                        .w(px(4.))
                        .h(px(4.))
                        .rounded(px(999.))
                        .bg(p.border)
                        .into_any_element()
                } else {
                    match val {
                        NotBeaten => div()
                            .w(px(5.))
                            .h(px(5.))
                            .rounded(px(999.))
                            .bg(p.border_strong)
                            .into_any_element(),
                        Normal => div()
                            .w(px(12.))
                            .h(px(12.))
                            .rounded(px(999.))
                            .border_2()
                            .border_color(p.warning)
                            .into_any_element(),
                        Hard => div()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(999.))
                            .bg(if changed { p.accent_soft } else { p.danger_soft })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.danger)
                            .child("★")
                            .into_any_element(),
                    }
                };
                bar = bar.child(
                    div()
                        .id(SharedString::from(format!("matrix-{cid}-{mark:?}")))
                        .flex_1()
                        .min_w_0()
                        .h(px(32.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if is_col && !picked {
                            rgba(0xB84F1F0E)
                        } else {
                            rgba(0x00000000)
                        })
                        .when(changed, |el| el.border_1().border_color(p.accent))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.card_alt))
                        .on_click(cx.listener(move |a, _, _, cx| {
                            a.state.selected_character_id = Some(cid);
                            a.pages.focus_mark = Some(mark);
                            if writable {
                                a.state.cycle_draft_mark(cid, mark);
                                a.state.pending_write = None;
                            }
                            cx.notify();
                        }))
                        .child(symbol),
                );
            }
            body = body.child(bar);
        }
        let grid = surface(p).size_full().child(head).child(body);
        let mut detail = surface(p)
            .size_full()
            .rounded(px(20.))
            .shadow(p.floating_shadows());
        if let Some(c) = active {
            let cid = c.id;
            detail = detail.child(crate::design::functional::inspector_header(
                p,
                cx,
                format!("P{cid:02}"),
                c.name_zh.clone(),
                "char-insp-collapse",
                |a, _, _| a.pages.inspector_open = false,
            ));
            let hard = MarkKind::ALL_POST_IT
                .iter()
                .filter(|&&m| self.state.effective_mark(cid, m).is_hard())
                .count();
            let beaten = MarkKind::ALL_POST_IT
                .iter()
                .filter(|&&m| self.state.effective_mark(cid, m).is_beaten())
                .count();
            let mut hero = row().gap(px(9.));
            if let Some(im) = self.state.char_image(cid) {
                hero = hero.child(img(im).size(px(47.)));
            }
            hero = hero.child(
                stack()
                    .gap(px(3.))
                    .child(heading(p, c.name_zh.clone()))
                    .child(label(p, c.name_en.clone())),
            );
            let mut doc = stack()
                .gap(px(10.))
                .p(px(13.))
                .child(hero)
                .child(label(
                    p,
                    if self.state.active_snapshot.is_some() {
                        format!("已通关 {beaten} / 12    困难 {hard} / 12")
                    } else {
                        "尚未载入存档".into()
                    },
                ))
                .child(meter(p, hard, 12))
                .child(label(p, crate::game_lore::character_intro_zh(cid)))
                .child(heading(p, "角色解锁"))
                .child(label(p, c.unlock_method_zh.clone()));
            let mark = self.pages.focus_mark.unwrap_or(MarkKind::MomsHeart);
            doc = doc.child(heading(p, format!("{} · 奖励", mark.display_zh())));
            for r in self
                .state
                .catalog
                .mark_rewards
                .iter()
                .filter(|r| r.character_id == cid && r.mark_kind == mark)
            {
                let k = r.reward_item_id;
                doc = doc.child(label(p, r.reward_name_zh.clone()).text_color(p.accent));
                if let Some(id) = k {
                    doc = doc.child(self.item_buttons(p, cx, &format!("mark-loot-{id}"), &[id]));
                }
                if let Some(a) = r
                    .achievement_id
                    .and_then(|n| self.state.catalog.achievements.iter().find(|x| x.id == n))
                {
                    doc = doc.child(label(p, a.unlock_method_zh.clone()));
                }
            }
            doc = doc.child(label(
                p,
                "点头像查看角色。点标记可依次切换困难、普通与未通关，描边表示待写入。",
            ));
            detail = detail.child(
                div()
                    .id(SharedString::from(format!("role-doc-{cid}")))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(doc),
            );
        }
        let count = self.pages.marked.len();
        let mut footer = row()
            .bg(p.card)
            .rounded(px(14.))
            .px(px(12.))
            .py(px(8.))
            .flex_shrink_0();
        if writable {
            footer = footer.child(label(
                p,
                if count == 0 {
                    "当前角色".into()
                } else {
                    format!("已选 {count} 人")
                },
            ));
            for (t, v) in [
                ("全困难", Hard),
                ("全普通", Normal),
                ("清除标记", NotBeaten),
            ] {
                footer = footer.child(choice(
                    p,
                    cx,
                    format!("bulk-m{v:?}"),
                    t,
                    false,
                    move |a, _, _| {
                        let mut ids = a.pages.marked.clone();
                        if ids.is_empty() {
                            ids.extend(selected);
                        }
                        for k in ids {
                            a.state.set_char_all_marks(k, v);
                        }
                        a.state.pending_write = None;
                    },
                ));
            }
            footer = footer
                .child(choice(
                    p,
                    cx,
                    "award-link",
                    "联动奖励",
                    self.state.editor_link_mark_achievements,
                    |a, _, _| {
                        a.state.editor_link_mark_achievements =
                            !a.state.editor_link_mark_achievements
                    },
                ))
                .child(div().flex_1())
                .child(act(
                    p,
                    cx,
                    "view-mark-patch",
                    format!("核对草稿 · {}", self.state.editor_patch.change_count()),
                    true,
                    |a, _, _| {
                        a.state.active_tab = ActiveTab::Workshop;
                        a.state.workshop_tab = WorkshopSubTab::Advanced;
                        a.pages.review = true;
                        a.studio.preview_page = 0;
                    },
                ));
        } else {
            footer = footer
                .child(label(p, "只读浏览 · 载入支持编辑的存档后可更改标记"))
                .child(act(
                    p,
                    cx,
                    "matrix-import",
                    "导入存档",
                    true,
                    |a, _, cx| a.open_file_picker(cx),
                ));
        }
        stack()
            .size_full()
            .gap(px(8.))
            .child(strip.flex_shrink_0())
            .child(
                div().flex_1().min_h_0().w_full().child(
                    crate::design::functional::resizable_inspector_workspace(
                        "chars-resizable-split",
                        &self.chars_split,
                        grid.into_any_element(),
                        detail.into_any_element(),
                        self.pages.inspector_open,
                        if compact { 300. } else { 350. },
                    ),
                ),
            )
            .child(footer)
            .into_any_element()
    }
}

impl AtlasApp {
    pub fn achievement_index(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        use crate::app_state::{AchViewMode, AchievementFilter};
        let snap = self.state.active_snapshot.as_ref();
        let q = self.state.ach_search_query.trim().to_lowercase();
        let mut tools = row()
            .child(crate::design::editorial::index_number(p, "05", true))
            .child(heading(p, "成就解锁链"))
            .child(
                div()
                    .min_w(px(170.))
                    .flex_1()
                    .child(Input::new(&self.ach_search_input).cleanable(true)),
            );
        for (state, title) in [
            (AchievementFilter::All, "全部"),
            (AchievementFilter::Unlocked, "已解锁"),
            (AchievementFilter::Locked, "未解锁"),
        ] {
            if snap.is_some() || state == AchievementFilter::All {
                tools = tools.child(choice(
                    p,
                    cx,
                    format!("ach-filter-{title}"),
                    title,
                    state == self.state.ach_filter,
                    move |a, _, _| a.state.ach_filter = state,
                ));
            }
        }
        tools = tools.child(act(
            p,
            cx,
            "show-challenges",
            "挑战清单 (45)",
            false,
            |a, _, _| a.state.ach_view_mode = AchViewMode::Challenges,
        ));
        if !self.pages.inspector_open {
            tools = tools.child(choice(
                p,
                cx,
                "ach-open-insp",
                "展开解锁链 [",
                true,
                |a, _, _| a.pages.inspector_open = true,
            ));
        }
        let mut groups = [0usize; 6];
        let mut matches = vec![];
        for a in &self.state.catalog.achievements {
            let unlocked = snap.map(|s| s.is_achievement_unlocked(a.id));
            if snap.is_some()
                && match self.state.ach_filter {
                    AchievementFilter::All => false,
                    AchievementFilter::Unlocked => unlocked != Some(true),
                    AchievementFilter::Locked => unlocked != Some(false),
                }
            {
                continue;
            }
            if !q.is_empty()
                && !format!(
                    "{} {} {} {}",
                    a.id,
                    a.name_zh,
                    a.name_en.as_deref().unwrap_or_default(),
                    a.unlock_method_zh
                )
                .to_lowercase()
                .contains(&q)
            {
                continue;
            }
            let group = if a.mark_kind.is_some() {
                1
            } else if a.unlock_method_zh.starts_with("完成挑战 #") {
                2
            } else if a.reward_kind == "item" {
                3
            } else if matches!(a.reward_kind.as_str(), "trinket" | "card" | "pill" | "rune") {
                4
            } else {
                5
            };
            groups[0] += 1;
            groups[group] += 1;
            if self.pages.group == 0 || self.pages.group == group {
                matches.push(a);
            }
        }
        let mut facets = row();
        for (k, title) in [
            "全部来源",
            "角色标记",
            "挑战奖励",
            "其他道具",
            "消耗品与饰品",
            "其他条件",
        ]
        .iter()
        .enumerate()
        {
            facets = facets.child(choice(
                p,
                cx,
                format!("reward-kind{k}"),
                format!("{title}  {}", groups[k]),
                k == self.pages.group,
                move |a, _, _| {
                    a.pages.group = k;
                    a.pages.ach = None;
                },
            ));
        }
        let current = matches
            .iter()
            .find(|a| Some(a.id) == self.pages.ach)
            .or_else(|| matches.first())
            .copied();
        let mut list = div()
            .id(SharedString::from(format!(
                "ach-list-{}-{:?}-{}",
                self.pages.group, self.state.ach_filter, q
            )))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if matches.is_empty() {
            list = list.child(label(p, "当前条件下没有成就，试试其他筛选。").p(px(16.)));
        }
        for a in &matches {
            let id = a.id;
            let unlocked = snap.map(|s| s.is_achievement_unlocked(id));
            let picked = current.is_some_and(|i| i.id == id);
            let mut entry = div()
                .id(SharedString::from(format!("award-row{id}")))
                .cursor_pointer()
                .h(px(38.))
                .px(px(10.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .bg(if picked { p.card_selected } else { rgba(0x00000000) })
                .hover(move |s| {
                    if picked {
                        s.bg(p.card_selected)
                    } else {
                        s.bg(p.card_hover)
                    }
                })
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.pages.ach = Some(id);
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(6.))
                        .rounded(px(999.))
                        .flex_shrink_0()
                        .bg(match unlocked {
                            Some(true) => p.success,
                            Some(false) => if picked { p.accent } else { p.border_strong },
                            None => p.border_strong,
                        }),
                )
                .child(mono(p, format!("#{id:03}")).w(px(40.)));
            if let Some(im) = a.character_id.and_then(|k| self.state.char_image(k)) {
                entry = entry.child(img(im).size(px(23.)));
            }
            entry = entry.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(if picked { FontWeight::BOLD } else { FontWeight::MEDIUM })
                    .child(a.name_zh.clone()),
            );
            if !self.pages.narrow {
                entry = entry.child(
                    label(p, a.unlock_method_zh.clone())
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                );
            }
            list = list.child(
                entry.child(
                    label(
                        p,
                        match unlocked {
                            Some(true) => "已解锁",
                            Some(false) => "未解锁",
                            None => "—",
                        },
                    )
                    .w(px(46.))
                    .text_right()
                    .text_color(if unlocked == Some(true) {
                        p.success
                    } else {
                        p.text_muted
                    }),
                ),
            );
        }
        // 左侧成就目录直接落在连续开放画布上（无封闭四边描边）
        let mut left = stack()
            .size_full()
            .gap(px(4.))
            .child(pane_title(p, "编号　 成就名称与解锁条件"))
            .child(list);
        if snap.is_some() && !matches.is_empty() {
            let mut bulk = row()
                .flex_shrink_0()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(12.))
                .bg(p.card)
                .child(mono(p, format!("筛选内 {} 项", matches.len())));
            for (value, title) in [(true, "批量解锁"), (false, "批量取消")] {
                let ids = matches.iter().map(|a| a.id).collect::<Vec<_>>();
                bulk = bulk.child(choice(
                    p,
                    cx,
                    format!("ach-all-{value}"),
                    title,
                    false,
                    move |a, _, _| {
                        for &k in &ids {
                            a.state.set_draft_achievement(k, value);
                        }
                        a.to_draft();
                    },
                ));
            }
            left = left.child(bulk);
        }
        // 右侧：悬浮 20px 连续节点路径解锁链（①前置节点路径 → ②目标动作 → ③成就节点 → ④奖励产出）
        let mut detail = surface(p)
            .size_full()
            .rounded(px(20.))
            .shadow(p.floating_shadows());
        if let Some(a) = current {
            use crate::design::{
                editorial::section_marker,
                foundation::status_badge,
                functional::inspector_header,
                tokens::{space, EditorialTokens},
            };
            let et = EditorialTokens::from_palette(p);
            let id = a.id;
            let unlocked_now = snap.map(|s| s.is_achievement_unlocked(id));
            let dep_steps = isaac_atlas_core::resolve_goal_chain(
                &isaac_atlas_core::GoalRef::Achievement(id),
                self.state.report.as_ref(),
                &self.state.catalog,
            )
            .map(|plan| plan.steps)
            .unwrap_or_default();
            let rewards = self
                .state
                .catalog
                .items
                .iter()
                .filter(|x| x.achievement_id == Some(id))
                .map(|x| x.id)
                .collect::<Vec<_>>();

            let mut doc = stack().gap(space::S4).px(space::S4).py(space::S3);

            // Stage ① 连续垂直节点路径（取消独立步骤卡片框，用连续路径线 + 圆形状态节点串起前置依赖）
            let mut pre_box = stack().gap(px(4.)).child(section_marker(
                p,
                "01",
                "前置依赖路径",
                Some(format!("{} 个节点", dep_steps.len()).into()),
            ));
            if dep_steps.is_empty() {
                pre_box = pre_box.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .py(px(6.))
                        .child(div().size(px(10.)).rounded(px(999.)).bg(p.success))
                        .child(label(p, "直达节点 · 无额外前置依赖，可直接推进当前目标。")),
                );
            } else {
                let first_pending = dep_steps.iter().position(|s| !s.completed);
                let step_total = dep_steps.len();
                let mut timeline = stack().gap(px(0.)).pt(px(4.));
                for (si, step) in dep_steps.iter().enumerate() {
                    let done = step.completed;
                    let is_next = first_pending == Some(si);
                    let is_last = si + 1 == step_total;

                    let node_dot = if done {
                        div()
                            .size(px(12.))
                            .rounded(px(999.))
                            .bg(p.success)
                            .into_any_element()
                    } else if is_next {
                        div()
                            .size(px(16.))
                            .rounded(px(999.))
                            .bg(p.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(div().size(px(8.)).rounded(px(999.)).bg(et.accent_primary))
                            .into_any_element()
                    } else {
                        div()
                            .size(px(10.))
                            .rounded(px(999.))
                            .border_2()
                            .border_color(p.border_strong)
                            .bg(p.card)
                            .into_any_element()
                    };

                    timeline = timeline.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(px(12.))
                            // 左侧连续节点脊柱（圆形节点 + 延伸向下一节点的连续细线）
                            .child(
                                div()
                                    .w(px(18.))
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .child(
                                        div()
                                            .h(px(20.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(node_dot),
                                    )
                                    .when(!is_last, |el| {
                                        el.child(
                                            div()
                                                .w(px(2.))
                                                .flex_1()
                                                .min_h(px(22.))
                                                .bg(if done { p.success } else { p.hairline }),
                                        )
                                    }),
                            )
                            // 右侧开放排版内容（无外框，直接依附节点路径）
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .pb(px(if is_last { 4. } else { 14. }))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        row()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_sm()
                                                    .font_weight(if is_next {
                                                        FontWeight::BOLD
                                                    } else {
                                                        FontWeight::SEMIBOLD
                                                    })
                                                    .text_color(if done {
                                                        p.text_secondary
                                                    } else {
                                                        p.text
                                                    })
                                                    .child(format!("{:02} · {}", si + 1, step.title_zh)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(if done {
                                                        p.success
                                                    } else if is_next {
                                                        et.accent_primary
                                                    } else {
                                                        p.text_muted
                                                    })
                                                    .child(if done {
                                                        "已达成"
                                                    } else if is_next {
                                                        "当前节点"
                                                    } else {
                                                        "后续"
                                                    }),
                                            ),
                                    )
                                    .child(label(p, step.detail_zh.clone())),
                            ),
                    );
                }
                pre_box = pre_box.child(timeline);
            }
            doc = doc.child(pre_box);

            // Stage ② 目标动作（开放柔和色块，未解锁时高亮目标条件）
            let mut action_box = stack()
                .gap(px(8.))
                .child(section_marker(p, "02", "目标动作与触发条件", None))
                .child(
                    div()
                        .px(space::S3)
                        .py(space::S2)
                        .rounded(px(12.))
                        .bg(if unlocked_now == Some(true) {
                            p.success_soft
                        } else if unlocked_now == Some(false) {
                            p.danger_soft
                        } else {
                            p.card_alt
                        })
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .line_height(relative(1.45))
                        .text_color(if unlocked_now == Some(true) {
                            p.success
                        } else if unlocked_now == Some(false) {
                            p.danger
                        } else {
                            p.text
                        })
                        .child(a.unlock_method_zh.clone()),
                );
            if let Some(cid) = a.character_id {
                let cname = self
                    .state
                    .catalog
                    .characters
                    .iter()
                    .find(|c| c.id == cid)
                    .map(|c| c.name_zh.clone())
                    .unwrap_or_else(|| format!("角色 #{cid}"));
                let mut role_row = row().gap(space::S2);
                if let Some(im) = self.state.char_image(cid) {
                    role_row = role_row.child(img(im).size(px(30.)));
                }
                role_row = role_row
                    .child(div().text_sm().font_weight(FontWeight::BOLD).child(cname))
                    .child(div().flex_1())
                    .child(choice(
                        p,
                        cx,
                        "ach-role",
                        "定位角色标记 →",
                        false,
                        move |a, _, _| {
                            a.state.selected_character_id = Some(cid);
                            a.state.char_filter = CharacterFilter::All;
                            a.pages.character_notes = false;
                            a.state.active_tab = ActiveTab::Characters;
                        },
                    ));
                action_box = action_box.child(role_row);
            }
            for d in isaac_atlas_core::workbench::counters()
                .iter()
                .filter(|d| d.editable && d.achievement == Some(id))
            {
                if let (Some(n), Some(goal)) = (
                    snap.and_then(|s| s.event_counters.get(d.id as usize)),
                    d.goal,
                ) {
                    let k = d.id;
                    action_box = action_box
                        .child(
                            row()
                                .justify_between()
                                .child(label(p, d.name.clone()))
                                .child(mono(p, format!("{n} / {goal}"))),
                        )
                        .child(meter(p, (*n).min(goal) as usize, goal as usize))
                        .child(choice(
                            p,
                            cx,
                            "ach-next",
                            "设为差一次触发（写入草稿）",
                            false,
                            move |a, _, _| {
                                a.state
                                    .editor_patch
                                    .counters
                                    .insert(k, goal.saturating_sub(1));
                                a.to_draft();
                            },
                        ));
                }
            }
            doc = doc.child(action_box);

            // Stage ③ 当前成就终点（无 2px 重框，以状态色柔和浮显）
            let mut ach_node = stack()
                .gap(px(8.))
                .child(section_marker(p, "03", format!("终点成就 #{id:03}"), None))
                .child(
                    div()
                        .p(space::S3)
                        .rounded(px(14.))
                        .bg(if unlocked_now == Some(true) {
                            p.success_soft
                        } else {
                            p.card_alt
                        })
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            row()
                                .justify_between()
                                .child(heading(p, a.name_zh.clone()))
                                .child(status_badge(
                                    match unlocked_now {
                                        Some(true) => "已解锁",
                                        Some(false) => "未解锁",
                                        None => "离线浏览",
                                    },
                                    if unlocked_now == Some(true) { p.success } else { p.warning },
                                    p.card,
                                    if unlocked_now == Some(true) { p.success } else { p.warning },
                                )),
                        )
                        .when_some(a.name_en.clone(), |el, en| el.child(label(p, en))),
                );
            if let Some(s) = snap {
                let value = !s.is_achievement_unlocked(id);
                ach_node = ach_node.child(row().child(act(
                    p,
                    cx,
                    "ach-stage",
                    if value {
                        "加入底栏解锁草稿"
                    } else {
                        "加入底栏取消草稿"
                    },
                    true,
                    move |a, _, _| {
                        a.state.set_draft_achievement(id, value);
                        a.show_toast_text(true, format!("已暂存至底栏事务条：成就 #{id}"));
                    },
                )));
            }
            doc = doc.child(ach_node);

            // Stage ④ 解锁奖励（可点击直达百科）
            let mut reward_box = stack().gap(px(6.)).child(section_marker(
                p,
                "04",
                format!("解锁产出奖励 ({})", rewards.len()),
                None,
            ));
            if !rewards.is_empty() {
                reward_box = reward_box.child(self.item_buttons(p, cx, "award-doc", &rewards));
            } else {
                reward_box = reward_box.child(label(
                    p,
                    format!("奖励类别：{}（非收集品道具或系统机制解锁）", a.reward_kind),
                ));
            }
            doc = doc.child(reward_box);

            detail = detail
                .child(inspector_header(
                    p,
                    cx,
                    format!("#{id:03}"),
                    a.name_zh.clone(),
                    "ach-insp-collapse",
                    |a, _, _| a.pages.inspector_open = false,
                ))
                .child(
                    div()
                        .id(SharedString::from(format!("award-detail-{id}")))
                        .min_h_0()
                        .flex_1()
                        .overflow_y_scroll()
                        .child(doc),
                );
        }
        stack()
            .size_full()
            .gap(px(8.))
            .child(tools.flex_shrink_0())
            .child(facets.flex_shrink_0())
            .child(
                div().min_h_0().flex_1().w_full().child(
                    crate::design::functional::resizable_inspector_workspace(
                        "ach-resizable-split",
                        &self.ach_split,
                        left.into_any_element(),
                        detail.into_any_element(),
                        self.pages.inspector_open,
                        if self.pages.narrow { 320. } else { 410. },
                    ),
                ),
            )
            .into_any_element()
    }
    pub fn overview_progress(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        use crate::design::{
            editorial::{display_heading, fluid_hero_sweep, oversized_metric},
            foundation::{kbd_hint, progress_strip},
            motion::{anchor_reveal, is_reduced_motion},
            tokens::{space, EditorialTokens},
        };

        let et = EditorialTokens::from_palette(p);
        let reduced = is_reduced_motion(cx);

        let Some(report) = &self.state.report else {
            let welcome = div()
                .relative()
                .w_full()
                .overflow_hidden()
                .rounded(px(24.))
                .bg(p.card)
                .child(fluid_hero_sweep(et.curve_primary, et.curve_secondary))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .p(space::S6)
                        .flex()
                        .flex_col()
                        .gap(space::S4)
                        .child(display_heading(
                            p,
                            "01",
                            "以撒档案馆 · 就绪",
                            "OFFLINE ARCHIVE // 717 ITEMS · 641 ACHIEVEMENTS",
                        ))
                        .child(
                            row()
                                .gap(space::S3)
                                .child(label(
                                    p,
                                    "导入本地 DAT 存档即可展开进度分析、事务编辑与任务简报；也可直接离线查阅全库图鉴与实验室。",
                                ))
                                .child(div().flex_1())
                                .child(act(
                                    p,
                                    cx,
                                    "start-file",
                                    "选择存档 (.dat)",
                                    true,
                                    |a, _, cx| a.open_file_picker(cx),
                                ))
                                .child(act(
                                    p,
                                    cx,
                                    "start-atlas",
                                    "进入百科全书",
                                    false,
                                    |a, _, _| {
                                        a.state.active_tab = ActiveTab::Items;
                                        a.state.items_view_mode = ItemsViewMode::Browse;
                                    },
                                ))
                                .child(kbd_hint(p, "Ctrl+K")),
                        ),
                );
            return anchor_reveal(
                format!("ov-hero-empty-{}", self.state.motion_epoch),
                reduced,
                welcome,
            );
        };

        let d = &report.dead_god;
        let save_file = self
            .state
            .active_save_path
            .as_ref()
            .and_then(|x| x.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("active.dat")
            .to_string();

        // 4 项核心进度直接落在连续开放画布上（无垂直硬壁、无四边方框，凭间距与色条成组）
        let mut bars = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(space::S4)
            .pt(space::S2);

        for (i, (code, t, n, max, fill, tab)) in [
            (
                "A1",
                "成就解锁",
                d.achievements_unlocked,
                d.achievements_total,
                et.accent_primary,
                ActiveTab::Achievements,
            ),
            (
                "A2",
                "道具图鉴",
                d.items_collected,
                d.items_total,
                p.success,
                ActiveTab::Items,
            ),
            (
                "A3",
                "困难标记",
                d.hard_marks,
                d.hard_marks_total,
                p.danger,
                ActiveTab::Characters,
            ),
            (
                "A4",
                "挑战完成",
                d.challenges_completed,
                d.challenges_total,
                p.info,
                ActiveTab::Achievements,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            bars = bars.child(
                stack()
                    .flex_1()
                    .min_w(px(150.))
                    .id(SharedString::from(format!("overview-meter-{i}")))
                    .cursor_pointer()
                    .gap(px(6.))
                    .px(space::S3)
                    .py(space::S2)
                    .rounded(px(12.))
                    .hover(move |s| s.bg(p.card))
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.state.active_tab = tab;
                        if i == 3 {
                            a.state.ach_view_mode = crate::app_state::AchViewMode::Challenges;
                        }
                        if i == 0 {
                            a.state.ach_view_mode = crate::app_state::AchViewMode::Achievements;
                            a.state.ach_filter = crate::app_state::AchievementFilter::Locked;
                            a.pages.group = 0;
                            a.pages.ach_cards = false;
                        }
                        if i == 1 {
                            a.state.items_view_mode = ItemsViewMode::Browse;
                            a.state.collected_filter = CollectedFilter::Uncollected;
                            a.state.page_index = 0;
                        }
                        if i == 2 {
                            a.pages.character_notes = false;
                        }
                        cx.notify();
                    }))
                    .child(
                        row()
                            .justify_between()
                            .child(
                                row()
                                    .gap(px(6.))
                                    .child(mono(p, code).text_color(fill))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(t),
                                    ),
                            )
                            .child(mono(p, format!("{n}/{max}")).font_weight(FontWeight::BOLD)),
                    )
                    .child(progress_strip(p, n, max, fill, 6.0))
                    .child(mono(p, format!("剩余 {} 项", max.saturating_sub(n)))),
            );
        }

        // 取消头部外框：直接落在连续画布之上，引入大型流体有机曲线构图
        let hero_block = div()
            .relative()
            .w_full()
            .overflow_hidden()
            .rounded(px(24.))
            .child(fluid_hero_sweep(et.curve_primary, et.curve_secondary))
            .child(
                div()
                    .relative()
                    .w_full()
                    .px(space::S6)
                    .py(space::S5)
                    .flex()
                    .flex_col()
                    .gap(space::S4)
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_end()
                            .justify_between()
                            .gap(space::S4)
                            .child(
                                stack()
                                    .gap(space::S3)
                                    .child(display_heading(
                                        p,
                                        "01",
                                        "档案进度总览",
                                        format!("DEAD GOD ARCHIVE // {save_file}"),
                                    ))
                                    .child(
                                        row()
                                            .gap(space::S2)
                                            .child(act(
                                                p,
                                                cx,
                                                "ov-go-planner-top",
                                                "展开下一局简报 →",
                                                true,
                                                |a, _, _| a.state.active_tab = ActiveTab::Planner,
                                            ))
                                            .child(choice(
                                                p,
                                                cx,
                                                "check-health",
                                                "诊断关联奖励",
                                                false,
                                                |a, _, _| {
                                                    a.state.active_tab = ActiveTab::Workshop;
                                                    a.state.workshop_tab = WorkshopSubTab::Health;
                                                    a.pages.review = false;
                                                },
                                            ))
                                            .child(choice(
                                                p,
                                                cx,
                                                "ov-go-workshop",
                                                "存档工坊",
                                                false,
                                                |a, _, _| {
                                                    a.state.active_tab = ActiveTab::Workshop;
                                                    a.state.workshop_tab = WorkshopSubTab::Advanced;
                                                },
                                            )),
                                    ),
                            )
                            .child(oversized_metric(
                                p,
                                format!("{:.1}", d.overall_percent),
                                "%",
                                "DEAD GOD 综合完成度",
                                self.pages.narrow,
                            )),
                    )
                    .child(bars),
            );

        anchor_reveal(
            format!("ov-hero-{}", self.state.motion_epoch),
            reduced,
            hero_block,
        )
    }
}
