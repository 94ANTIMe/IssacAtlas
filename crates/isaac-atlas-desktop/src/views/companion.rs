//! 游戏内实时雷达 & 置顶伴侣覆盖层窗口（自动贴附 `isaac-ng.exe`、支持穿透 HUD 态与有线 DS5 / XInput 手柄交互态）。
//!
//! - 穿透 HUD 态：半透明贴附在游戏右上角，鼠标与手柄输入完全穿透不干扰游戏，实时展示楼层/角色缺标/车轮战与死寂倒计时/新点亮图鉴。
//! - 手柄交互态（先长按 R1 再按 L1，或键盘 Alt+I 呼出）：解除穿透并激活交互焦点（游戏因 PauseOnFocusLost=1 自动暂停），支持十字键/摇杆/L1/R1/✕/○ 完整操作，按 ○ 或再次组合键自动把焦点还给游戏！

use std::time::Duration;

use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{resolve_goal_chain, LiveRunState, RouteStrategy};

use crate::app_state::CompanionViewMode;
use crate::overlay::{
    configure_overlay_window, dock_overlay_window, find_isaac_window, restore_focus_to_isaac,
};
use crate::platform::COMPANION_WINDOW_TITLE;
use crate::style::Palette;
use crate::ui::{mark_short_zh, pill, AtlasApp};

pub struct CompanionWindowView {
    parent: WeakEntity<AtlasApp>,
}

impl CompanionWindowView {
    pub fn new(parent: WeakEntity<AtlasApp>, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            // 等待 Win32 窗口句柄创建完毕
            cx.background_executor()
                .timer(Duration::from_millis(140))
                .await;

            let mut last_interactive: Option<bool> = None;
            let mut last_click_through: Option<bool> = None;
            let mut last_game_rect: Option<(i32, i32, i32, i32)> = None;

            loop {
                let state_snap = this
                    .update(cx, |view, cx| {
                        let parent = view.parent.upgrade()?;
                        let app = parent.read(cx);
                        Some((
                            app.state.companion_topmost,
                            app.state.overlay_interactive,
                            app.state.prefs.overlay_click_through,
                            app.state.prefs.overlay_auto_attach,
                        ))
                    })
                    .ok()
                    .flatten();

                let Some((topmost, interactive, pref_click_through, auto_attach)) = state_snap
                else {
                    break;
                };

                let effective_click_through = !interactive && pref_click_through;
                let opacity = if interactive { 98 } else { 88 };

                if last_interactive != Some(interactive)
                    || last_click_through != Some(effective_click_through)
                {
                    configure_overlay_window(
                        COMPANION_WINDOW_TITLE,
                        effective_click_through,
                        opacity,
                        topmost,
                    );
                    last_interactive = Some(interactive);
                    last_click_through = Some(effective_click_through);
                    // 每次模式切换强制刷新贴附尺寸与焦点
                    last_game_rect = None;
                }

                // 自动追踪并贴附到《以撒的结合》客户区右上角
                if auto_attach {
                    let game_info = cx
                        .background_executor()
                        .spawn(async move { find_isaac_window() })
                        .await;
                    if let Some(g) = game_info {
                        if !g.is_minimized {
                            let rect_key = (g.x, g.y, g.width, g.height);
                            if last_game_rect != Some(rect_key) {
                                last_game_rect = Some(rect_key);
                                let ov_w = if interactive { 460 } else { 370 };
                                let ov_h = if interactive { 430 } else { 290 };
                                let target_x = (g.x + g.width - ov_w - 16).max(g.x + 8);
                                let target_y = g.y + 16;
                                dock_overlay_window(
                                    COMPANION_WINDOW_TITLE,
                                    target_x,
                                    target_y,
                                    ov_w,
                                    ov_h,
                                    interactive,
                                );
                            }
                        }
                    }
                }

                let ok = this.update(cx, |_, cx| cx.notify()).is_ok();
                if !ok {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(450))
                    .await;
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
            interactive,
            pref_click_through,
            gamepad_kind,
            r1_ready,
            mode,
            live,
            live_char_icon,
            live_missing_bosses,
            live_picked_items,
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
            game_hwnd,
        ) = {
            let app = parent_entity.read(cx);
            let p = Palette::new(app.state.theme);
            let strategy = app.state.prefs.preferred_strategy;
            let topmost = app.state.companion_topmost;
            let interactive = app.state.overlay_interactive;
            let pref_click_through = app.state.prefs.overlay_click_through;
            let gamepad_kind = app.state.gamepad_kind;
            let r1_ready = app.state.gamepad_r1_ready;
            let mode = app.state.companion_mode;
            let live = app.state.live_run.clone();
            let game_hwnd = app.state.last_game_window.map(|g| g.hwnd);

            let live_char_icon = live
                .character_id
                .and_then(|cid| app.state.char_icon_path_for(cid).cloned());
            let live_missing_bosses: Vec<(String, Option<std::path::PathBuf>)> = live
                .character_missing_hard_marks
                .iter()
                .take(6)
                .map(|mk| {
                    (
                        mark_short_zh(*mk).to_string(),
                        app.state.boss_icon_path_for(*mk).cloned(),
                    )
                })
                .collect();
            let live_picked_items: Vec<(u32, String, bool, Option<std::path::PathBuf>)> = live
                .picked_collectibles
                .iter()
                .rev()
                .take(6)
                .map(|&iid| {
                    let name = app
                        .state
                        .catalog
                        .items
                        .iter()
                        .find(|i| i.id == iid)
                        .map(|i| i.name_zh.clone())
                        .unwrap_or_else(|| format!("C{iid}"));
                    let is_new = live.newly_collected_in_run.contains(&iid);
                    (iid, name, is_new, app.state.icon_path_for(iid).cloned())
                })
                .collect();

            let pinned_goals = &app.state.prefs.pinned_goals;
            let pinned_count = pinned_goals.len();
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
                interactive,
                pref_click_through,
                gamepad_kind,
                r1_ready,
                mode,
                live,
                live_char_icon,
                live_missing_bosses,
                live_picked_items,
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
                game_hwnd,
            )
        };

        let parent_for_mode_radar = parent_entity.clone();
        let parent_for_mode_pin = parent_entity.clone();
        let parent_for_mode_route = parent_entity.clone();
        let parent_for_inter = parent_entity.clone();
        let parent_for_next = parent_entity.clone();
        let parent_for_close = parent_entity.clone();

        let (active_idx, active_total) = match mode {
            CompanionViewMode::LiveRadar => (0, 0),
            CompanionViewMode::PinnedGaps => (pinned_idx, pinned_count),
            CompanionViewMode::Routes => (rec_idx, rec_count),
        };

        div()
            .id("companion-root")
            .size_full()
            .bg(p.canvas)
            .text_color(p.text)
            .border_2()
            .border_color(if interactive {
                p.accent
            } else if r1_ready {
                p.warning
            } else {
                p.border_strong
            })
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            // 顶栏：3 模式（实时雷达 / 置顶缺口 / 路线推荐）+ 穿透交互切换 + 关闭
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                div()
                                    .id("comp-mode-radar")
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(if mode == CompanionViewMode::LiveRadar {
                                        p.accent
                                    } else {
                                        p.card
                                    })
                                    .border_1()
                                    .border_color(if mode == CompanionViewMode::LiveRadar {
                                        p.accent
                                    } else {
                                        p.border
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if mode == CompanionViewMode::LiveRadar {
                                        p.on_accent
                                    } else {
                                        p.text_secondary
                                    })
                                    .on_click(cx.listener(move |_, _, _w, cx| {
                                        parent_for_mode_radar.update(cx, |app, cx| {
                                            app.state.companion_mode = CompanionViewMode::LiveRadar;
                                            cx.notify();
                                        });
                                        cx.notify();
                                    }))
                                    .child("实时雷达"),
                            )
                            .child(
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
                                    .font_weight(FontWeight::SEMIBOLD)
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
                                    .child(format!("置顶({pinned_count})")),
                            )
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
                                    .child("路线"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.))
                            .when(active_total > 1, |el| {
                                el.child(
                                    div()
                                        .id("comp-next")
                                        .cursor_pointer()
                                        .px(px(7.))
                                        .py(px(3.))
                                        .rounded(px(999.))
                                        .bg(p.card)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(p.text)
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
                                        .child(format!("{}/{active_total} →", active_idx + 1)),
                                )
                            })
                            .child(
                                div()
                                    .id("comp-inter-toggle")
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(if interactive { p.success_soft } else { p.card })
                                    .border_1()
                                    .border_color(if interactive { p.success } else { p.border })
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if interactive { p.success } else { p.text_muted })
                                    .on_click(cx.listener(move |_, _, _w, cx| {
                                        let next = !interactive;
                                        parent_for_inter.update(cx, |app, cx| {
                                            app.state.overlay_interactive = next;
                                            cx.notify();
                                        });
                                        configure_overlay_window(
                                            COMPANION_WINDOW_TITLE,
                                            !next && pref_click_through,
                                            if next { 98 } else { 88 },
                                            topmost,
                                        );
                                        if !next {
                                            restore_focus_to_isaac(game_hwnd);
                                        }
                                        cx.notify();
                                    }))
                                    .child(if interactive { "交互中" } else { "穿透中" }),
                            )
                            .child(
                                div()
                                    .id("comp-close")
                                    .cursor_pointer()
                                    .px(px(6.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(p.card)
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .hover(|s| s.bg(p.danger_soft).text_color(p.danger))
                                    .on_click(move |_, w, cx| {
                                        let _ = parent_for_close.update(cx, |app, cx| {
                                            app.state.overlay_open = false;
                                            app.state.overlay_interactive = false;
                                            cx.notify();
                                        });
                                        restore_focus_to_isaac(game_hwnd);
                                        w.remove_window();
                                    })
                                    .child("✕"),
                            ),
                    ),
            )
            // 模式 0：局内实时雷达（纯只读 log.txt 追踪）
            .when(mode == CompanionViewMode::LiveRadar, |el| {
                let elapsed_str = LiveRunState::format_mm_ss(live.run_elapsed_secs);
                let br_left = LiveRunState::format_mm_ss(live.boss_rush_remaining_secs());
                let hush_left = LiveRunState::format_mm_ss(live.hush_remaining_secs());
                let has_picked = !live_picked_items.is_empty();

                el.child(
                    div()
                        .flex_1()
                        .p(px(11.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(if live.in_run { p.success } else { p.border })
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        // 头部：角色头像 + 楼层/房间 + 种子
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(9.))
                                .when_some(live_char_icon, |row, cp| {
                                    row.child(
                                        div()
                                            .p(px(3.))
                                            .rounded(px(10.))
                                            .bg(p.card_alt)
                                            .child(
                                                img(cp)
                                                    .w(px(38.))
                                                    .h(px(38.))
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
                                        .gap(px(3.))
                                        .child(
                                            div()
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
                                                        .child(
                                                            live.character_name_zh
                                                                .clone()
                                                                .unwrap_or_else(|| {
                                                                    if live.in_run {
                                                                        "本局进行中".into()
                                                                    } else {
                                                                        "等待《忏悔+》开局...".into()
                                                                    }
                                                                }),
                                                        ),
                                                )
                                                .child(pill(
                                                    if live.in_run { "实时监测" } else { "待命" },
                                                    if live.in_run { p.success } else { p.text_muted },
                                                    if live.in_run {
                                                        p.success_soft
                                                    } else {
                                                        p.neutral_soft
                                                    },
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(5.))
                                                .when(!live.floor_name_zh.is_empty(), |r| {
                                                    r.child(pill(&live.floor_name_zh, p.info, p.info_soft))
                                                })
                                                .when(!live.room_type_zh.is_empty(), |r| {
                                                    r.child(pill(
                                                        &live.room_type_zh,
                                                        p.accent,
                                                        p.accent_soft,
                                                    ))
                                                })
                                                .when_some(live.seed.clone(), |r, s| {
                                                    r.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(p.text_muted)
                                                            .child(format!("种子 {s}")),
                                                    )
                                                }),
                                        ),
                                ),
                        )
                        // 局内计时与限时红标倒计时（车轮战 20:00 / 死寂 30:00）
                        .when(live.in_run, |box_el| {
                            box_el.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(5.))
                                    .child(pill(
                                        &format!("已用 {elapsed_str}"),
                                        p.text_secondary,
                                        p.card_alt,
                                    ))
                                    .when(live.needs_boss_rush, |r| {
                                        let ok = live.boss_rush_remaining_secs() > 0;
                                        r.child(pill(
                                            &if ok {
                                                format!("车轮战剩 {br_left}")
                                            } else {
                                                "车轮战已超时".into()
                                            },
                                            if ok { p.warning } else { p.text_muted },
                                            if ok { p.warning_soft } else { p.neutral_soft },
                                        ))
                                    })
                                    .when(live.needs_hush, |r| {
                                        let ok = live.hush_remaining_secs() > 0;
                                        r.child(pill(
                                            &if ok {
                                                format!("死寂剩 {hush_left}")
                                            } else {
                                                "死寂已超时".into()
                                            },
                                            if ok { p.danger } else { p.text_muted },
                                            if ok { p.danger_soft } else { p.neutral_soft },
                                        ))
                                    }),
                            )
                        })
                        // 当前角色仍缺的困难红标条
                        .when(!live_missing_bosses.is_empty(), |box_el| {
                            box_el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.danger)
                                            .child(format!(
                                                "本角色尚缺 {} 项红标：",
                                                live.character_missing_hard_marks.len()
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .gap(px(4.))
                                            .children(live_missing_bosses.into_iter().map(
                                                |(lbl, img_opt)| {
                                                    div()
                                                        .px(px(6.))
                                                        .py(px(2.))
                                                        .rounded(px(7.))
                                                        .bg(p.danger_soft)
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(4.))
                                                        .when_some(img_opt, |r, bp| {
                                                            r.child(
                                                                img(bp)
                                                                    .w(px(15.))
                                                                    .h(px(15.))
                                                                    .object_fit(ObjectFit::Contain),
                                                            )
                                                        })
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(p.danger)
                                                                .child(lbl),
                                                        )
                                                },
                                            )),
                                    ),
                            )
                        })
                        // 本局近期拾取道具（✨ 图鉴首亮高亮！）
                        .when(!live_picked_items.is_empty(), |box_el| {
                            box_el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "本局近期拾取（共 {} 件{}）：",
                                                live.picked_collectibles.len(),
                                                if !live.newly_collected_in_run.is_empty() {
                                                    format!(
                                                        " · ✨ {} 件首次点亮图鉴",
                                                        live.newly_collected_in_run.len()
                                                    )
                                                } else {
                                                    String::new()
                                                }
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .gap(px(5.))
                                            .children(live_picked_items.into_iter().map(
                                                |(_iid, name, is_new, icon)| {
                                                    div()
                                                        .px(px(6.))
                                                        .py(px(3.))
                                                        .rounded(px(8.))
                                                        .bg(if is_new {
                                                            p.warning_soft
                                                        } else {
                                                            p.card_alt
                                                        })
                                                        .border_1()
                                                        .border_color(if is_new {
                                                            p.warning
                                                        } else {
                                                            p.border
                                                        })
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(4.))
                                                        .when_some(icon, |r, ip| {
                                                            r.child(
                                                                img(ip)
                                                                    .w(px(18.))
                                                                    .h(px(18.))
                                                                    .object_fit(ObjectFit::Contain),
                                                            )
                                                        })
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(if is_new {
                                                                    FontWeight::BOLD
                                                                } else {
                                                                    FontWeight::NORMAL
                                                                })
                                                                .text_color(if is_new {
                                                                    p.warning
                                                                } else {
                                                                    p.text
                                                                })
                                                                .child(if is_new {
                                                                    format!("✨ {name}")
                                                                } else {
                                                                    name
                                                                }),
                                                        )
                                                },
                                            )),
                                    ),
                            )
                        })
                        .when(!live.in_run && !has_picked, |box_el| {
                            box_el.child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("开局后自动读取 log.txt 实时追踪角色缺标、车轮战/死寂倒计时与图鉴首亮道具（零 Mod、不影响联机与成就）。"),
                            )
                        }),
                )
            })
            // 模式 1：置顶目标缺口
            .when(mode == CompanionViewMode::PinnedGaps, |el| {
                let pe_unpin = parent_entity.clone();
                el.child(match pinned_plan_opt {
                    Some(plan) => {
                        let unpin_g = plan.goal.clone();
                        let remaining_steps: Vec<_> =
                            plan.steps.into_iter().filter(|s| !s.completed).take(4).collect();
                        div()
                            .flex_1()
                            .p(px(11.))
                            .rounded(px(14.))
                            .bg(p.card)
                            .border_1()
                            .border_color(if plan.is_fully_done { p.success } else { p.accent })
                            .shadow(p.card_shadows())
                            .flex()
                            .flex_col()
                            .gap(px(7.))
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
                                                                .w(px(32.))
                                                                .h(px(32.))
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
                            .when(!pinned_boss_icons.is_empty(), |box_el| {
                                box_el.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(4.))
                                        .children(pinned_boss_icons.into_iter().map(
                                            |(lbl, img_opt)| {
                                                div()
                                                    .px(px(6.))
                                                    .py(px(2.))
                                                    .rounded(px(7.))
                                                    .bg(p.danger_soft)
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(4.))
                                                    .when_some(img_opt, |r, bp| {
                                                        r.child(
                                                            img(bp)
                                                                .w(px(15.))
                                                                .h(px(15.))
                                                                .object_fit(ObjectFit::Contain),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(p.danger)
                                                            .child(lbl),
                                                    )
                                            },
                                        )),
                                )
                            })
                            .child(if remaining_steps.is_empty() {
                                div()
                                    .px(px(9.))
                                    .py(px(7.))
                                    .rounded(px(8.))
                                    .bg(p.success_soft)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.success)
                                    .child("该置顶目标已全部达成！")
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .children(remaining_steps.into_iter().map(|st| {
                                        div()
                                            .px(px(8.))
                                            .py(px(4.))
                                            .rounded(px(8.))
                                            .bg(p.card_alt)
                                            .text_xs()
                                            .text_color(p.text)
                                            .truncate()
                                            .child(format!("⬜ {}", st.title_zh))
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
            // 模式 2：路线推荐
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
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(999.))
                                    .bg(if active { p.card_selected } else { p.card })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .text_xs()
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
                    Some(rec) => div()
                        .flex_1()
                        .p(px(11.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap(px(7.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.))
                                .when_some(char_icon, |r, path| {
                                    r.child(
                                        img(path)
                                            .w(px(34.))
                                            .h(px(34.))
                                            .object_fit(ObjectFit::Contain),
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
                                                .child(rec.title),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .gap(px(4.))
                                                .child(pill(&rec.character_name_zh, p.info, p.info_soft))
                                                .child(pill(&rec.route_label_zh, p.accent, p.accent_soft)),
                                        ),
                                )
                                .when_some(boss_icon, |r, path| {
                                    r.child(
                                        img(path)
                                            .w(px(34.))
                                            .h(px(34.))
                                            .object_fit(ObjectFit::Contain),
                                    )
                                }),
                        )
                        .when(!item_icons.is_empty(), |box_el| {
                            box_el.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(5.))
                                    .children(item_icons.into_iter().map(|(iid, name, icon)| {
                                        div()
                                            .px(px(6.))
                                            .py(px(2.))
                                            .rounded(px(7.))
                                            .bg(p.card_alt)
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(4.))
                                            .when_some(icon, |r, path| {
                                                r.child(
                                                    img(path)
                                                        .w(px(18.))
                                                        .h(px(18.))
                                                        .object_fit(ObjectFit::Contain),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text)
                                                    .child(format!("{name} (C{iid})")),
                                            )
                                    })),
                            )
                        })
                        .into_any_element(),
                    None => div()
                        .flex_1()
                        .p(px(14.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("当前策略暂无待推荐目标。")
                        .into_any_element(),
                })
            })
            // 底部 DS5 / XInput 手柄按键提示条
            .child(
                div()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(9.))
                    .bg(if r1_ready {
                        p.warning_soft
                    } else if interactive {
                        p.accent_soft
                    } else {
                        p.card_alt
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if r1_ready {
                                p.warning
                            } else if interactive {
                                p.accent
                            } else {
                                p.text_muted
                            })
                            .truncate()
                            .child(if r1_ready {
                                "已长按 R1 · 再按 L1 立即切换覆层！"
                            } else if interactive {
                                "手柄交互：[L1/R1]切页 [←/→]切条 [○]退回游戏"
                            } else {
                                "DS5：[先长按 R1 再按 L1] 或 [Alt+I] 呼出操控"
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if gamepad_kind.is_some() {
                                p.success
                            } else {
                                p.text_muted
                            })
                            .child(
                                gamepad_kind
                                    .map(|k| k.label_zh())
                                    .unwrap_or("待插 DS5/手柄"),
                            ),
                    ),
            )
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
