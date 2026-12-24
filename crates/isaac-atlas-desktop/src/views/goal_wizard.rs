//! 目标反查与解锁依赖向导视图（支持多目标持久化置顶并同步至游戏内 Mod）。

use gpui_kit::component::input::Input;
use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{resolve_goal_chain, search_goals, DependencyStepKind, GoalRef};

use crate::motion;
use crate::style::Palette;
use crate::ui::{mark_short_zh, AtlasApp};

impl AtlasApp {
    pub(crate) fn render_goal_wizard_view(
        &mut self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let report = self.state.report.as_ref();
        let catalog = &self.state.catalog;
        let epoch = self.state.motion_epoch;

        let hits = search_goals(&self.state.goal_search_query, report, catalog, 18);
        let selected_goal = self
            .state
            .selected_goal
            .clone()
            .or_else(|| hits.first().map(|h| h.goal.clone()));
        let active_plan = selected_goal
            .as_ref()
            .and_then(|g| resolve_goal_chain(g, report, catalog));

        let pinned_plans: Vec<_> = self
            .state
            .prefs
            .pinned_goals
            .iter()
            .filter_map(|g| resolve_goal_chain(g, report, catalog))
            .collect();

        // 常用高价值反查快捷入口
        let quick_presets: [(&str, GoalRef); 6] = [
            ("神性 (C331)", GoalRef::Item(331)),
            ("错误王冠 (C689)", GoalRef::Item(689)),
            ("死亡证明 (C628)", GoalRef::Item(628)),
            ("堕化以撒", GoalRef::Character(17)),
            ("堕化游魂", GoalRef::Character(27)),
            ("金胶囊", GoalRef::Unlockable("U603".into())),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 顶部反查搜索栏与快捷芯片
            .child(
                div()
                    .relative()
                    .p(px(16.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child("目标反查与解锁依赖向导"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .child("输入想拿的道具、掉落物、角色、挑战或成就（支持「里游魂 / 药丸 / 撒旦」别名），一键倒推前置链并置顶同步至游戏内 Mod。"),
                                    ),
                            )
                            .child(motion::vektor_status_pill(
                                format!("置顶追踪 {} 项 · Mod 同步", pinned_plans.len()),
                                if pinned_plans.is_empty() {
                                    p.text_muted
                                } else {
                                    p.accent
                                },
                                if pinned_plans.is_empty() {
                                    p.neutral_soft
                                } else {
                                    p.accent_soft
                                },
                                if pinned_plans.is_empty() {
                                    p.border
                                } else {
                                    p.accent
                                },
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .rounded(px(8.))
                            .bg(p.input_bg)
                            .child(Input::new(&self.goal_search_input).cleanable(true)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("热门反查："),
                            )
                            .children(quick_presets.into_iter().map(|(label, gref)| {
                                let is_sel = selected_goal.as_ref() == Some(&gref);
                                div()
                                    .id(SharedString::from(format!("gw-pre-{}", gref.stable_key())))
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(999.))
                                    .bg(if is_sel { p.card_selected } else { p.card_alt })
                                    .border_1()
                                    .border_color(if is_sel { p.accent } else { p.border })
                                    .text_xs()
                                    .font_weight(if is_sel { FontWeight::BOLD } else { FontWeight::NORMAL })
                                    .text_color(if is_sel { p.accent } else { p.text_secondary })
                                    .hover(|s| s.bg(p.card_hover))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.selected_goal = Some(gref.clone());
                                        this.state.bump_motion();
                                        cx.notify();
                                    }))
                                    .child(label)
                            })),
                    ),
            )
            // 已置顶目标管理条（存在置顶时醒目展示）
            .when(!pinned_plans.is_empty(), |el| {
                el.child(
                    div()
                        .relative()
                        .p(px(14.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.accent)
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(motion::vektor_top_rim(0.0, p.accent, 14.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(motion::vektor_status_pill(
                                            "置顶追踪队列",
                                            p.accent,
                                            p.accent_soft,
                                            p.accent,
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .child("以下置顶目标会自动同步至游戏内 Mod，优先提示剩余缺口"),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("gw-clear-pins")
                                        .cursor_pointer()
                                        .px(px(9.))
                                        .py(px(3.))
                                        .rounded(px(999.))
                                        .bg(p.card_alt)
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .hover(|s| s.bg(p.danger_soft).text_color(p.danger))
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.state.clear_pinned_goals();
                                            cx.notify();
                                        }))
                                        .child("清空置顶"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(8.))
                                .children(pinned_plans.iter().map(|pl| {
                                    let g_sel = pl.goal.clone();
                                    let g_rm = pl.goal.clone();
                                    div()
                                        .px(px(10.))
                                        .py(px(6.))
                                        .rounded(px(10.))
                                        .bg(p.card_alt)
                                        .border_1()
                                        .border_color(if pl.is_fully_done { p.success } else { p.border_strong })
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("gw-pin-sel-{}", g_sel.stable_key())))
                                                .cursor_pointer()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .on_click(cx.listener(move |this, _, _w, cx| {
                                                    this.state.selected_goal = Some(g_sel.clone());
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(p.text)
                                                        .child(pl.title_zh.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(if pl.is_fully_done { p.success } else { p.warning })
                                                        .child(pl.remaining_summary_zh.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("gw-pin-rm-{}", g_rm.stable_key())))
                                                .cursor_pointer()
                                                .px(px(5.))
                                                .py(px(2.))
                                                .rounded(px(6.))
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .hover(|s| s.bg(p.danger_soft).text_color(p.danger))
                                                .on_click(cx.listener(move |this, _, _w, cx| {
                                                    this.state.unpin_goal(&g_rm);
                                                    cx.notify();
                                                }))
                                                .child("✕"),
                                        )
                                })),
                        ),
                )
            })
            // 主体双栏：左匹配列表 + 右依赖链详情
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(14.))
                    // 左栏：候选目标列表（限高可滚动，彻底消除右侧底部大面积留白）
                    .child(
                        div()
                            .relative()
                            .w(px(330.))
                            .min_w(px(260.))
                            .max_w_full()
                            .p(px(14.))
                            .rounded(px(16.))
                            .bg(p.card)
                            .border_1()
                            .border_color(p.border)
                            .shadow(p.card_shadows())
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_muted)
                                            .child("匹配目标列表"),
                                    )
                                    .child(motion::vektor_status_pill(
                                        format!("{} 条", hits.len()),
                                        p.info,
                                        p.info_soft,
                                        p.info,
                                    )),
                            )
                            .child(
                                div()
                                    .id("goal-candidates-scroll")
                                    .w_full()
                                    .max_h(px(560.))
                                    .overflow_y_scroll()
                                    .pr(px(2.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(7.))
                                    .children(hits.into_iter().map(|hit| {
                                        let is_sel = selected_goal.as_ref() == Some(&hit.goal);
                                        let is_pinned = self.state.is_goal_pinned(&hit.goal);
                                        let gref = hit.goal.clone();
                                        div()
                                            .id(SharedString::from(format!(
                                                "gw-hit-{}",
                                                gref.stable_key()
                                            )))
                                            .cursor_pointer()
                                            .p(px(10.))
                                            .rounded(px(10.))
                                            .bg(if is_sel { p.card_selected } else { p.card_alt })
                                            .border_1()
                                            .border_color(if is_sel { p.accent } else { p.border })
                                            .hover(|s| s.bg(p.card_hover))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.selected_goal = Some(gref.clone());
                                                this.state.bump_motion();
                                                cx.notify();
                                            }))
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(px(6.))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(p.text)
                                                            .truncate()
                                                            .child(hit.title_zh),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(px(4.))
                                                            .when(is_pinned, |el| {
                                                                el.child(motion::vektor_status_pill(
                                                                    "置顶",
                                                                    p.accent,
                                                                    p.accent_soft,
                                                                    p.accent,
                                                                ))
                                                            })
                                                            .child(motion::vektor_status_pill(
                                                                hit.category_zh,
                                                                if hit.done { p.success } else { p.info },
                                                                if hit.done { p.success_soft } else { p.info_soft },
                                                                if hit.done { p.success } else { p.info },
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .truncate()
                                                    .child(hit.subtitle_zh),
                                            )
                                    })),
                            ),
                    )
                    // 右栏：前置依赖步骤时间轴
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(320.))
                            .max_w_full()
                            .child(match active_plan {
                                Some(plan) => {
                                    let is_pinned = self.state.is_goal_pinned(&plan.goal);
                                    let pin_goal = plan.goal.clone();
                                    let reward_iid = plan.reward_item_id;
                                    let card = div()
                                        .w_full()
                                        .p(px(18.))
                                        .rounded(px(16.))
                                        .bg(p.card)
                                        .border_1()
                                        .border_color(if plan.is_fully_done { p.success } else { p.border_strong })
                                        .shadow(p.card_shadows())
                                        .flex()
                                        .flex_col()
                                        .gap(px(14.))
                                        // 头部目标卡片
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(10.))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(12.))
                                                        .when_some(
                                                            plan.reward_item_id
                                                                .and_then(|iid| self.state.icon_path_for(iid).cloned())
                                                                .or_else(|| {
                                                                    plan.reward_trinket_id.and_then(|tid| {
                                                                        self.state.trinket_icon_path_for(tid).cloned()
                                                                    })
                                                                })
                                                                .or_else(|| {
                                                                    plan.character_id.and_then(|cid| {
                                                                        self.state.char_icon_path_for(cid).cloned()
                                                                    })
                                                                }),
                                                            |row, icon_path| {
                                                                row.child(
                                                                    div()
                                                                        .w(px(52.))
                                                                        .h(px(52.))
                                                                        .rounded(px(12.))
                                                                        .bg(p.card_alt)
                                                                        .border_1()
                                                                        .border_color(p.border)
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .child(
                                                                            img(icon_path)
                                                                                .w(px(42.))
                                                                                .h(px(42.))
                                                                                .object_fit(ObjectFit::Contain),
                                                                        ),
                                                                )
                                                            },
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(px(4.))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_row()
                                                                        .flex_wrap()
                                                                        .items_center()
                                                                        .gap(px(8.))
                                                                        .child(
                                                                            div()
                                                                                .text_lg()
                                                                                .font_weight(FontWeight::BOLD)
                                                                                .text_color(p.text)
                                                                                .child(plan.title_zh.clone()),
                                                                        )
                                                                        .child(motion::vektor_status_pill(
                                                                            plan.category_zh.clone(),
                                                                            p.info,
                                                                            p.info_soft,
                                                                            p.info,
                                                                        ))
                                                                        .child(if plan.is_fully_done {
                                                                            motion::vektor_status_pill(
                                                                                "已完成",
                                                                                p.success,
                                                                                p.success_soft,
                                                                                p.success,
                                                                            )
                                                                        } else {
                                                                            motion::vektor_status_pill(
                                                                                "待完成",
                                                                                p.warning,
                                                                                p.warning_soft,
                                                                                p.warning,
                                                                            )
                                                                        }),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(if plan.is_fully_done {
                                                                            p.success
                                                                        } else {
                                                                            p.warning
                                                                        })
                                                                        .font_weight(FontWeight::SEMIBOLD)
                                                                        .child(format!(
                                                                            "进度 {}/{} · {}",
                                                                            plan.completed_steps,
                                                                            plan.total_steps,
                                                                            plan.remaining_summary_zh
                                                                        )),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(8.))
                                                        .when_some(reward_iid, |el, iid| {
                                                            el.child(
                                                                div()
                                                                    .id("gw-open-item-modal")
                                                                    .cursor_pointer()
                                                                    .px(px(12.))
                                                                    .py(px(7.))
                                                                    .rounded(px(999.))
                                                                    .bg(p.card_alt)
                                                                    .border_1()
                                                                    .border_color(p.border)
                                                                    .text_xs()
                                                                    .text_color(p.text)
                                                                    .hover(|s| s.bg(p.card_hover))
                                                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                                                        this.state.selected_item_id = Some(iid);
                                                                        cx.notify();
                                                                    }))
                                                                    .child("查看道具详情"),
                                                            )
                                                        })
                                                        .child(
                                                            div()
                                                                .id("gw-toggle-pin")
                                                                .cursor_pointer()
                                                                .px(px(14.))
                                                                .py(px(7.))
                                                                .rounded(px(999.))
                                                                .bg(if is_pinned { p.warning_soft } else { p.accent })
                                                                .border_1()
                                                                .border_color(if is_pinned { p.warning } else { p.accent })
                                                                .text_xs()
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(if is_pinned { p.warning } else { p.on_accent })
                                                                .on_click(cx.listener(move |this, _, _w, cx| {
                                                                    this.state.toggle_pin_goal(pin_goal.clone());
                                                                    cx.notify();
                                                                }))
                                                                .child(if is_pinned {
                                                                    "已置顶（点击取消）"
                                                                } else {
                                                                    "加入置顶追踪"
                                                                }),
                                                        ),
                                                ),
                                        )
                                        // 下一步行动提示条
                                        .child(
                                            div()
                                                .p(px(12.))
                                                .rounded(px(12.))
                                                .bg(if plan.is_fully_done { p.success_soft } else { p.accent_soft })
                                                .border_1()
                                                .border_color(if plan.is_fully_done { p.success } else { p.accent })
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(if plan.is_fully_done { p.success } else { p.accent })
                                                .child(plan.next_action_zh.clone()),
                                        )
                                        // 缺失 Boss 标记图标条（如有）
                                        .when(!plan.missing_marks.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(6.))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(p.danger)
                                                            .child(format!("当前存档仍缺 {} 项通关标记：", plan.missing_marks.len())),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .flex_wrap()
                                                            .gap(px(6.))
                                                            .children(plan.missing_marks.iter().map(|&(cid, ref ch, mk)| {
                                                                let boss_img = self.state.boss_icon_path_for(mk).cloned();
                                                                div()
                                                                    .px(px(8.))
                                                                    .py(px(4.))
                                                                    .rounded(px(9.))
                                                                    .bg(p.danger_soft)
                                                                    .border_1()
                                                                    .border_color(p.danger)
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(5.))
                                                                    .when_some(boss_img, |r, bp| {
                                                                        r.child(
                                                                            img(bp)
                                                                                .w(px(18.))
                                                                                .h(px(18.))
                                                                                .object_fit(ObjectFit::Contain),
                                                                        )
                                                                    })
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .font_weight(FontWeight::MEDIUM)
                                                                            .text_color(p.danger)
                                                                            .child(format!(
                                                                                "{ch} · {}",
                                                                                mark_short_zh(mk)
                                                                            )),
                                                                    )
                                                                    .when(cid > 9999, |d| d)
                                                            })),
                                                    ),
                                            )
                                        })
                                        // 前置依赖步骤清单
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(p.text_muted)
                                                        .child("完整前置依赖链（由先到后）"),
                                                )
                                                .children(plan.steps.into_iter().enumerate().map(|(sidx, step)| {
                                                    let (badge_fg, badge_bg) = match step.step_kind {
                                                        DependencyStepKind::CharacterUnlock => (p.info, p.info_soft),
                                                        DependencyStepKind::CompletionMark => (p.danger, p.danger_soft),
                                                        DependencyStepKind::Challenge => (p.warning, p.warning_soft),
                                                        DependencyStepKind::Achievement => (p.accent, p.accent_soft),
                                                        DependencyStepKind::Collection => (p.success, p.success_soft),
                                                        DependencyStepKind::SpecialCondition => (p.warning, p.warning_soft),
                                                    };
                                                    div()
                                                        .p(px(12.))
                                                        .rounded(px(12.))
                                                        .bg(if step.completed { p.card_alt } else { p.card })
                                                        .border_1()
                                                        .border_color(if step.completed { p.success } else { p.border_strong })
                                                        .flex()
                                                        .flex_row()
                                                        .items_start()
                                                        .gap(px(10.))
                                                        .child(
                                                            div()
                                                                .w(px(24.))
                                                                .h(px(24.))
                                                                .flex_shrink_0()
                                                                .rounded(px(999.))
                                                                .bg(if step.completed { p.success } else { p.danger_soft })
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .text_xs()
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(if step.completed { p.on_accent } else { p.danger })
                                                                .child(if step.completed {
                                                                    "✓".to_string()
                                                                } else {
                                                                    format!("{}", sidx + 1)
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .flex()
                                                                .flex_col()
                                                                .gap(px(4.))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_row()
                                                                        .flex_wrap()
                                                                        .items_center()
                                                                        .justify_between()
                                                                        .gap(px(6.))
                                                                        .child(
                                                                            div()
                                                                                .flex_1()
                                                                                .min_w_0()
                                                                                .flex()
                                                                                .flex_row()
                                                                                .flex_wrap()
                                                                                .items_center()
                                                                                .gap(px(6.))
                                                                                .child(motion::vektor_status_pill(
                                                                                    step.step_kind.label_zh(),
                                                                                    badge_fg,
                                                                                    badge_bg,
                                                                                    badge_fg,
                                                                                ))
                                                                                .child(
                                                                                    div()
                                                                                        .text_sm()
                                                                                        .font_weight(FontWeight::BOLD)
                                                                                        .text_color(if step.completed {
                                                                                            p.text_secondary
                                                                                        } else {
                                                                                            p.text
                                                                                        })
                                                                                        .child(step.title_zh),
                                                                                ),
                                                                        )
                                                                        .child(if step.completed {
                                                                            motion::vektor_status_pill(
                                                                                "已完成",
                                                                                p.success,
                                                                                p.success_soft,
                                                                                p.success,
                                                                            )
                                                                        } else {
                                                                            motion::vektor_status_pill(
                                                                                "缺口",
                                                                                p.danger,
                                                                                p.danger_soft,
                                                                                p.danger,
                                                                            )
                                                                        }),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(p.text_muted)
                                                                        .child(step.detail_zh),
                                                                ),
                                                        )
                                                })),
                                        );

                                    motion::with_bento_entrance(
                                        "gw-plan-card",
                                        epoch,
                                        0,
                                        p.comet_accent,
                                        16.0,
                                        true,
                                        card,
                                    )
                                    .into_any_element()
                                }
                                None => div()
                                    .relative()
                                    .p(px(28.))
                                    .rounded(px(16.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(p.border)
                                    .shadow(p.card_shadows())
                                    .text_sm()
                                    .text_color(p.text_muted)
                                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                                    .child("在左侧输入任意道具、掉落物、角色、挑战或成就即可查看完整前置链。")
                                    .into_any_element(),
                            }),
                    ),
            )
            .into_any_element()
    }
}
