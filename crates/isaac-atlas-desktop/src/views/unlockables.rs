//! 需解锁的非道具掉落物分析视图（饰品 / 胶囊 / 塔罗与卡牌 / 符文与魂石 / 特殊掉落物与箱子）。

use gpui_kit::component::input::Input;
use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{normalize_search_aliases, GoalRef, UnlockableCategory};

use crate::app_state::AchievementFilter;
use crate::motion;
use crate::platform::open_external;
use crate::style::Palette;
use crate::ui::AtlasApp;

#[derive(Clone)]
struct DisplayUnlockable {
    id: String,
    numeric_id: u32,
    category: UnlockableCategory,
    name_zh: String,
    name_en: String,
    effect_zh: String,
    achievement_id: Option<u32>,
    unlocked: Option<bool>,
    unlock_method_zh: String,
    huiji_page: Option<String>,
}

impl AtlasApp {
    pub(crate) fn render_unlockables_view(
        &mut self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cat_filter = self.state.unlockable_category_filter;
        let st_filter = self.state.unlockable_status_filter;
        let kw = normalize_search_aliases(&self.state.unlockable_search_query);
        let has_save = self.state.report.is_some();

        let all: Vec<DisplayUnlockable> = if let Some(report) = &self.state.report {
            report
                .unlockables
                .iter()
                .map(|u| DisplayUnlockable {
                    id: u.id.clone(),
                    numeric_id: u.numeric_id,
                    category: u.category,
                    name_zh: u.name_zh.clone(),
                    name_en: u.name_en.clone(),
                    effect_zh: u.effect_zh.clone(),
                    achievement_id: u.achievement_id,
                    unlocked: Some(u.unlocked),
                    unlock_method_zh: u.unlock_method_zh.clone(),
                    huiji_page: u.huiji_page.clone(),
                })
                .collect()
        } else {
            self.state
                .catalog
                .unlockables
                .iter()
                .map(|u| DisplayUnlockable {
                    id: u.id.clone(),
                    numeric_id: u.numeric_id,
                    category: u.category,
                    name_zh: u.name_zh.clone(),
                    name_en: u.name_en.clone(),
                    effect_zh: u.effect_zh.clone(),
                    achievement_id: u.achievement_id,
                    unlocked: None,
                    unlock_method_zh: u.unlock_method_zh.clone(),
                    huiji_page: u.huiji_page.clone(),
                })
                .collect()
        };

        let filtered: Vec<DisplayUnlockable> = all
            .iter()
            .filter(|u| {
                let c_ok = cat_filter.map(|c| u.category == c).unwrap_or(true);
                let s_ok = match st_filter {
                    AchievementFilter::All => true,
                    AchievementFilter::Unlocked => u.unlocked == Some(true),
                    AchievementFilter::Locked => u.unlocked == Some(false),
                };
                let k_ok = kw.is_empty()
                    || u.name_zh.to_ascii_lowercase().contains(&kw)
                    || u.name_en.to_ascii_lowercase().contains(&kw)
                    || u.effect_zh.to_ascii_lowercase().contains(&kw)
                    || u.unlock_method_zh.to_ascii_lowercase().contains(&kw)
                    || u.id.to_ascii_lowercase().contains(&kw)
                    || u.category.display_zh().contains(&kw);
                c_ok && s_ok && k_ok
            })
            .cloned()
            .collect();

        let per_page = 24usize;
        let total = filtered.len();
        let total_pages = total.div_ceil(per_page).max(1);
        let page = self.state.unlockable_page_index.min(total_pages - 1);
        self.state.unlockable_page_index = page;
        let start = page * per_page;
        let end = (start + per_page).min(total);
        let slice = &filtered[start..end];
        let rows: Vec<Vec<DisplayUnlockable>> = slice.chunks(2).map(|c| c.to_vec()).collect();
        let epoch = self.state.motion_epoch;

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 顶部五大掉落分类进度统计条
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
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("非道具掉落物解锁分析（饰品 / 胶囊 / 塔罗与卡牌 / 符文与魂石 / 箱子掉落）"),
                            )
                            .child(motion::vektor_status_pill(
                                if has_save {
                                    let unlocked_n =
                                        all.iter().filter(|u| u.unlocked == Some(true)).count();
                                    format!("已解锁 {unlocked_n} / {}", all.len())
                                } else {
                                    format!("共收录 {} 项需解锁掉落物", all.len())
                                },
                                p.accent,
                                p.accent_soft,
                                p.accent,
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_stretch()
                            .gap(px(8.))
                            .children(UnlockableCategory::ALL.into_iter().map(|cat| {
                                let total_c = all.iter().filter(|u| u.category == cat).count();
                                let unl_c = all
                                    .iter()
                                    .filter(|u| u.category == cat && u.unlocked == Some(true))
                                    .count();
                                let active = cat_filter == Some(cat);
                                let cat_icon = self.state.unlockable_image("", cat, 0);
                                let ratio = if total_c == 0 {
                                    0.0
                                } else {
                                    (unl_c as f32 / total_c as f32).clamp(0.0, 1.0)
                                };
                                div()
                                    .id(SharedString::from(format!("unl-kpi-{cat:?}")))
                                    .relative()
                                    .flex_1()
                                    .min_w(px(118.))
                                    .cursor_pointer()
                                    .p(px(11.))
                                    .rounded(px(12.))
                                    .bg(if active { p.card_selected } else { p.card_alt })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .hover(|s| s.bg(p.card_hover))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.unlockable_category_filter = if active {
                                            None
                                        } else {
                                            Some(cat)
                                        };
                                        this.state.unlockable_page_index = 0;
                                        cx.notify();
                                    }))
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .left(px(10.))
                                            .right(px(10.))
                                            .h(px(1.))
                                            .bg(p.hairline),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .when_some(cat_icon, |r, icon| {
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
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(if active { p.accent } else { p.text })
                                                    .truncate()
                                                    .child(cat.display_zh()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(if has_save {
                                                format!("{unl_c} / {total_c}")
                                            } else {
                                                format!("{total_c} 项")
                                            }),
                                    )
                                    .when(has_save, |box_el| {
                                        box_el.child(
                                            div()
                                                .w_full()
                                                .h(px(3.))
                                                .rounded(px(999.))
                                                .bg(p.card)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(ratio))
                                                        .rounded(px(999.))
                                                        .bg(if active { p.accent } else { p.success }),
                                                ),
                                        )
                                    })
                            })),
                    ),
            )
            // 搜索与状态筛选栏
            .child(
                div()
                    .relative()
                    .p(px(14.))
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
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(220.))
                                    .rounded(px(8.))
                                    .bg(p.input_bg)
                                    .child(Input::new(&self.unlockable_search_input).cleanable(true)),
                            )
                            .children([
                                (AchievementFilter::All, "全部状态"),
                                (AchievementFilter::Locked, "未解锁"),
                                (AchievementFilter::Unlocked, "已解锁"),
                            ].into_iter().map(|(f, lbl)| {
                                let active = st_filter == f;
                                div()
                                    .id(SharedString::from(format!("unl-st-{f:?}")))
                                    .cursor_pointer()
                                    .px(px(11.))
                                    .py(px(6.))
                                    .rounded(px(999.))
                                    .bg(if active { p.accent } else { p.card_alt })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .text_xs()
                                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::NORMAL })
                                    .text_color(if active { p.on_accent } else { p.text_secondary })
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.unlockable_status_filter = f;
                                        this.state.unlockable_page_index = 0;
                                        cx.notify();
                                    }))
                                    .child(lbl)
                            }))
                            .when(cat_filter.is_some() || st_filter != AchievementFilter::All, |el| {
                                el.child(
                                    div()
                                        .id("unl-reset")
                                        .cursor_pointer()
                                        .px(px(10.))
                                        .py(px(6.))
                                        .rounded(px(999.))
                                        .bg(p.card_alt)
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .hover(|s| s.bg(p.card_hover))
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.state.unlockable_category_filter = None;
                                            this.state.unlockable_status_filter = AchievementFilter::All;
                                            this.state.unlockable_page_index = 0;
                                            cx.notify();
                                        }))
                                        .child("清空筛选"),
                                )
                            }),
                    ),
            )
            // 结果统计
            .child(
                div()
                    .px(px(4.))
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(format!(
                        "共匹配 {total} 项掉落物 · 当前显示 {}-{} 项（点击「反查前置」可查看完整角色/标记依赖链）",
                        if total == 0 { 0 } else { start + 1 },
                        end
                    )),
            )
            // 双列卡片网格
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(rows.into_iter().enumerate().map(|(ridx, row)| {
                        let single = row.len() == 1;
                        let row_el = div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(px(10.))
                            .children(row.into_iter().map(|u| self.render_unlockable_card(u, p, cx)))
                            .when(single, |el| el.child(div().flex_1().min_w_0()));
                        motion::with_bento_entrance(
                            format!("unl-row-{ridx}"),
                            epoch,
                            (ridx as u64).min(8) * 28,
                            p.comet_accent,
                            14.0,
                            false,
                            row_el,
                        )
                    })),
            )
            // 分页条
            .when(total_pages > 1, |el| {
                let prev_dis = page == 0;
                let next_dis = page + 1 >= total_pages;
                el.child(
                    div()
                        .p(px(12.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!("第 {} / {total_pages} 页", page + 1)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .id("unl-prev")
                                        .px(px(12.))
                                        .py(px(5.))
                                        .rounded(px(8.))
                                        .bg(p.card_alt)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(if prev_dis { p.text_muted } else { p.text })
                                        .when(!prev_dis, |b| {
                                            b.cursor_pointer()
                                                .hover(|s| s.bg(p.card_hover))
                                                .on_click(cx.listener(move |this, _, _w, cx| {
                                                    this.state.unlockable_page_index =
                                                        page.saturating_sub(1);
                                                    cx.notify();
                                                }))
                                        })
                                        .child("上一页"),
                                )
                                .child(
                                    div()
                                        .id("unl-next")
                                        .px(px(12.))
                                        .py(px(5.))
                                        .rounded(px(8.))
                                        .bg(p.card_alt)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(if next_dis { p.text_muted } else { p.text })
                                        .when(!next_dis, |b| {
                                            b.cursor_pointer()
                                                .hover(|s| s.bg(p.card_hover))
                                                .on_click(cx.listener(move |this, _, _w, cx| {
                                                    this.state.unlockable_page_index =
                                                        (page + 1).min(total_pages - 1);
                                                    cx.notify();
                                                }))
                                        })
                                        .child("下一页"),
                                ),
                        ),
                )
            })
            .into_any_element()
    }

    fn render_unlockable_card(
        &self,
        u: DisplayUnlockable,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let goal = GoalRef::Unlockable(u.id.clone());
        let pinned = self.state.is_goal_pinned(&goal);
        let (cat_fg, cat_bg) = match u.category {
            UnlockableCategory::Trinket => (p.warning, p.warning_soft),
            UnlockableCategory::Pill => (p.info, p.info_soft),
            UnlockableCategory::CardTarot => (p.accent, p.accent_soft),
            UnlockableCategory::RuneSoul => (p.success, p.success_soft),
            UnlockableCategory::PickupOther => (p.danger, p.danger_soft),
        };

        let icon_el: AnyElement =
            if let Some(icon) = self
                .state
                .unlockable_image(&u.id, u.category, u.numeric_id)
            {
                div()
                    .w(px(44.))
                    .h(px(44.))
                    .flex_shrink_0()
                    .rounded(px(10.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(img(icon).w(px(32.)).h(px(32.)).object_fit(ObjectFit::Contain))
                    .into_any_element()
            } else {
                div()
                    .w(px(44.))
                    .h(px(44.))
                    .flex_shrink_0()
                    .rounded(px(10.))
                    .bg(cat_bg)
                    .border_1()
                    .border_color(cat_fg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(cat_fg)
                    .child(u.id.clone())
                    .into_any_element()
            };

        let goal_for_wizard = goal.clone();
        let goal_for_pin = goal;
        let wiki_url = u.huiji_page.clone();

        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(13.))
            .rounded(px(14.))
            .bg(p.card)
            .border_1()
            .border_color(match u.unlocked {
                Some(false) => p.border_strong,
                _ => p.border,
            })
            .shadow(p.card_shadows())
            .flex()
            .flex_row()
            .items_start()
            .gap(px(11.))
            .child(motion::vektor_top_rim(0.0, cat_fg, 14.0))
            .child(icon_el)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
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
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .truncate()
                                            .child(u.name_zh),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(u.id.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(motion::vektor_status_pill(
                                        u.category.display_zh(),
                                        cat_fg,
                                        cat_bg,
                                        cat_fg,
                                    ))
                                    .when_some(u.unlocked, |el, ok| {
                                        if ok {
                                            el.child(motion::vektor_status_pill(
                                                "已解锁",
                                                p.success,
                                                p.success_soft,
                                                p.success,
                                            ))
                                        } else {
                                            el.child(motion::vektor_status_pill(
                                                "未解锁",
                                                p.danger,
                                                p.danger_soft,
                                                p.danger,
                                            ))
                                        }
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(u.effect_zh),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!(
                                "解锁条件：{}{}",
                                u.unlock_method_zh,
                                u.achievement_id
                                    .map(|aid| format!("（成就 #{aid}）"))
                                    .unwrap_or_default()
                            )),
                    )
                    .child(
                        div()
                            .mt_auto()
                            .pt(px(6.))
                            .border_t_1()
                            .border_color(p.border)
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id(SharedString::from(format!("unl-wiz-{}", u.id)))
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.open_goal_wizard_for(goal_for_wizard.clone());
                                        cx.notify();
                                    }))
                                    .child("反查前置"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("unl-pin-{}", u.id)))
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(if pinned { p.accent } else { p.card_alt })
                                    .border_1()
                                    .border_color(if pinned { p.accent } else { p.border })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if pinned { p.on_accent } else { p.text_secondary })
                                    .hover(|s| if pinned { s } else { s.bg(p.card_hover) })
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.toggle_pin_goal(goal_for_pin.clone());
                                        cx.notify();
                                    }))
                                    .child(if pinned { "已置顶" } else { "置顶目标" }),
                            )
                            .when_some(wiki_url, |el, url| {
                                el.child(
                                    div()
                                        .id(SharedString::from(format!("unl-wiki-{}", u.id)))
                                        .cursor_pointer()
                                        .px(px(9.))
                                        .py(px(3.))
                                        .rounded(px(999.))
                                        .bg(p.card_alt)
                                        .text_xs()
                                        .text_color(p.info)
                                        .hover(|s| s.bg(p.info_soft))
                                        .on_click(move |_, _, _| open_external(&url))
                                        .child("灰机 Wiki"),
                                )
                            }),
                    ),
            )
    }
}
