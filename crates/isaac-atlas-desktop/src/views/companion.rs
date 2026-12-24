//! 迷你置顶游戏伴侣悬浮窗（独立 GPUI 窗口 + Windows `HWND_TOPMOST`）。
//! 支持双模式：「置顶目标缺口模式」（有置顶目标时默认仅展示置顶缺口）与「智能路线推荐模式」。

use std::time::Duration;

use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{resolve_goal_chain, RouteStrategy};

use crate::app_state::CompanionViewMode;
use crate::platform::{set_window_topmost_by_title, COMPANION_WINDOW_TITLE};
use crate::style::Palette;
use crate::ui::{mark_short_zh, pill, AtlasApp};

pub struct CompanionWindowView {
    parent: WeakEntity<AtlasApp>,
}

impl CompanionWindowView {
    pub fn new(parent: WeakEntity<AtlasApp>, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(160))
                .await;
            let topmost = this
                .update(cx, |view, cx| {
                    view.parent
                        .upgrade()
                        .map(|p| p.read(cx).state.companion_topmost)
                        .unwrap_or(true)
                })
                .unwrap_or(true);
            set_window_topmost_by_title(COMPANION_WINDOW_TITLE, topmost);

            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(1500))
                    .await;
                let ok = this.update(cx, |_, cx| cx.notify()).is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        Self { parent }
    }
}

impl Render for CompanionWindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(parent_entity) = self.parent.upgrade() else {
            return div()
                .size_full()
                .p(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .child("主窗口已关闭")
                .into_any_element();
        };

        let (
            p,
            strategy,
            topmost,
            mode,
            pinned_count,
            pinned_idx,
            pinned_plan_opt,
            pinned_icon,
            pinned_boss_icons,
            rec_opt,
            rec_count,
            rec_idx,
            char_icon,
            boss_icon,
            item_icons,
        ) = {
            let app = parent_entity.read(cx);
            let p = Palette::new(app.state.theme);
            let strategy = app.state.prefs.preferred_strategy;
            let topmost = app.state.companion_topmost;
            let pinned_goals = &app.state.prefs.pinned_goals;
            let pinned_count = pinned_goals.len();
            let effective_mode = if pinned_count == 0 {
                CompanionViewMode::Routes
            } else {
                app.state.companion_mode
            };
            let pinned_idx = if pinned_count == 0 {
                0
            } else {
                app.state.companion_pinned_index % pinned_count
            };
            let pinned_plan_opt = pinned_goals
                .get(pinned_idx)
                .and_then(|g| resolve_goal_chain(g, app.state.report.as_ref(), &app.state.catalog));
            let pinned_icon = pinned_plan_opt.as_ref().and_then(|pl| {
                pl.reward_item_id
                    .and_then(|iid| app.state.icon_path_for(iid).cloned())
                    .or_else(|| {
                        pl.reward_trinket_id
                            .and_then(|tid| app.state.trinket_icon_path_for(tid).cloned())
                    })
                    .or_else(|| {
                        pl.character_id
                            .and_then(|cid| app.state.char_icon_path_for(cid).cloned())
                    })
            });
            let pinned_boss_icons: Vec<(String, Option<std::path::PathBuf>)> = pinned_plan_opt
                .as_ref()
                .map(|pl| {
                    pl.missing_marks
                        .iter()
                        .take(5)
                        .map(|(_, ch, mk)| {
                            (
                                format!("{ch}·{}", mark_short_zh(*mk)),
                                app.state.boss_icon_path_for(*mk).cloned(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();

            let recs = app
                .state
                .report
                .as_ref()
                .map(|r| r.recommendations[&strategy].clone())
                .unwrap_or_default();
            let rec_count = recs.len();
            let rec_idx = if rec_count == 0 {
                0
            } else {
                app.state.companion_rec_index % rec_count
            };
            let rec_opt = recs.get(rec_idx).cloned();
            let char_icon = rec_opt
                .as_ref()
                .and_then(|r| r.character_id)
                .and_then(|cid| app.state.char_icon_path_for(cid).cloned());
            let boss_icon = rec_opt
                .as_ref()
                .and_then(|r| r.targets.iter().find_map(|t| t.mark_kind))
                .and_then(|mk| app.state.boss_icon_path_for(mk).cloned());
            let item_icons: Vec<(u32, String, Option<std::path::PathBuf>)> = rec_opt
                .as_ref()
                .map(|r| {
                    r.targets
                        .iter()
                        .filter_map(|t| {
                            let iid = t.reward_item_id?;
                            Some((
                                iid,
                                t.reward_name_zh.clone(),
                                app.state.icon_path_for(iid).cloned(),
                            ))
                        })
                        .take(3)
                        .collect()
                })
                .unwrap_or_default();
            (
                p,
                strategy,
                topmost,
                effective_mode,
                pinned_count,
                pinned_idx,
                pinned_plan_opt,
                pinned_icon,
                pinned_boss_icons,
                rec_opt,
                rec_count,
                rec_idx,
                char_icon,
                boss_icon,
                item_icons,
            )
        };

        let parent_for_top = parent_entity.clone();
        let parent_for_next = parent_entity.clone();
        let parent_for_mode_pin = parent_entity.clone();
        let parent_for_mode_route = parent_entity.clone();

        let (active_idx, active_total) = match mode {
            CompanionViewMode::PinnedGaps => (pinned_idx, pinned_count),
            CompanionViewMode::Routes => (rec_idx, rec_count),
        };

        div()
            .id("companion-root")
            .size_full()
            .bg(p.canvas)
            .text_color(p.text)
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(9.))
            // 顶栏：模式切换 + 置顶切换 + 轮换目标 + 关闭
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.))
                            .when(pinned_count > 0, |el| {
                                el.child(
                                    div()
                                        .id("comp-mode-pin")
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(3.))
                                        .rounded(px(999.))
                                        .bg(if mode == CompanionViewMode::PinnedGaps {
                                            p.accent
                                        } else {
                                            p.card
                                        })
                                        .border_1()
                                        .border_color(if mode == CompanionViewMode::PinnedGaps {
                                            p.accent
                                        } else {
                                            p.border
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if mode == CompanionViewMode::PinnedGaps {
                                            p.on_accent
                                        } else {
                                            p.text_secondary
                                        })
                                        .on_click(cx.listener(move |_, _, _w, cx| {
                                            parent_for_mode_pin.update(cx, |app, cx| {
                                                app.state.companion_mode =
                                                    CompanionViewMode::PinnedGaps;
                                                cx.notify();
                                            });
                                            cx.notify();
                                        }))
                                        .child(format!("置顶缺口({pinned_count})")),
                                )
                            })
                            .child(
                                div()
                                    .id("comp-mode-route")
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(if mode == CompanionViewMode::Routes {
                                        p.accent
                                    } else {
                                        p.card
                                    })
                                    .border_1()
                                    .border_color(if mode == CompanionViewMode::Routes {
                                        p.accent
                                    } else {
                                        p.border
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if mode == CompanionViewMode::Routes {
                                        p.on_accent
                                    } else {
                                        p.text_secondary
                                    })
                                    .on_click(cx.listener(move |_, _, _w, cx| {
                                        parent_for_mode_route.update(cx, |app, cx| {
                                            app.state.companion_mode = CompanionViewMode::Routes;
                                            cx.notify();
                                        });
                                        cx.notify();
                                    }))
                                    .child("路线推荐"),
                            )
                            .when(active_total > 0, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(format!("{}/{active_total}", active_idx + 1)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                div()
                                    .id("comp-pin")
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(if topmost { p.accent } else { p.card })
                                    .border_1()
                                    .border_color(if topmost { p.accent } else { p.border })
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if topmost { p.on_accent } else { p.text_secondary })
                                    .on_click(cx.listener(move |_, _, _w, cx| {
                                        let next = !topmost;
                                        parent_for_top.update(cx, |app, cx| {
                                            app.state.companion_topmost = next;
                                            cx.notify();
                                        });
                                        set_window_topmost_by_title(COMPANION_WINDOW_TITLE, next);
                                        cx.notify();
                                    }))
                                    .child(if topmost { "已置顶" } else { "置顶" }),
                            )
                            .when(active_total > 1, |el| {
                                el.child(
                                    div()
                                        .id("comp-next")
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(3.))
                                        .rounded(px(999.))
                                        .bg(p.card)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(p.text)
                                        .hover(|s| s.bg(p.card_hover))
                                        .on_click(cx.listener(move |_, _, _w, cx| {
                                            parent_for_next.update(cx, |app, cx| {
                                                if mode == CompanionViewMode::PinnedGaps {
                                                    app.state.companion_pinned_index =
                                                        app.state.companion_pinned_index.wrapping_add(1);
                                                } else {
                                                    app.state.companion_rec_index =
                                                        app.state.companion_rec_index.wrapping_add(1);
                                                }
                                                cx.notify();
                                            });
                                            cx.notify();
                                        }))
                                        .child("下一条 →"),
                                )
                            })
                            .child(
                                div()
                                    .id("comp-close")
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(p.card)
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.danger_soft).text_color(p.danger))
                                    .on_click(move |_, w, _| {
                                        w.remove_window();
                                    })
                                    .child("✕"),
                            ),
                    ),
            )
            // 模式一：仅显示置顶目标的剩余缺口
            .when(mode == CompanionViewMode::PinnedGaps, |el| {
                let pe_unpin = parent_entity.clone();
                el.child(match pinned_plan_opt {
                    Some(plan) => {
                        let unpin_g = plan.goal.clone();
                        let remaining_steps: Vec<_> =
                            plan.steps.into_iter().filter(|s| !s.completed).take(4).collect();
                        div()
                            .flex_1()
                            .p(px(12.))
                            .rounded(px(14.))
                            .bg(p.card)
                            .border_1()
                            .border_color(if plan.is_fully_done { p.success } else { p.accent })
                            .shadow(p.card_shadows())
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.))
                                            .when_some(pinned_icon, |row, path| {
                                                row.child(
                                                    div()
                                                        .p(px(3.))
                                                        .rounded(px(9.))
                                                        .bg(p.card_alt)
                                                        .child(
                                                            img(path)
                                                                .w(px(34.))
                                                                .h(px(34.))
                                                                .object_fit(ObjectFit::Contain),
                                                        ),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.))
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(p.text)
                                                            .truncate()
                                                            .child(plan.title_zh),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(if plan.is_fully_done {
                                                                p.success
                                                            } else {
                                                                p.warning
                                                            })
                                                            .truncate()
                                                            .child(plan.remaining_summary_zh),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("comp-unpin-cur")
                                            .cursor_pointer()
                                            .px(px(7.))
                                            .py(px(3.))
                                            .rounded(px(8.))
                                            .bg(p.card_alt)
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .hover(|s| s.bg(p.danger_soft).text_color(p.danger))
                                            .on_click(cx.listener(move |_, _, _w, cx| {
                                                pe_unpin.update(cx, |app, cx| {
                                                    app.state.unpin_goal(&unpin_g);
                                                    cx.notify();
                                                });
                                                cx.notify();
                                            }))
                                            .child("移出"),
                                    ),
                            )
                            // 缺失 Boss 快捷图标行
                            .when(!pinned_boss_icons.is_empty(), |box_el| {
                                box_el.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(5.))
                                        .children(pinned_boss_icons.into_iter().map(|(lbl, img_opt)| {
                                            div()
                                                .px(px(7.))
                                                .py(px(3.))
                                                .rounded(px(8.))
                                                .bg(p.danger_soft)
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(4.))
                                                .when_some(img_opt, |r, bp| {
                                                    r.child(
                                                        img(bp)
                                                            .w(px(16.))
                                                            .h(px(16.))
                                                            .object_fit(ObjectFit::Contain),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.danger)
                                                        .child(lbl),
                                                )
                                        })),
                                )
                            })
                            // 仅剩缺口步骤清单
                            .child(if remaining_steps.is_empty() {
                                div()
                                    .px(px(10.))
                                    .py(px(8.))
                                    .rounded(px(9.))
                                    .bg(p.success_soft)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.success)
                                    .child("该置顶目标已全部达成！可点击右上角「移出」。")
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .children(remaining_steps.into_iter().map(|st| {
                                        div()
                                            .px(px(8.))
                                            .py(px(5.))
                                            .rounded(px(8.))
                                            .bg(p.card_alt)
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(format!("⬜ {}", st.title_zh)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .truncate()
                                                    .child(st.detail_zh),
                                            )
                                    }))
                                    .into_any_element()
                            })
                            .into_any_element()
                    }
                    None => div()
                        .flex_1()
                        .p(px(14.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("暂无置顶目标，请在主窗口「目标反查向导」或道具详情中点击置顶。")
                        .into_any_element(),
                })
            })
            // 模式二：智能路线推荐（保留原有能力）
            .when(mode == CompanionViewMode::Routes, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(4.))
                        .children(
                            [
                                (RouteStrategy::Quality4First, "Q4优先"),
                                (RouteStrategy::Quality3PlusFirst, "Q3+"),
                                (RouteStrategy::CharacterUnlockFirst, "解锁角色"),
                                (RouteStrategy::MultiTargetSingleRun, "单局多标"),
                                (RouteStrategy::AllAchievementsFirst, "全成就"),
                            ]
                            .into_iter()
                            .map(|(st, short)| {
                                let active = st == strategy;
                                let pe = parent_entity.clone();
                                div()
                                    .id(SharedString::from(format!("comp-st-{st:?}")))
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(if active { p.card_selected } else { p.card })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .text_xs()
                                    .font_weight(if active {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if active { p.accent } else { p.text_secondary })
                                    .on_click(cx.listener(move |_, _, _w, cx| {
                                        pe.update(cx, |app, cx| {
                                            app.state.set_strategy(st);
                                            app.state.companion_rec_index = 0;
                                            cx.notify();
                                        });
                                        cx.notify();
                                    }))
                                    .child(short)
                            }),
                        ),
                )
                .child(match rec_opt {
                    Some(rec) => {
                        let char_avatar: Option<AnyElement> = char_icon.map(|path| {
                            div()
                                .p(px(4.))
                                .rounded(px(10.))
                                .bg(p.card_alt)
                                .child(
                                    img(path)
                                        .w(px(38.))
                                        .h(px(38.))
                                        .object_fit(ObjectFit::Contain),
                                )
                                .into_any_element()
                        });

                        let boss_avatar: Option<AnyElement> = boss_icon.map(|path| {
                            div()
                                .p(px(4.))
                                .rounded(px(10.))
                                .bg(p.card_alt)
                                .child(
                                    img(path)
                                        .w(px(38.))
                                        .h(px(38.))
                                        .object_fit(ObjectFit::Contain),
                                )
                                .into_any_element()
                        });

                        div()
                            .flex_1()
                            .p(px(12.))
                            .rounded(px(14.))
                            .bg(p.card)
                            .border_1()
                            .border_color(p.border)
                            .shadow(p.card_shadows())
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.))
                                    .when_some(char_avatar, |el, av| el.child(av))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(rec.title),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .gap(px(5.))
                                                    .child(pill(
                                                        &rec.character_name_zh,
                                                        p.info,
                                                        p.info_soft,
                                                    ))
                                                    .child(pill(
                                                        &rec.route_label_zh,
                                                        p.accent,
                                                        p.accent_soft,
                                                    )),
                                            ),
                                    )
                                    .when_some(boss_avatar, |el, av| el.child(av)),
                            )
                            .when(!rec.conditions.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.))
                                        .children(rec.conditions.into_iter().take(2).map(|cond| {
                                            div()
                                                .px(px(8.))
                                                .py(px(4.))
                                                .rounded(px(8.))
                                                .bg(p.warning_soft)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.warning)
                                                .child(cond)
                                        })),
                                )
                            })
                            .when(!item_icons.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(6.))
                                        .children(item_icons.into_iter().map(
                                            |(iid, name, icon)| {
                                                div()
                                                    .px(px(7.))
                                                    .py(px(3.))
                                                    .rounded(px(8.))
                                                    .bg(p.card_alt)
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(5.))
                                                    .when_some(icon, |row, path| {
                                                        row.child(
                                                            img(path)
                                                                .w(px(20.))
                                                                .h(px(20.))
                                                                .object_fit(ObjectFit::Contain),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(format!("{name} (C{iid})")),
                                                    )
                                            },
                                        )),
                                )
                            })
                            .into_any_element()
                    }
                    None => div()
                        .flex_1()
                        .p(px(16.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("当前策略暂无待推荐目标，请在主窗口载入存档或切换策略。")
                        .into_any_element(),
                })
            })
            .into_any_element()
            .tap(|_| {
                let _ = window;
            })
    }
}

trait TapExt: Sized {
    fn tap(self, f: impl FnOnce(&Self)) -> Self {
        f(&self);
        self
    }
}
impl<T> TapExt for T {}
