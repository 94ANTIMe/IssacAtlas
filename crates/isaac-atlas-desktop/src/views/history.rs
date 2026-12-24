//! 总览页 Dead God 四维进度、Chunk 2 关键计数器 Bento、本局战报提示条与进度时间线弹窗。

use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{MarkCompletion, RunRecapDiff};

use crate::motion;
use crate::style::Palette;
use crate::ui::{mark_short_zh, pill, AtlasApp};

impl AtlasApp {
    /// 总览页顶部：若后台监听到存档刚变化，展示「本局刚收获战报」Bento 横幅。
    pub(crate) fn render_run_recap_banner(
        &self,
        recap: &RunRecapDiff,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut badge_items: Vec<(String, Rgba, Rgba)> = Vec::new();
        for (_, name) in recap.new_challenges.iter().take(4) {
            badge_items.push((format!("挑战 {name}"), p.warning, p.warning_soft));
        }
        for (_, name) in recap.new_achievements.iter().take(5) {
            badge_items.push((format!("成就：{name}"), p.info, p.info_soft));
        }

        div()
            .relative()
            .w_full()
            .p(px(16.))
            .rounded(px(16.))
            .bg(p.card)
            .border_1()
            .border_color(p.success)
            .shadow(p.card_shadows())
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(motion::vektor_top_rim(0.0, p.success, 16.0))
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
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(motion::vektor_status_pill(
                                "本局刚收获战报",
                                p.success,
                                p.success_soft,
                                p.success,
                            ))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child(recap.headline_zh()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(recap.captured_label.clone()),
                            ),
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
                                    .id("recap-export-png")
                                    .cursor_pointer()
                                    .px(px(11.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(p.accent)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_accent)
                                    .hover(|s| s.bg(p.accent_hover))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.trigger_export_recap_png(true, cx);
                                    }))
                                    .child("导出战绩卡 PNG"),
                            )
                            .child({
                                let mask = self.state.prefs.recap_export_privacy_mask;
                                div()
                                    .id("recap-privacy-toggle")
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(if mask { p.success_soft } else { p.card_alt })
                                    .border_1()
                                    .border_color(if mask { p.success } else { p.border })
                                    .text_xs()
                                    .text_color(if mask { p.success } else { p.text_muted })
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.toggle_recap_privacy_mask();
                                        cx.notify();
                                    }))
                                    .child(if mask { "脱敏：已藏账号/路径" } else { "脱敏：未开启" })
                            })
                            .child(
                                div()
                                    .id("recap-open-timeline")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.card_hover))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.show_timeline_modal = true;
                                        cx.notify();
                                    }))
                                    .child("进度时间线"),
                            )
                            .child(
                                div()
                                    .id("recap-dismiss")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(p.card_alt)
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.card_hover))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.latest_run_recap = None;
                                        cx.notify();
                                    }))
                                    .child("收起"),
                            ),
                    ),
            )
            .when(
                !recap.new_marks.is_empty()
                    || !badge_items.is_empty()
                    || !recap.new_collected_items.is_empty(),
                |el| {
                    el.child(
                        div()
                            .p(px(10.))
                            .rounded(px(12.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(6.))
                            .children(recap.new_marks.iter().take(6).map(
                                |&(_, ref ch_name, mark, status)| {
                                    let tag = match status {
                                        MarkCompletion::Hard => {
                                            format!("{ch_name} · {} (红标)", mark_short_zh(mark))
                                        }
                                        _ => format!("{ch_name} · {}", mark_short_zh(mark)),
                                    };
                                    let boss_icon = self.state.boss_image(mark);
                                    div()
                                        .px(px(8.))
                                        .py(px(3.))
                                        .rounded(px(999.))
                                        .bg(p.danger_soft)
                                        .border_1()
                                        .border_color(p.danger)
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(5.))
                                        .when_some(boss_icon, |r, icon| {
                                            r.child(
                                                img(icon)
                                                    .w(px(18.))
                                                    .h(px(18.))
                                                    .flex_shrink_0()
                                                    .object_fit(ObjectFit::Contain),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.danger)
                                                .child(tag),
                                        )
                                },
                            ))
                            .children(
                                badge_items
                                    .into_iter()
                                    .map(|(txt, fg, bg)| pill(&txt, fg, bg)),
                            )
                            .children(recap.new_collected_items.iter().take(6).map(
                                |&(iid, ref name, q)| {
                                    let (qfg, qbg) = p.quality_colors(q);
                                    let item_icon = self.state.item_image(iid);
                                    div()
                                        .id(SharedString::from(format!("recap-item-{iid}")))
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(3.))
                                        .rounded(px(999.))
                                        .bg(qbg)
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(5.))
                                        .on_click(cx.listener(move |this, _, _w, cx| {
                                            this.state.selected_item_id = Some(iid);
                                            cx.notify();
                                        }))
                                        .when_some(item_icon, |r, icon| {
                                            r.child(
                                                img(icon)
                                                    .w(px(20.))
                                                    .h(px(20.))
                                                    .flex_shrink_0()
                                                    .object_fit(ObjectFit::Contain),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(qfg)
                                                .child(format!("+ 图鉴：{name}")),
                                        )
                                },
                            )),
                    )
                },
            )
    }

    /// 总览页新增 Bento：左侧 Dead God（死神）四维总进度 + 右侧 Chunk 2 关键存档计数器。
    pub(crate) fn render_dead_god_and_counters_bento(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let report = self.state.report.as_ref()?;
        let dg = &report.dead_god;
        let st = &report.stats;
        let epoch = self.state.motion_epoch;

        let dim_row = |label: &'static str, cur: usize, tot: usize, col: Rgba| {
            let pct = if tot == 0 {
                0.0
            } else {
                (cur as f32 / tot as f32).clamp(0.0, 1.0)
            };
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_secondary)
                                .child(label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child(format!("{cur} / {tot}")),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(6.))
                        .rounded(px(999.))
                        .bg(p.card_alt)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(pct))
                                .rounded(px(999.))
                                .bg(col),
                        ),
                )
        };

        let left_card = div()
            .w_full()
            .h_full()
            .p(px(18.))
            .rounded(px(16.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadows())
            .flex()
            .flex_col()
            .gap(px(12.))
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
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("死神（Dead God）综合进度"),
                            )
                            .child(motion::vektor_status_pill(
                                format!("{:.1}%", dg.overall_percent),
                                p.accent,
                                p.accent_soft,
                                p.accent,
                            )),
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
                                    .id("ov-export-card-png")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(p.accent)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_accent)
                                    .hover(|s| s.bg(p.accent_hover))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.trigger_export_recap_png(false, cx);
                                    }))
                                    .child("导出进度战绩卡 PNG"),
                            )
                            .child({
                                let mask = self.state.prefs.recap_export_privacy_mask;
                                div()
                                    .id("ov-export-privacy")
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(if mask { p.success_soft } else { p.card_alt })
                                    .border_1()
                                    .border_color(if mask { p.success } else { p.border })
                                    .text_xs()
                                    .text_color(if mask { p.success } else { p.text_muted })
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.toggle_recap_privacy_mask();
                                        cx.notify();
                                    }))
                                    .child(if mask { "脱敏开" } else { "脱敏关" })
                            })
                            .child(
                                div()
                                    .id("ov-open-timeline")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_secondary)
                                    .hover(|s| s.bg(p.card_hover).text_color(p.text))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.show_timeline_modal = true;
                                        cx.notify();
                                    }))
                                    .child(format!("进度时间线 ({})", self.state.timeline.len())),
                            ),
                    ),
            )
            .child(dim_row(
                "全成就解锁",
                dg.achievements_unlocked,
                dg.achievements_total,
                p.accent,
            ))
            .child(dim_row(
                "图鉴道具收集",
                dg.items_collected,
                dg.items_total,
                p.info,
            ))
            .child(dim_row(
                "34 角色困难红标",
                dg.hard_marks,
                dg.hard_marks_total,
                p.danger,
            ))
            .child(dim_row(
                "45 项挑战完成",
                dg.challenges_completed,
                dg.challenges_total,
                p.warning,
            ));

        let stat_tile =
            |code: &'static str, title: &'static str, val: String, sub: &'static str, accent: Rgba| {
                div()
                    .relative()
                    .flex_1()
                    .min_w(px(95.))
                    .p(px(10.))
                    .rounded(px(12.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(1.))
                            .bg(p.hairline),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .truncate()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .px(px(4.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(p.card)
                                    .text_size(px(9.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_muted)
                                    .child(code),
                            ),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent)
                            .child(val),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .truncate()
                            .child(sub),
                    )
            };

        let right_card = div()
            .w_full()
            .h_full()
            .p(px(18.))
            .rounded(px(16.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadows())
            .flex()
            .flex_col()
            .gap(px(12.))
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
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child("核心存档统计与捐款机"),
                    )
                    .child(
                        div()
                            .id("ov-goto-workshop")
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(999.))
                            .bg(p.accent_soft)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .hover(|s| s.bg(p.card_hover))
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.active_tab = crate::app_state::ActiveTab::Workshop;
                                this.state.bump_motion();
                                cx.notify();
                            }))
                            .child("去存档工坊 →"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(stat_tile(
                        "SHOP",
                        "商店捐款机",
                        format!("{} / 999", st.shop_donation_coins),
                        "999 满档防炸机",
                        p.warning,
                    ))
                    .child(stat_tile(
                        "GREED",
                        "贪婪捐款机",
                        format!("{} / 1000", st.greed_donation_coins),
                        "1000 解锁店主",
                        p.warning,
                    ))
                    .child(stat_tile(
                        "EDEN",
                        "伊甸代币",
                        format!("{}", st.eden_tokens),
                        "Eden / 里伊甸",
                        p.info,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(stat_tile(
                        "MOMS",
                        "妈心击杀",
                        format!("{}", st.mom_kills),
                        "推进局击杀数",
                        p.success,
                    ))
                    .child(stat_tile(
                        "DEATH",
                        "死亡次数",
                        format!("{}", st.deaths),
                        "不含复活消耗",
                        p.danger,
                    ))
                    .child(stat_tile(
                        "STREAK",
                        "当前 / 最高连胜",
                        format!("{} / {}", st.win_streak, st.best_streak),
                        "连续通关记录",
                        if st.win_streak >= 0 {
                            p.success
                        } else {
                            p.danger
                        },
                    )),
            );

        Some(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_stretch()
                .gap(px(14.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(320.))
                        .flex()
                        .flex_col()
                        .child(motion::with_bento_entrance(
                            "ov-deadgod",
                            epoch,
                            120,
                            p.comet_accent,
                            16.0,
                            true,
                            left_card,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(320.))
                        .flex()
                        .flex_col()
                        .child(motion::with_bento_entrance(
                            "ov-counters",
                            epoch,
                            160,
                            p.comet_accent,
                            16.0,
                            true,
                            right_card,
                        )),
                )
                .into_any_element(),
        )
    }

    /// 居中进度时间线弹窗。
    pub(crate) fn render_timeline_modal(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let entries = self.state.timeline.clone();
        let modal = div()
            .id("timeline-modal-card")
            .relative()
            .w(px(680.))
            .max_w_full()
            .max_h(px(520.))
            .rounded(px(20.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
            .shadow(p.modal_shadows())
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(motion::vektor_top_rim(0.0, p.comet_accent, 20.0))
            .child(
                div()
                    .px(px(20.))
                    .py(px(16.))
                    .border_b_1()
                    .border_color(p.border)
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
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("存档进度时间线"),
                            )
                            .child(motion::vektor_status_pill(
                                format!("共 {} 条记录", entries.len()),
                                p.info,
                                p.info_soft,
                                p.info,
                            )),
                    )
                    .child(
                        div()
                            .id("timeline-close")
                            .cursor_pointer()
                            .px(px(12.))
                            .py(px(5.))
                            .rounded(px(999.))
                            .bg(p.card_alt)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_secondary)
                            .hover(|s| s.bg(p.card_hover))
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.show_timeline_modal = false;
                                cx.notify();
                            }))
                            .child("关闭"),
                    ),
            )
            .child(
                div()
                    .id("timeline-scroll")
                    .flex_1()
                    .min_h(px(160.))
                    .overflow_y_scroll()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .when(entries.is_empty(), |el| {
                        el.child(
                            div()
                                .py(px(36.))
                                .text_center()
                                .text_sm()
                                .text_color(p.text_muted)
                                .child("暂无时间线记录。开启存档监听并载入存档后会自动记录每次进度变化。"),
                        )
                    })
                    .children(entries.into_iter().map(|e| {
                        div()
                            .p(px(12.))
                            .rounded(px(12.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(6.))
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
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(pill(
                                                &e.timestamp_label,
                                                p.text_secondary,
                                                p.card,
                                            ))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .child(e.save_label),
                                            ),
                                    )
                                    .child(pill(
                                        &format!("死神 {:.1}%", e.dead_god_percent),
                                        p.accent,
                                        p.accent_soft,
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .child(e.summary_zh),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(6.))
                                    .child(pill(
                                        &format!("成就 {}", e.achievements_count),
                                        p.info,
                                        p.info_soft,
                                    ))
                                    .child(pill(
                                        &format!("图鉴 {}", e.collected_items_count),
                                        p.success,
                                        p.success_soft,
                                    ))
                                    .child(pill(
                                        &format!("红标 {}", e.hard_marks_count),
                                        p.danger,
                                        p.danger_soft,
                                    ))
                                    .child(pill(
                                        &format!("挑战 {}/45", e.challenges_count),
                                        p.warning,
                                        p.warning_soft,
                                    )),
                            )
                    })),
            );

        div()
            .id("timeline-modal-scrim")
            .absolute()
            .inset_0()
            .p(px(16.))
            .bg(p.scrim)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _w, cx| {
                    this.state.show_timeline_modal = false;
                    cx.notify();
                }),
            )
            .child(motion::with_modal_entrance("timeline-modal", modal))
    }
}
