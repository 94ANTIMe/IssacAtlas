//! 目标反查与解锁依赖向导视图（支持多目标持久化置顶并同步至游戏内 Mod）。

use std::sync::Arc;

use gpui_kit::component::input::Input;
use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{
    resolve_goal_chain, search_goals, DependencyStep, DependencyStepKind, GoalDependencyPlan,
    GoalRef, UnlockableCategory, CHALLENGES,
};

use crate::motion;
use crate::style::Palette;
use crate::ui::{mark_short_zh, AtlasApp};

fn resolve_goal_image(app: &AtlasApp, goal: &GoalRef) -> Option<Arc<Image>> {
    let catalog = &app.state.catalog;
    match goal {
        GoalRef::Item(id) => app.state.item_image(*id),
        GoalRef::Character(cid) => app.state.char_image(*cid),
        GoalRef::Unlockable(uid) => catalog
            .unlockables
            .iter()
            .find(|u| u.id == *uid)
            .and_then(|u| app.state.unlockable_image(&u.id, u.category, u.numeric_id)),
        GoalRef::Achievement(aid) => {
            if let Some(ach) = catalog.achievements.iter().find(|a| a.id == *aid) {
                if ach.reward_kind == "item" {
                    if let Some(im) = ach.reward_ref_id.and_then(|id| app.state.item_image(id)) {
                        return Some(im);
                    }
                } else if ach.reward_kind == "trinket" {
                    if let Some(im) = ach.reward_ref_id.and_then(|id| app.state.trinket_image(id))
                    {
                        return Some(im);
                    }
                }
            }
            if let Some(it) = catalog.items.iter().find(|i| i.achievement_id == Some(*aid)) {
                if let Some(im) = app.state.item_image(it.id) {
                    return Some(im);
                }
            }
            if let Some(u) = catalog
                .unlockables
                .iter()
                .find(|u| u.achievement_id == Some(*aid))
            {
                if let Some(im) = app.state.unlockable_image(&u.id, u.category, u.numeric_id) {
                    return Some(im);
                }
            }
            if let Some(c) = catalog
                .characters
                .iter()
                .find(|c| c.unlock_achievement_id == Some(*aid))
            {
                if let Some(im) = app.state.char_image(c.id) {
                    return Some(im);
                }
            }
            if let Some(ach) = catalog.achievements.iter().find(|a| a.id == *aid) {
                if let Some(im) = ach.mark_kind.and_then(|mk| app.state.boss_image(mk)) {
                    return Some(im);
                }
                if let Some(im) = ach.character_id.and_then(|cid| app.state.char_image(cid)) {
                    return Some(im);
                }
            }
            None
        }
        GoalRef::Challenge(cid) => {
            if let Some(ch) = CHALLENGES.iter().find(|c| c.id == *cid) {
                if let Some(aid) = ch.achievement_id {
                    if let Some(im) = resolve_goal_image(app, &GoalRef::Achievement(aid)) {
                        return Some(im);
                    }
                }
                match *cid {
                    7 => return app.state.unlockable_image("", UnlockableCategory::CardTarot, 0),
                    31 => return app.state.item_image(214).or_else(|| app.state.char_image(8)),
                    32 => {
                        return app
                            .state
                            .char_image(1)
                            .or_else(|| app.state.unlockable_image("", UnlockableCategory::Pill, 0))
                    }
                    34 => return app.state.char_image(6).or_else(|| app.state.trinket_image(34)),
                    43 => {
                        return app
                            .state
                            .unlockable_image("", UnlockableCategory::CardTarot, 0)
                            .or_else(|| app.state.char_image(19))
                    }
                    44 => return app.state.item_image(580).or_else(|| app.state.char_image(16)),
                    45 => return app.state.item_image(721),
                    _ => {}
                }
                let cat = if ch.reward_zh.contains("胶囊") || ch.reward_zh.contains("药丸") {
                    UnlockableCategory::Pill
                } else if ch.reward_zh.contains("符文") || ch.reward_zh.contains("魂石") {
                    UnlockableCategory::RuneSoul
                } else if ch.reward_zh.contains("卡") || ch.reward_zh.contains("牌") {
                    UnlockableCategory::CardTarot
                } else {
                    UnlockableCategory::PickupOther
                };
                return app.state.unlockable_image("", cat, 0);
            }
            None
        }
    }
}

fn render_goal_icon(app: &AtlasApp, goal: &GoalRef, size: f32, p: Palette) -> AnyElement {
    if let Some(icon) = resolve_goal_image(app, goal) {
        return img(icon)
            .w(px(size))
            .h(px(size))
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
            .into_any_element();
    }
    let badge = match goal {
        GoalRef::Item(id) => format!("C{id}"),
        GoalRef::Character(cid) => format!("R{cid}"),
        GoalRef::Unlockable(uid) => uid.clone(),
        GoalRef::Achievement(aid) => format!("#{aid}"),
        GoalRef::Challenge(cid) => format!("T{cid}"),
    };
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .rounded(px((size * 0.22).max(4.0)))
        .bg(p.accent_soft)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px((size * 0.34).clamp(8.0, 12.0)))
        .font_weight(FontWeight::BOLD)
        .text_color(p.accent)
        .child(badge)
        .into_any_element()
}

fn render_step_icon(
    app: &AtlasApp,
    step: &DependencyStep,
    plan: &GoalDependencyPlan,
    size: f32,
    p: Palette,
) -> AnyElement {
    let icon = match step.step_kind {
        DependencyStepKind::CharacterUnlock => {
            step.character_id.and_then(|cid| app.state.char_image(cid))
        }
        DependencyStepKind::CompletionMark | DependencyStepKind::SpecialCondition => step
            .mark_kind
            .and_then(|mk| app.state.boss_image(mk))
            .or_else(|| step.character_id.and_then(|cid| app.state.char_image(cid))),
        DependencyStepKind::Challenge => step
            .challenge_id
            .and_then(|cid| resolve_goal_image(app, &GoalRef::Challenge(cid))),
        DependencyStepKind::Achievement => step
            .achievement_id
            .and_then(|aid| resolve_goal_image(app, &GoalRef::Achievement(aid)))
            .or_else(|| resolve_goal_image(app, &plan.goal)),
        DependencyStepKind::Collection => resolve_goal_image(app, &plan.goal),
    };

    if let Some(im) = icon {
        img(im)
            .w(px(size))
            .h(px(size))
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
            .into_any_element()
    } else {
        render_goal_icon(app, &plan.goal, size, p)
    }
}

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

        // 常用高价值反查快捷入口（已加载存档时自动过滤已解锁/已拥有项）
        let quick_presets: Vec<(&str, GoalRef)> = [
            ("神性 (C331)", GoalRef::Item(331)),
            ("错误王冠 (C689)", GoalRef::Item(689)),
            ("死亡证明 (C628)", GoalRef::Item(628)),
            ("堕化以撒", GoalRef::Character(17)),
            ("堕化游魂", GoalRef::Character(27)),
            ("金胶囊", GoalRef::Unlockable("U603".into())),
        ]
        .into_iter()
        .filter(|(_, gref)| {
            let Some(rep) = report else { return true };
            match gref {
                GoalRef::Item(iid) => rep
                    .items
                    .iter()
                    .find(|i| i.id == *iid)
                    .map(|i| i.state == isaac_atlas_core::ItemState::Locked && !i.collected)
                    .unwrap_or(true),
                _ => resolve_goal_chain(gref, Some(rep), catalog)
                    .map(|pl| !pl.is_fully_done)
                    .unwrap_or(true),
            }
        })
        .collect();

        let mod_installed = self.state.mod_env.mod_installed;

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
                                            .child("输入想拿的道具、掉落物、角色、挑战或成就（支持「里游魂 / 药丸 / 撒旦」别名），一键倒推前置链并置顶追踪。"),
                                    ),
                            )
                            .child(motion::vektor_status_pill(
                                format!(
                                    "置顶追踪 {} 项 · {}",
                                    pinned_plans.len(),
                                    if mod_installed {
                                        "Mod 已同步"
                                    } else {
                                        "Mod 未安装"
                                    }
                                ),
                                if mod_installed && !pinned_plans.is_empty() {
                                    p.accent
                                } else if !mod_installed {
                                    p.warning
                                } else {
                                    p.text_muted
                                },
                                if mod_installed && !pinned_plans.is_empty() {
                                    p.accent_soft
                                } else if !mod_installed {
                                    p.warning_soft
                                } else {
                                    p.neutral_soft
                                },
                                if mod_installed && !pinned_plans.is_empty() {
                                    p.accent
                                } else if !mod_installed {
                                    p.warning
                                } else {
                                    p.border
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
                            .p(px(10.))
                            .rounded(px(12.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(motion::vektor_status_pill(
                                "HOT PRESETS",
                                p.text_secondary,
                                p.card,
                                p.border,
                            ))
                            .children(quick_presets.into_iter().map(|(label, gref)| {
                                let is_sel = selected_goal.as_ref() == Some(&gref);
                                let preset_icon = render_goal_icon(self, &gref, 18.0, p);
                                div()
                                    .id(SharedString::from(format!("gw-pre-{}", gref.stable_key())))
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(999.))
                                    .bg(if is_sel { p.card_selected } else { p.card })
                                    .border_1()
                                    .border_color(if is_sel { p.accent } else { p.border })
                                    .hover(|s| s.bg(p.card_hover))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.selected_goal = Some(gref.clone());
                                        this.state.bump_motion();
                                        cx.notify();
                                    }))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(preset_icon)
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if is_sel {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if is_sel {
                                                p.accent
                                            } else {
                                                p.text_secondary
                                            })
                                            .child(label),
                                    )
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
                                                .child(if mod_installed {
                                                    "以下置顶目标已自动同步至游戏内原生 HUD Mod，优先提示剩余缺口"
                                                } else {
                                                    "在「数据与设置」安装原生 HUD Mod 后，以下置顶目标将自动同步至游戏内提示"
                                                }),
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
                                    let pin_icon = render_goal_icon(self, &pl.goal, 18.0, p);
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
                                        .child(pin_icon)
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
                            .w(px(if self.pages.narrow { 222. } else { 330. }))
                            .min_w(px(200.))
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
                                        let hit_icon = render_goal_icon(self, &hit.goal, 28.0, p);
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
                                            .flex_row()
                                            .items_center()
                                            .gap(px(9.))
                                            .child(
                                                div()
                                                    .w(px(34.))
                                                    .h(px(34.))
                                                    .flex_shrink_0()
                                                    .rounded(px(8.))
                                                    .bg(p.card)
                                                    .border_1()
                                                    .border_color(if is_sel { p.accent } else { p.border })
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(hit_icon),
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
                                                    ),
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
                                    let header_icon = render_goal_icon(self, &plan.goal, 44.0, p);
                                    let step_rows: Vec<AnyElement> = plan
                                        .steps
                                        .iter()
                                        .enumerate()
                                        .map(|(sidx, step)| {
                                            let (badge_fg, badge_bg) = match step.step_kind {
                                                DependencyStepKind::CharacterUnlock => {
                                                    (p.info, p.info_soft)
                                                }
                                                DependencyStepKind::CompletionMark => {
                                                    (p.danger, p.danger_soft)
                                                }
                                                DependencyStepKind::Challenge => {
                                                    (p.warning, p.warning_soft)
                                                }
                                                DependencyStepKind::Achievement => {
                                                    (p.accent, p.accent_soft)
                                                }
                                                DependencyStepKind::Collection => {
                                                    (p.success, p.success_soft)
                                                }
                                                DependencyStepKind::SpecialCondition => {
                                                    (p.warning, p.warning_soft)
                                                }
                                            };
                                            let step_icon =
                                                render_step_icon(self, step, &plan, 24.0, p);
                                            div()
                                                .p(px(12.))
                                                .rounded(px(12.))
                                                .bg(if step.completed { p.card_alt } else { p.card })
                                                .border_1()
                                                .border_color(if step.completed {
                                                    p.success
                                                } else {
                                                    p.border_strong
                                                })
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
                                                        .bg(if step.completed {
                                                            p.success
                                                        } else {
                                                            p.danger_soft
                                                        })
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(if step.completed {
                                                            p.on_accent
                                                        } else {
                                                            p.danger
                                                        })
                                                        .child(if step.completed {
                                                            "✓".to_string()
                                                        } else {
                                                            format!("{}", sidx + 1)
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .w(px(30.))
                                                        .h(px(30.))
                                                        .flex_shrink_0()
                                                        .rounded(px(8.))
                                                        .bg(p.card_alt)
                                                        .border_1()
                                                        .border_color(p.border)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(step_icon),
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
                                                                        .child(
                                                                            motion::vektor_status_pill(
                                                                                step.step_kind
                                                                                    .label_zh(),
                                                                                badge_fg,
                                                                                badge_bg,
                                                                                badge_fg,
                                                                            ),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .text_sm()
                                                                                .font_weight(
                                                                                    FontWeight::BOLD,
                                                                                )
                                                                                .text_color(
                                                                                    if step.completed {
                                                                                        p.text_secondary
                                                                                    } else {
                                                                                        p.text
                                                                                    },
                                                                                )
                                                                                .child(
                                                                                    step.title_zh
                                                                                        .clone(),
                                                                                ),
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
                                                                .child(step.detail_zh.clone()),
                                                        ),
                                                )
                                                .into_any_element()
                                        })
                                        .collect();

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
                                        // 头部目标卡片（所有目标类型均渲染 44×44 真实图标）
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
                                                        .child(
                                                            div()
                                                                .w(px(54.))
                                                                .h(px(54.))
                                                                .flex_shrink_0()
                                                                .rounded(px(12.))
                                                                .bg(p.card_alt)
                                                                .border_1()
                                                                .border_color(p.border)
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .child(header_icon),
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
                                                                )
                                                                .child({
                                                                    let ratio = if plan.total_steps == 0 {
                                                                        0.0
                                                                    } else {
                                                                        (plan.completed_steps as f32
                                                                            / plan.total_steps as f32)
                                                                            .clamp(0.0, 1.0)
                                                                    };
                                                                    div()
                                                                        .w(px(220.))
                                                                        .max_w_full()
                                                                        .h(px(4.))
                                                                        .rounded(px(999.))
                                                                        .bg(p.card_alt)
                                                                        .overflow_hidden()
                                                                        .child(
                                                                            div()
                                                                                .h_full()
                                                                                .w(relative(ratio))
                                                                                .rounded(px(999.))
                                                                                .bg(if plan.is_fully_done {
                                                                                    p.success
                                                                                } else {
                                                                                    p.accent
                                                                                }),
                                                                        )
                                                                }),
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
                                        // 缺失 Boss 标记图标条（磨砂凹槽 + 同时挂载角色头像 + 首领图标）
                                        .when(!plan.missing_marks.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .p(px(11.))
                                                    .rounded(px(12.))
                                                    .bg(p.card_alt)
                                                    .border_1()
                                                    .border_color(p.border)
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(7.))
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
                                                                let char_img = self.state.char_image(cid);
                                                                let boss_img = self.state.boss_image(mk);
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
                                                                    .when_some(char_img, |r, ci| {
                                                                        r.child(
                                                                            img(ci)
                                                                                .w(px(18.))
                                                                                .h(px(18.))
                                                                                .flex_shrink_0()
                                                                                .object_fit(ObjectFit::Contain),
                                                                        )
                                                                    })
                                                                    .when_some(boss_img, |r, bi| {
                                                                        r.child(
                                                                            img(bi)
                                                                                .w(px(18.))
                                                                                .h(px(18.))
                                                                                .flex_shrink_0()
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
                                                .children(step_rows),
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
