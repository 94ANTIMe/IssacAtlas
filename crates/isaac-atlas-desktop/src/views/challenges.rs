//! 45 项《以撒的结合：忏悔+》挑战进度视图（嵌入“成就与挑战”页签）。

use std::sync::Arc;

use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{analyze_challenges, UnlockableCategory, TOTAL_CHALLENGES};

use crate::app_state::{AtlasDesktopState, ChallengeFilter};
use crate::motion;
use crate::style::Palette;
use crate::ui::AtlasApp;

fn resolve_challenge_reward_image(
    state: &AtlasDesktopState,
    challenge_id: u32,
    achievement_id: Option<u32>,
    reward_zh: &str,
) -> Option<Arc<Image>> {
    if let Some(aid) = achievement_id {
        if let Some(item) = state.catalog.items.iter().find(|i| i.achievement_id == Some(aid)) {
            if let Some(im) = state.item_image(item.id) {
                return Some(im);
            }
        }
        if let Some(u) = state
            .catalog
            .unlockables
            .iter()
            .find(|u| u.achievement_id == Some(aid))
        {
            if let Some(im) = state.unlockable_image(&u.id, u.category, u.numeric_id) {
                return Some(im);
            }
        }
        if let Some(c) = state
            .catalog
            .characters
            .iter()
            .find(|c| c.unlock_achievement_id == Some(aid))
        {
            if let Some(im) = state.char_image(c.id) {
                return Some(im);
            }
        }
        if let Some(ach) = state.catalog.achievements.iter().find(|a| a.id == aid) {
            if ach.reward_kind == "item" {
                if let Some(im) = ach.reward_ref_id.and_then(|id| state.item_image(id)) {
                    return Some(im);
                }
            } else if ach.reward_kind == "trinket" {
                if let Some(im) = ach.reward_ref_id.and_then(|id| state.trinket_image(id)) {
                    return Some(im);
                }
            }
            if let Some(im) = ach.character_id.and_then(|cid| state.char_image(cid)) {
                return Some(im);
            }
            if let Some(im) = ach.mark_kind.and_then(|mk| state.boss_image(mk)) {
                return Some(im);
            }
        }
    }

    // 针对开局强化或彩蛋类挑战精准匹配原生像素图标
    match challenge_id {
        7 => {
            if let Some(u) = state
                .catalog
                .unlockables
                .iter()
                .find(|u| u.name_en.eq_ignore_ascii_case("Suicide King"))
            {
                if let Some(im) = state.unlockable_image(&u.id, u.category, u.numeric_id) {
                    return Some(im);
                }
            }
            return state.unlockable_image("", UnlockableCategory::CardTarot, 0);
        }
        31 => return state.item_image(214).or_else(|| state.char_image(8)),
        32 => {
            return state
                .char_image(1)
                .or_else(|| state.unlockable_image("", UnlockableCategory::Pill, 0))
        }
        34 => return state.char_image(6).or_else(|| state.trinket_image(34)),
        43 => {
            return state
                .unlockable_image("", UnlockableCategory::CardTarot, 0)
                .or_else(|| state.char_image(19))
        }
        44 => return state.item_image(580).or_else(|| state.char_image(16)),
        45 => return state.item_image(721),
        _ => {}
    }

    let fallback_cat = if reward_zh.contains("胶囊") || reward_zh.contains("药丸") {
        UnlockableCategory::Pill
    } else if reward_zh.contains("符文") || reward_zh.contains("魂石") {
        UnlockableCategory::RuneSoul
    } else if reward_zh.contains("卡") || reward_zh.contains("牌") {
        UnlockableCategory::CardTarot
    } else {
        UnlockableCategory::PickupOther
    };
    state.unlockable_image("", fallback_cat, 0)
}

impl AtlasApp {
    pub(crate) fn render_challenges_view(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let all = analyze_challenges(self.state.active_snapshot.as_ref());
        let has_save = self.state.active_snapshot.is_some();
        let completed_total = all.iter().filter(|c| c.completed).count();
        let high_total = all.iter().filter(|c| c.priority == 3).count();
        let high_done = all.iter().filter(|c| c.priority == 3 && c.completed).count();
        let filter = self.state.challenge_filter;
        let epoch = self.state.motion_epoch;

        let filtered: Vec<_> = all
            .into_iter()
            .filter(|c| match filter {
                ChallengeFilter::All => true,
                ChallengeFilter::Incomplete => !c.completed,
                ChallengeFilter::Completed => c.completed,
                ChallengeFilter::HighPriority => c.priority == 3,
            })
            .collect();

        let rows: Vec<Vec<_>> = filtered.chunks(2).map(|c| c.to_vec()).collect();
        let completion_ratio = (completed_total as f32 / TOTAL_CHALLENGES as f32).clamp(0.0, 1.0);

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 顶部汇总 + 磨砂分段筛选栏 + 进度条
            .child(
                div()
                    .relative()
                    .p(px(16.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(motion::vektor_status_pill(
                                        "CHALLENGES",
                                        p.accent,
                                        p.accent_soft,
                                        p.accent,
                                    ))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(format!(
                                                "45 项挑战进度：{completed_total} / {TOTAL_CHALLENGES}"
                                            )),
                                    )
                                    .child(motion::vektor_status_pill(
                                        format!("必做强力奖励 {high_done}/{high_total}"),
                                        p.warning,
                                        p.warning_soft,
                                        p.warning,
                                    ))
                                    .when(!has_save, |el| {
                                        el.child(motion::vektor_status_pill(
                                            "未加载存档 · 预览模式",
                                            p.text_muted,
                                            p.neutral_soft,
                                            p.border,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .p(px(3.))
                                    .rounded(px(999.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(4.))
                                    .children([
                                        (ChallengeFilter::All, "全部 (45)"),
                                        (ChallengeFilter::Incomplete, "未完成"),
                                        (ChallengeFilter::Completed, "已完成"),
                                        (ChallengeFilter::HighPriority, "高优先必做"),
                                    ].into_iter().map(|(cf, label)| {
                                        let active = filter == cf;
                                        div()
                                            .id(SharedString::from(format!("chf-{cf:?}")))
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded(px(999.))
                                            .bg(if active { p.accent } else { rgba(0x00000000) })
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if active {
                                                p.on_accent
                                            } else {
                                                p.text_secondary
                                            })
                                            .hover(|s| if active { s } else { s.bg(p.card_hover) })
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.challenge_filter = cf;
                                                cx.notify();
                                            }))
                                            .child(label)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(4.))
                            .rounded(px(999.))
                            .bg(p.card_alt)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(completion_ratio))
                                    .rounded(px(999.))
                                    .bg(p.success),
                            ),
                    ),
            )
            // 挑战双列 Bento 网格
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(rows.into_iter().enumerate().map(|(ridx, pair)| {
                        let single = pair.len() == 1;
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(px(10.))
                            .children(pair.into_iter().enumerate().map(|(cidx, ch)| {
                                let (prio_label, prio_fg, prio_bg) = match ch.priority {
                                    3 => ("高优先必做", p.warning, p.warning_soft),
                                    2 => ("推荐解锁", p.info, p.info_soft),
                                    _ => ("冲死神补完", p.text_muted, p.neutral_soft),
                                };
                                let prio_border = if ch.priority >= 2 { prio_fg } else { p.border };
                                let rim_accent = if ch.completed {
                                    p.success
                                } else {
                                    p.comet_accent
                                };
                                let reward_icon = resolve_challenge_reward_image(
                                    &self.state,
                                    ch.id,
                                    ch.achievement_id,
                                    &ch.reward_zh,
                                );
                                let reward_tile = div()
                                    .w(px(40.))
                                    .h(px(40.))
                                    .flex_shrink_0()
                                    .rounded(px(10.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(if ch.completed { p.success } else { p.border })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(match reward_icon {
                                        Some(icon) => img(icon)
                                            .w(px(32.))
                                            .h(px(32.))
                                            .object_fit(ObjectFit::Contain)
                                            .into_any_element(),
                                        None => div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.accent)
                                            .child(format!("#{:02}", ch.id))
                                            .into_any_element(),
                                    });
                                let card = div()
                                    .w_full()
                                    .h_full()
                                    .p(px(14.))
                                    .rounded(px(14.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(if ch.completed {
                                        p.success
                                    } else {
                                        p.border
                                    })
                                    .shadow(p.card_shadows())
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .gap(px(12.))
                                    .child(reward_tile)
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .h_full()
                                            .flex()
                                            .flex_col()
                                            .gap(px(8.))
                                            // 顶行：编号 + 名称 + 状态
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
                                                            .flex_row()
                                                            .flex_wrap()
                                                            .items_center()
                                                            .gap(px(6.))
                                                            .child(motion::vektor_status_pill(
                                                                format!("#{:02}", ch.id),
                                                                p.accent,
                                                                p.accent_soft,
                                                                p.accent,
                                                            ))
                                                            .child(
                                                                div()
                                                                    .text_sm()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(p.text)
                                                                    .child(ch.name_zh),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(p.text_muted)
                                                                    .child(ch.name_en),
                                                            ),
                                                    )
                                                    .child(if !has_save {
                                                        motion::vektor_status_pill(
                                                            "未加载",
                                                            p.text_muted,
                                                            p.neutral_soft,
                                                            p.border,
                                                        )
                                                    } else if ch.completed {
                                                        motion::vektor_status_pill(
                                                            "已完成",
                                                            p.success,
                                                            p.success_soft,
                                                            p.success,
                                                        )
                                                    } else {
                                                        motion::vektor_status_pill(
                                                            "未完成",
                                                            p.danger,
                                                            p.danger_soft,
                                                            p.danger,
                                                        )
                                                    }),
                                            )
                                            // 规则简介
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_secondary)
                                                    .line_height(relative(1.45))
                                                    .child(ch.rule_summary_zh),
                                            )
                                            // 底部：终点 + 优先度 + 奖励（mt_auto 顶部细线分隔保持双列底边对齐）
                                            .child(
                                                div()
                                                    .mt_auto()
                                                    .pt(px(7.))
                                                    .border_t_1()
                                                    .border_color(p.border)
                                                    .flex()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap(px(6.))
                                                    .child(motion::vektor_status_pill(
                                                        prio_label,
                                                        prio_fg,
                                                        prio_bg,
                                                        prio_border,
                                                    ))
                                                    .child(motion::vektor_status_pill(
                                                        format!("终点：{}", ch.goal_boss_zh),
                                                        p.text_secondary,
                                                        p.card_alt,
                                                        p.border,
                                                    ))
                                                    .child(
                                                        div()
                                                            .px(px(8.))
                                                            .py(px(3.))
                                                            .rounded(px(8.))
                                                            .bg(p.card_alt)
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(format!("奖励：{}", ch.reward_zh)),
                                                    ),
                                            ),
                                    );

                                let idx = ridx * 2 + cidx;
                                div().flex_1().min_w_0().flex().flex_col().child(
                                    motion::with_bento_entrance(
                                        SharedString::from(format!("ch-card-{}", ch.id)),
                                        epoch,
                                        (idx as u64).min(12) * 20,
                                        rim_accent,
                                        14.0,
                                        true,
                                        card,
                                    ),
                                )
                            }))
                            .when(single, |row| row.child(div().flex_1().min_w_0()))
                    })),
            )
    }
}
