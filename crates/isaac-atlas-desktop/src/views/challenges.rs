//! 45 项《以撒的结合：忏悔+》挑战进度视图（嵌入“成就与挑战”页签）。

use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{analyze_challenges, TOTAL_CHALLENGES};

use crate::app_state::ChallengeFilter;
use crate::motion;
use crate::style::Palette;
use crate::ui::AtlasApp;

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

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 顶部汇总 + 筛选栏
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
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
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
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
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
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(if active { p.accent } else { p.card_alt })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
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
                                    // 底部：终点 + 优先度 + 奖励（mt_auto 保持双列底边对齐）
                                    .child(
                                        div()
                                            .mt_auto()
                                            .pt(px(2.))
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
