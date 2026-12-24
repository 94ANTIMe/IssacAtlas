//! 「差最后几件拿死神」未收集道具按道具池 + 效果标签 + 解锁状态组合速刷建议视图。

use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{EffectTag, GoalRef};

use crate::motion;
use crate::style::Palette;
use crate::ui::{pill, AtlasApp};

impl AtlasApp {
    pub(crate) fn render_farming_guide_view(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(guide) = self.state.farming_guide() else {
            return div()
                .p(px(28.))
                .rounded(px(16.))
                .bg(p.card)
                .border_1()
                .border_color(p.border)
                .shadow(p.card_shadows())
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child("加载存档后即可生成未收集道具池组合刷取建议"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child("会自动按「效果类型 + 所在道具池 + 当前解锁状态」聚合，区分可立即用 D6 刷的道具与同池待解锁道具。"),
                )
                .child(
                    div()
                        .id("farm-import-btn")
                        .cursor_pointer()
                        .px(px(16.))
                        .py(px(8.))
                        .rounded(px(999.))
                        .bg(p.accent)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.on_accent)
                        .hover(|s| s.bg(p.accent_hover))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.open_file_picker(cx);
                        }))
                        .child("导入存档分析"),
                )
                .into_any_element();
        };

        let epoch = self.state.motion_epoch;
        let active_tag = self.state.farming_effect_tag;

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 顶部速览 KPI + 效果标签过滤栏
            .child(
                div()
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
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(if guide.total_uncollected == 0 && guide.locked_uncollected == 0 {
                                                "恭喜！当前筛选条件下所有道具均已收集"
                                            } else {
                                                "未收集道具池 · 效果类型 + 解锁状态组合建议"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .child("按效果标签快速筛出目标池缺口；点击已解锁道具查看详情，点击未解锁道具直接进入反查向导。"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(8.))
                                    .child(pill(
                                        &format!("可立即刷 {} 件", guide.total_uncollected),
                                        p.accent,
                                        p.accent_soft,
                                    ))
                                    .child(pill(
                                        &format!("同池待解锁 {} 件", guide.locked_uncollected),
                                        p.danger,
                                        p.danger_soft,
                                    ))
                                    .child(pill(
                                        &format!("涉及 {} 个道具池", guide.groups.len()),
                                        p.success,
                                        p.success_soft,
                                    )),
                            ),
                    )
                    // 效果类型快捷胶囊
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
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_muted)
                                    .child("按效果筛选："),
                            )
                            .child({
                                let is_all = active_tag.is_none();
                                div()
                                    .id("farm-tag-all")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(999.))
                                    .bg(if is_all { p.accent } else { p.card_alt })
                                    .border_1()
                                    .border_color(if is_all { p.accent } else { p.border })
                                    .text_xs()
                                    .font_weight(if is_all { FontWeight::BOLD } else { FontWeight::NORMAL })
                                    .text_color(if is_all { p.on_accent } else { p.text_secondary })
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.farming_effect_tag = None;
                                        cx.notify();
                                    }))
                                    .child("全部效果")
                            })
                            .children(EffectTag::ALL.into_iter().map(|tag| {
                                let active = active_tag == Some(tag);
                                div()
                                    .id(SharedString::from(format!("farm-tag-{tag:?}")))
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(999.))
                                    .bg(if active { p.accent } else { p.card_alt })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .text_xs()
                                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::NORMAL })
                                    .text_color(if active { p.on_accent } else { p.text_secondary })
                                    .hover(|s| if active { s } else { s.bg(p.card_hover) })
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.farming_effect_tag =
                                            if active { None } else { Some(tag) };
                                        cx.notify();
                                    }))
                                    .child(tag.label_zh())
                            })),
                    ),
            )
            // 按道具池稀缺度排序的组合刷取卡片
            .children(guide.groups.into_iter().enumerate().map(|(gidx, group)| {
                let scarcity_tag = match group.scarcity_rank {
                    1..=3 => ("高稀缺 · 建议重点收尾", p.danger, p.danger_soft),
                    4..=6 => ("中等稀缺 · 专项路线", p.warning, p.warning_soft),
                    _ => ("常规池 · 顺手扫池", p.info, p.info_soft),
                };

                let pool_card = div()
                    .w_full()
                    .p(px(16.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    // 池标题 + 已解锁/待解锁数量 + 稀缺标签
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
                                            .child(group.pool_name_zh),
                                    )
                                    .when(group.unlocked_count > 0, |el| {
                                        el.child(pill(
                                            &format!("可立即刷 {} 件", group.unlocked_count),
                                            p.success,
                                            p.success_soft,
                                        ))
                                    })
                                    .when(group.locked_count > 0, |el| {
                                        el.child(pill(
                                            &format!("待解锁 {} 件", group.locked_count),
                                            p.danger,
                                            p.danger_soft,
                                        ))
                                    }),
                            )
                            .child(pill(scarcity_tag.0, scarcity_tag.1, scarcity_tag.2)),
                    )
                    // 组合刷取建议条（结合效果+解锁状态）
                    .child(
                        div()
                            .p(px(11.))
                            .rounded(px(10.))
                            .bg(p.accent_soft)
                            .border_l_2()
                            .border_color(p.accent)
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.accent)
                                    .child(group.combo_advice_zh),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(group.strategy_tip_zh),
                            ),
                    )
                    // 区域 A：已解锁可直接同局刷出的道具
                    .when(!group.items.is_empty(), |box_el| {
                        box_el.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(8.))
                                .children(group.items.into_iter().map(|item| {
                                    let iid = item.id;
                                    let (qfg, qbg) = p.quality_colors(item.quality);
                                    let icon_el: AnyElement =
                                        if let Some(path) = self.state.icon_path_for(iid).cloned() {
                                            img(path)
                                                .w(px(30.))
                                                .h(px(30.))
                                                .object_fit(ObjectFit::Contain)
                                                .into_any_element()
                                        } else {
                                            div()
                                                .w(px(30.))
                                                .h(px(30.))
                                                .rounded(px(6.))
                                                .bg(qbg)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(qfg)
                                                .child(format!("{iid}"))
                                                .into_any_element()
                                        };

                                    div()
                                        .id(SharedString::from(format!("farm-item-{gidx}-{iid}")))
                                        .cursor_pointer()
                                        .px(px(10.))
                                        .py(px(7.))
                                        .rounded(px(10.))
                                        .bg(p.card_alt)
                                        .border_1()
                                        .border_color(p.border)
                                        .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                        .active(|s| s.bg(p.card_active))
                                        .on_click(cx.listener(move |this, _, _w, cx| {
                                            this.state.selected_item_id = Some(iid);
                                            cx.notify();
                                        }))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(icon_el)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(5.))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(p.text)
                                                                .child(item.name_zh),
                                                        )
                                                        .child(pill(
                                                            Palette::quality_label(item.quality),
                                                            qfg,
                                                            qbg,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_muted)
                                                        .child(item.effect_summary_zh),
                                                ),
                                        )
                                })),
                        )
                    })
                    // 区域 B：同池尚未解锁的道具（点击直达反查前置链）
                    .when(!group.locked_items.is_empty(), |box_el| {
                        box_el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .pt(px(4.))
                                .border_t_1()
                                .border_color(p.border)
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.danger)
                                        .child(format!(
                                            "同池尚待解锁（{} 件，点击直达前置反查向导）：",
                                            group.locked_items.len()
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(6.))
                                        .children(group.locked_items.into_iter().take(12).map(|item| {
                                            let iid = item.id;
                                            let (qfg, qbg) = p.quality_colors(item.quality);
                                            div()
                                                .id(SharedString::from(format!("farm-lock-{gidx}-{iid}")))
                                                .cursor_pointer()
                                                .px(px(9.))
                                                .py(px(5.))
                                                .rounded(px(9.))
                                                .bg(p.danger_soft)
                                                .border_1()
                                                .border_color(p.danger)
                                                .hover(|s| s.bg(p.card_hover))
                                                .on_click(cx.listener(move |this, _, _w, cx| {
                                                    this.state.open_goal_wizard_for(GoalRef::Item(iid));
                                                    cx.notify();
                                                }))
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(5.))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.text)
                                                        .child(format!("🔒 {}", item.name_zh)),
                                                )
                                                .child(pill(
                                                    Palette::quality_label(item.quality),
                                                    qfg,
                                                    qbg,
                                                ))
                                        })),
                                ),
                        )
                    });

                motion::with_bento_entrance(
                    SharedString::from(format!("farm-pool-{gidx}")),
                    epoch,
                    (gidx as u64).min(6) * 55,
                    p.comet_accent,
                    16.0,
                    gidx < 2,
                    pool_card,
                )
            }))
            .into_any_element()
    }
}
