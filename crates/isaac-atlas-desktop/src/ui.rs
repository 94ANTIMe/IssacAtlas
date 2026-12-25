//! IsaacAtlas 完整可交互 GPUI Kit 桌面界面。

use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{
    collect_mod_saved_runs, evaluate_update_check, extract_lua_run_records_from_log,
    inspect_mod_environment, install_or_update_hud_mod, parse_update_manifest_json,
    sync_save_snapshot_to_mod, uninstall_hud_mod, EffectTag, GoalRef, ItemState, MarkCompletion,
    MarkKind, RouteStrategy, SaveSource, APP_VERSION, DEFAULT_GITHUB_RELEASE_API_URL,
    HUD_MOD_FOLDER_NAME,
};

use crate::app_state::{
    AchViewMode, AchievementFilter, ActiveTab, AtlasDesktopState, CharacterFilter, CollectedFilter,
    DisplayItem, ItemsViewMode, NavLayout, PlannerViewMode, QualityFilter,
};
use crate::game_lore::{boss_intro_zh, character_intro_zh};
use crate::gamepad::{GamepadAction, GamepadService};
use crate::motion;
use crate::platform::{
    bundled_mod_source_dir, is_isaac_process_running, launch_cold_update_apply,
    launch_cold_update_rollback, open_external, pick_dat_file_via_powershell,
    pick_file_with_filter_via_powershell, run_app_check_script, run_update_script,
    save_dat_file_via_powershell, save_png_file_via_powershell,
};
use crate::recap_card::{build_recap_card_payload, render_recap_card_png};
use crate::run_summary_card::render_run_summary_card_png;
use crate::style::{AppTheme, Palette};
use crate::theme_art::{self, ThemeArtworkBundle};

pub struct AtlasApp {
    pub(crate) state: AtlasDesktopState,
    app_icon: std::sync::Arc<Image>,
    theme_art: ThemeArtworkBundle,
    gamepad: GamepadService,
    search_input: Entity<InputState>,
    ach_search_input: Entity<InputState>,
    pub(crate) editor_search_input: Entity<InputState>,
    pub(crate) unlockable_search_input: Entity<InputState>,
    pub(crate) goal_search_input: Entity<InputState>,
    pub(crate) run_search_input: Entity<InputState>,
    content_scroll: ScrollHandle,
    sidebar_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl AtlasApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AtlasDesktopState::bootstrap();
        let app_icon = std::sync::Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../assets/app_icon.png").to_vec(),
        ));
        let theme_art = ThemeArtworkBundle::load_with_icon_cache(&state.icon_cache_raw);
        let gamepad = GamepadService::start();
        gamepad.set_enabled(state.prefs.gamepad_enabled);
        gamepad.set_window_focused(window.is_window_active());
        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("搜索道具名 / 效果关键词（如：能复活的道具、加射速的被动、解锁后能进隐藏房）...")
        });
        let ach_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("搜索成就名称 / 编号 / 解锁条件...")
        });
        let editor_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("搜索要修改的成就 / 道具名称或编号...")
        });
        let unlockable_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("搜索饰品 / 胶囊 / 塔罗牌 / 符文 / 魂石 / 掉落物名称或效果...")
        });
        let goal_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("反查任意道具 / 掉落物 / 角色 / 挑战 / 成就（如：神性、堕化以撒、里游魂、金胶囊）...")
        });
        let run_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("搜索种子 / 角色 / 道具 / 楼层或击杀 Boss...")
        });
        let sub_items = cx.subscribe_in(
            &search_input,
            window,
            |this: &mut Self, state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = state.read(cx).value().to_string();
                    this.state.search_query = text;
                    this.state.page_index = 0;
                    cx.notify();
                }
            },
        );
        let sub_ach = cx.subscribe_in(
            &ach_search_input,
            window,
            |this: &mut Self, state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = state.read(cx).value().to_string();
                    this.state.ach_search_query = text;
                    this.state.ach_page_index = 0;
                    cx.notify();
                }
            },
        );
        let sub_editor = cx.subscribe_in(
            &editor_search_input,
            window,
            |this: &mut Self, state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = state.read(cx).value().to_string();
                    this.state.editor_search_query = text;
                    this.state.editor_item_page = 0;
                    this.state.editor_ach_page = 0;
                    cx.notify();
                }
            },
        );
        let sub_unlockable = cx.subscribe_in(
            &unlockable_search_input,
            window,
            |this: &mut Self, state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = state.read(cx).value().to_string();
                    this.state.unlockable_search_query = text;
                    this.state.unlockable_page_index = 0;
                    cx.notify();
                }
            },
        );
        let sub_goal = cx.subscribe_in(
            &goal_search_input,
            window,
            |this: &mut Self, state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = state.read(cx).value().to_string();
                    this.state.goal_search_query = text;
                    cx.notify();
                }
            },
        );
        let sub_run = cx.subscribe_in(
            &run_search_input,
            window,
            |this: &mut Self, state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = state.read(cx).value().to_string();
                    this.state.run_search_query = text;
                    cx.notify();
                }
            },
        );
        let app = Self {
            state,
            app_icon,
            theme_art,
            gamepad: gamepad.clone(),
            search_input,
            ach_search_input,
            editor_search_input,
            unlockable_search_input,
            goal_search_input,
            run_search_input,
            content_scroll: ScrollHandle::new(),
            sidebar_scroll: ScrollHandle::new(),
            _subscriptions: vec![
                sub_items,
                sub_ach,
                sub_editor,
                sub_unlockable,
                sub_goal,
                sub_run,
            ],
        };

        // 1. 聚焦门控低开销手柄监听协程：仅当主窗口聚焦且确实有待处理按键或手柄插拔变化时才唤醒 UI（平时零锁竞争、零 notify）
        cx.spawn(async move |this, cx| {
            let mut last_kind = None;
            loop {
                let sleep_ms = if gamepad.is_window_focused() && gamepad.connected_kind().is_some()
                {
                    45
                } else {
                    250
                };
                cx.background_executor()
                    .timer(Duration::from_millis(sleep_ms))
                    .await;

                let kind = gamepad.connected_kind();
                let has_events = gamepad.has_pending_events();
                if kind == last_kind && !has_events {
                    continue;
                }
                last_kind = kind;
                let actions = if has_events {
                    gamepad.drain_actions()
                } else {
                    Vec::new()
                };

                let ok = this
                    .update(cx, |view, cx| {
                        let mut need_notify = false;
                        if view.state.gamepad_kind != kind {
                            view.state.gamepad_kind = kind;
                            need_notify = true;
                        }
                        if view.state.prefs.gamepad_enabled && !actions.is_empty() {
                            for act in actions {
                                view.handle_gamepad_action(act, cx);
                                need_notify = true;
                            }
                        }
                        if need_notify {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        // 2. 纯后台零空闲 I/O 监听协程（每 3 秒执行一次）：
        //    - 空闲周期仅做轻量 metadata 签名比对（零文件读取、零 JSON 解析、零 reg.exe）；
        //    - 仅当 log.txt 或 Mod save*.dat 签名真实变化时，才在后台线程池执行读取与解析。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(3)).await;

                // 阶段 A：轻量取出只读元数据快照参数（无大对象克隆、无磁盘 I/O）
                let params = this
                    .update(cx, |view, _| {
                        (
                            view.state.mod_env.game_dir.clone(),
                            view.state.radar_tracker.log_path.clone(),
                            view.state.active_save_path.clone(),
                            view.state.watched_mtime,
                            view.state.watched_len,
                            view.state.watched_log_mtime,
                            view.state.watched_mod_runs_sig,
                            view.state.prefs.auto_watch_save,
                            view.state.prefs.auto_hot_reload_catalog,
                            view.state.watched_catalog_mtime,
                        )
                    })
                    .ok();
                let Some((
                    game_dir_opt,
                    log_path_opt,
                    save_path_opt,
                    watched_mtime,
                    watched_len,
                    watched_log_mtime,
                    watched_mod_runs_sig,
                    auto_watch_save,
                    auto_hot_reload,
                    watched_cat_mtime,
                )) = params
                else {
                    break;
                };

                // 后台轻量探测：Win32 Toolhelp32 + 文件 metadata 签名比对（空闲时零文件读取）
                let game_dir_probe = game_dir_opt.clone();
                let log_path_probe = log_path_opt.clone();
                let (running, save_dirty, cat_dirty, new_log_sig, new_mod_runs_sig) = cx
                    .background_executor()
                    .spawn(async move {
                        let run = is_isaac_process_running();
                        let s_dirty = if auto_watch_save {
                            save_path_opt.as_ref().is_some_and(|p| {
                                std::fs::metadata(p).ok().is_some_and(|m| {
                                    m.modified().ok() != watched_mtime
                                        || Some(m.len()) != watched_len
                                })
                            })
                        } else {
                            false
                        };
                        let c_dirty = if auto_hot_reload {
                            std::fs::metadata(crate::platform::synced_catalog_path())
                                .ok()
                                .and_then(|m| m.modified().ok())
                                .is_some_and(|mt| Some(mt) != watched_cat_mtime)
                        } else {
                            false
                        };
                        let log_sig = log_path_probe.as_ref().and_then(|lp| {
                            let meta = std::fs::metadata(lp).ok()?;
                            let mt = meta.modified().ok()?;
                            Some((mt, meta.len()))
                        });
                        let mod_sig = game_dir_probe
                            .as_deref()
                            .map(compute_mod_runs_signature)
                            .unwrap_or(0);
                        (run, s_dirty, c_dirty, log_sig, mod_sig)
                    })
                    .await;

                let log_dirty = new_log_sig.is_some() && new_log_sig != watched_log_mtime;
                let mod_runs_dirty =
                    new_mod_runs_sig != 0 && new_mod_runs_sig != watched_mod_runs_sig;

                // 阶段 B：仅当 log.txt 或 save*.dat 真实发生变动时，才在后台线程池解析战史（绝不阻塞 UI 线程）
                let incoming_runs = if log_dirty || mod_runs_dirty {
                    let ctx_snap = this
                        .update(cx, |view, _| {
                            (view.state.catalog.clone(), view.state.report.clone())
                        })
                        .ok();
                    let Some((catalog_snap, report_snap)) = ctx_snap else {
                        break;
                    };
                    let gd_bg = game_dir_opt.clone();
                    let lp_bg = log_path_opt.clone();
                    cx.background_executor()
                        .spawn(async move {
                            let mut incoming = Vec::new();
                            if mod_runs_dirty {
                                if let Some(gd) = gd_bg.as_deref() {
                                    incoming.extend(collect_mod_saved_runs(
                                        gd,
                                        &catalog_snap,
                                        report_snap.as_ref(),
                                    ));
                                }
                            }
                            if log_dirty {
                                if let Some(lp) = lp_bg.as_deref() {
                                    if let Some(tail) = read_file_tail_utf8(lp, 256 * 1024) {
                                        incoming.extend(extract_lua_run_records_from_log(
                                            &tail,
                                            &catalog_snap,
                                            report_snap.as_ref(),
                                        ));
                                    }
                                }
                            }
                            incoming
                        })
                        .await
                } else {
                    Vec::new()
                };

                let ok = this
                    .update(cx, |view, cx| {
                        let mut changed = false;
                        if view.state.isaac_running != running {
                            view.state.isaac_running = running;
                            changed = true;
                        }
                        if new_log_sig != view.state.watched_log_mtime {
                            view.state.watched_log_mtime = new_log_sig;
                        }
                        if new_mod_runs_sig != view.state.watched_mod_runs_sig {
                            view.state.watched_mod_runs_sig = new_mod_runs_sig;
                        }
                        if save_dirty && view.state.poll_watched_save_change() {
                            changed = true;
                        }
                        if cat_dirty && view.state.poll_hot_catalog_change() {
                            changed = true;
                        }
                        if !incoming_runs.is_empty()
                            && view.state.apply_incoming_run_records(incoming_runs) > 0
                        {
                            changed = true;
                        }
                        if changed {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        app
    }

    pub fn can_close(&mut self, _cx: &mut Context<Self>) -> bool {
        true
    }

    fn clear_search_and_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.reset_item_filters();
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub(crate) fn open_file_picker(&mut self, cx: &mut Context<Self>) {
        self.state.status_message = "正在打开 Windows 文件选择器...".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { pick_dat_file_via_powershell() })
                .await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(Some(path)) => {
                        // 手动导入按外部独立分析处理，不覆盖本机账号记忆
                        view.state
                            .load_save_file(&path, SaveSource::ExternalImported, None, None);
                        view.state.active_tab = ActiveTab::Overview;
                    }
                    Ok(None) => {
                        view.state.status_message = "已取消文件选择。".into();
                    }
                    Err(msg) => {
                        view.state.last_error = Some(msg.clone());
                        view.state.status_message = msg;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_compare_file_picker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { pick_dat_file_via_powershell() })
                .await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(Some(path)) => {
                        let label = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("好友存档.dat")
                            .to_string();
                        view.state.load_compare_save(&path, label);
                    }
                    Ok(None) => {}
                    Err(msg) => {
                        view.state.editor_feedback = Some((false, msg));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_save_as_picker(&mut self, cx: &mut Context<Self>) {
        let default_name = self
            .state
            .active_save_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("rep+persistentgamedata2.dat")
            .to_string();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { save_dat_file_via_powershell(&default_name) })
                .await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(Some(target)) => {
                        let is_same = view.state.active_save_path.as_deref() == Some(target.as_path());
                        view.state.commit_editor_patch_to_path(
                            &target,
                            is_same,
                            "快捷修改器另存为副本前的自动备份",
                        );
                    }
                    Ok(None) => {}
                    Err(msg) => {
                        view.state.editor_feedback = Some((false, msg));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 处理桌面主窗口聚焦时的有线 DS5 / XInput 手柄导航指令。
    fn handle_gamepad_action(&mut self, action: GamepadAction, cx: &mut Context<Self>) {
        match action {
            GamepadAction::PrevTab => {
                let idx = ActiveTab::ALL
                    .iter()
                    .position(|t| *t == self.state.active_tab)
                    .unwrap_or(0);
                let prev = (idx + ActiveTab::ALL.len() - 1) % ActiveTab::ALL.len();
                self.state.active_tab = ActiveTab::ALL[prev];
                self.state.bump_motion();
            }
            GamepadAction::NextTab => {
                let idx = ActiveTab::ALL
                    .iter()
                    .position(|t| *t == self.state.active_tab)
                    .unwrap_or(0);
                let next = (idx + 1) % ActiveTab::ALL.len();
                self.state.active_tab = ActiveTab::ALL[next];
                self.state.bump_motion();
            }
            GamepadAction::Left => match self.state.active_tab {
                ActiveTab::Items => {
                    self.state.page_index = self.state.page_index.saturating_sub(1);
                }
                ActiveTab::Achievements => {
                    self.state.ach_page_index = self.state.ach_page_index.saturating_sub(1);
                }
                _ => {}
            },
            GamepadAction::Right => match self.state.active_tab {
                ActiveTab::Items => {
                    self.state.page_index = self.state.page_index.saturating_add(1);
                }
                ActiveTab::Achievements => {
                    self.state.ach_page_index = self.state.ach_page_index.saturating_add(1);
                }
                _ => {}
            },
            GamepadAction::Back => {
                if self.state.selected_item_id.is_some() {
                    self.state.selected_item_id = None;
                } else if self.state.show_timeline_modal {
                    self.state.show_timeline_modal = false;
                } else if self.state.show_save_popover {
                    self.state.show_save_popover = false;
                }
            }
            GamepadAction::ActionY => {
                self.apply_theme_with_toast(self.state.theme.next(), cx);
            }
            _ => {}
        }
    }

    pub(crate) fn schedule_toast_autohide(&self, seq: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(4500))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.state.toast_seq == seq && view.state.global_toast.is_some() {
                    view.state.dismiss_toast();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn show_toast(
        &mut self,
        ok: bool,
        msg: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        self.state.push_toast(ok, msg);
        let seq = self.state.toast_seq;
        self.schedule_toast_autohide(seq, cx);
    }

    fn apply_theme_with_toast(&mut self, theme: AppTheme, cx: &mut Context<Self>) {
        if self.state.theme == theme {
            return;
        }
        self.state.set_theme(theme);
        let seq = self.state.toast_seq;
        self.schedule_toast_autohide(seq, cx);
    }

    fn apply_nav_layout_with_toast(&mut self, layout: NavLayout, cx: &mut Context<Self>) {
        if self.state.nav_layout == layout {
            return;
        }
        self.state.set_nav_layout(layout);
        let seq = self.state.toast_seq;
        self.schedule_toast_autohide(seq, cx);
    }

    pub(crate) fn trigger_mod_install_or_update(&mut self, cx: &mut Context<Self>) {
        if self.state.mod_busy_action.is_some() {
            return;
        }
        let is_update = self.state.mod_env.mod_installed;
        self.state.mod_busy_action = Some(if is_update {
            "正在更新游戏内原生 HUD 模组...".into()
        } else {
            "正在安装游戏内原生 HUD 模组...".into()
        });
        cx.notify();

        let report_opt = self.state.report.clone();
        let catalog = self.state.catalog.clone();
        let pinned = self.state.pinned_goal_labels_for_mod();

        cx.spawn(async move |this, cx| {
            let (new_env, result) = cx
                .background_executor()
                .spawn(async move {
                    let src = bundled_mod_source_dir();
                    let env0 = inspect_mod_environment(src.as_deref());
                    let Some(src_dir) = src else {
                        return (
                            env0,
                            Err("未找到随包内置的 mods/isaac_atlas_hud 模组源码目录。".to_string()),
                        );
                    };
                    let Some(game_dir) = env0.game_dir.clone() else {
                        return (
                            env0,
                            Err("未自动探测到 Steam《以撒的结合》安装目录，请先启动一次游戏后再试。"
                                .to_string()),
                        );
                    };
                    match install_or_update_hud_mod(&src_dir, &game_dir) {
                        Ok(dst) => {
                            if let Some(rep) = report_opt.as_ref() {
                                let _ = sync_save_snapshot_to_mod(&game_dir, rep, &catalog, &pinned);
                            }
                            let env1 = inspect_mod_environment(Some(&src_dir));
                            let ver = env1
                                .mod_installed_version
                                .as_deref()
                                .unwrap_or("0.5.0")
                                .to_string();
                            let mcm_tip = if env1.mcm_installed {
                                "已检测到前置 MCM (2494192799)，进游戏按 L 键即可调整 HUD。"
                            } else {
                                "提示：推荐订阅前置 MCM (2494192799) 以便在游戏内自由调整 HUD。"
                            };
                            let ok_msg = format!(
                                "已安装/更新原生 HUD 模组 v{ver} 至 {}。{mcm_tip}",
                                dst.display()
                            );
                            (env1, Ok(ok_msg))
                        }
                        Err(e) => (env0, Err(format!("安装原生 HUD 模组失败：{e}"))),
                    }
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.state.mod_busy_action = None;
                view.state.mod_env = new_env;
                match result {
                    Ok(msg) => {
                        view.state.status_message = msg.clone();
                        view.state.mod_action_feedback = Some((true, msg.clone()));
                        view.show_toast(true, msg, cx);
                    }
                    Err(err) => {
                        view.state.mod_action_feedback = Some((false, err.clone()));
                        view.show_toast(false, err, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_mod_sync(&mut self, cx: &mut Context<Self>) {
        if self.state.mod_busy_action.is_some() {
            return;
        }
        let Some(report) = self.state.report.clone() else {
            let msg = "请先加载一份本机存档再同步缺口。".to_string();
            self.state.mod_action_feedback = Some((false, msg.clone()));
            self.show_toast(false, msg, cx);
            cx.notify();
            return;
        };
        self.state.mod_busy_action = Some("正在同步当前存档缺口至游戏内原生 HUD...".into());
        cx.notify();

        let catalog = self.state.catalog.clone();
        let pinned = self.state.pinned_goal_labels_for_mod();
        let pinned_len = pinned.len();

        cx.spawn(async move |this, cx| {
            let (new_env, result) = cx
                .background_executor()
                .spawn(async move {
                    let src = bundled_mod_source_dir();
                    let env0 = inspect_mod_environment(src.as_deref());
                    let Some(game_dir) = env0.game_dir.clone() else {
                        return (env0, Err("未探测到游戏安装目录。".to_string()));
                    };
                    if !env0.mod_installed {
                        return (
                            env0,
                            Err("请先点击「一键安装原生 HUD 模组」。".to_string()),
                        );
                    }
                    match sync_save_snapshot_to_mod(&game_dir, &report, &catalog, &pinned) {
                        Ok(_) => {
                            let env1 = inspect_mod_environment(src.as_deref());
                            (
                                env1,
                                Ok(format!(
                                    "已将当前存档缺失红标、已收集图鉴与 {pinned_len} 个置顶目标同步至游戏内原生 HUD。"
                                )),
                            )
                        }
                        Err(e) => (env0, Err(format!("同步存档缺口失败：{e}"))),
                    }
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.state.mod_busy_action = None;
                view.state.mod_env = new_env;
                match result {
                    Ok(msg) => {
                        view.state.status_message = msg.clone();
                        view.state.mod_action_feedback = Some((true, msg.clone()));
                        view.show_toast(true, msg, cx);
                    }
                    Err(err) => {
                        view.state.mod_action_feedback = Some((false, err.clone()));
                        view.show_toast(false, err, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_mod_import_runs(&mut self, cx: &mut Context<Self>) {
        if self.state.mod_busy_action.is_some() {
            return;
        }
        self.state.mod_busy_action = Some("正在扫描 Mod 存档与游戏日志导入战史...".into());
        cx.notify();

        let game_dir_opt = self.state.mod_env.game_dir.clone();
        let log_path_opt = self.state.radar_tracker.log_path.clone();
        let catalog = self.state.catalog.clone();
        let report_opt = self.state.report.clone();

        cx.spawn(async move |this, cx| {
            let incoming = cx
                .background_executor()
                .spawn(async move {
                    let mut out = Vec::new();
                    if let Some(gd) = game_dir_opt.as_deref() {
                        out.extend(collect_mod_saved_runs(gd, &catalog, report_opt.as_ref()));
                    }
                    if let Some(lp) = log_path_opt.as_deref() {
                        if let Some(tail) = read_file_tail_utf8(lp, 512 * 1024) {
                            out.extend(extract_lua_run_records_from_log(
                                &tail,
                                &catalog,
                                report_opt.as_ref(),
                            ));
                        }
                    }
                    out
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.state.mod_busy_action = None;
                let added = view.state.apply_incoming_run_records(incoming);
                let msg = if added == 0 {
                    format!(
                        "扫描完成：当前战史库共 {} 局，暂无新增待导入对局。",
                        view.state.run_history.len()
                    )
                } else {
                    format!("成功导入 {added} 局完整战史，请前往「06 对局战史」查看总结表。")
                };
                view.state.status_message = msg.clone();
                view.state.mod_action_feedback = Some((true, msg.clone()));
                view.show_toast(true, msg, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_mod_uninstall(&mut self, cx: &mut Context<Self>) {
        if self.state.mod_busy_action.is_some() {
            return;
        }
        self.state.mod_busy_action = Some("正在安全卸载原生 HUD 模组...".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (new_env, result) = cx
                .background_executor()
                .spawn(async move {
                    let src = bundled_mod_source_dir();
                    let env0 = inspect_mod_environment(src.as_deref());
                    let Some(game_dir) = env0.game_dir.clone() else {
                        return (env0, Err("未探测到游戏安装目录。".to_string()));
                    };
                    match uninstall_hud_mod(&game_dir) {
                        Ok(()) => {
                            let env1 = inspect_mod_environment(src.as_deref());
                            (
                                env1,
                                Ok("已卸载 IsaacAtlas 原生 HUD 模组（不会影响其他 Mod 与历史战史数据）。"
                                    .to_string()),
                            )
                        }
                        Err(e) => (env0, Err(format!("卸载失败：{e}"))),
                    }
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.state.mod_busy_action = None;
                view.state.mod_env = new_env;
                match result {
                    Ok(msg) => {
                        view.state.status_message = msg.clone();
                        view.state.mod_action_feedback = Some((true, msg.clone()));
                        view.show_toast(true, msg, cx);
                    }
                    Err(err) => {
                        view.state.mod_action_feedback = Some((false, err.clone()));
                        view.show_toast(false, err, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_export_run_summary_png(&mut self, cx: &mut Context<Self>) {
        if self.state.run_export_busy {
            return;
        }
        let Some((input, out_path)) = self.state.build_selected_run_summary_card_input() else {
            let msg = "暂无可导出的对局战史记录。".to_string();
            self.state.run_export_status = Some((false, msg.clone(), None));
            self.show_toast(false, msg, cx);
            cx.notify();
            return;
        };
        self.state.run_export_busy = true;
        self.state.run_export_status = Some((
            true,
            "正在后台渲染高清对局总结长图 PNG，请稍候...".into(),
            None,
        ));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { render_run_summary_card_png(&input, &out_path) })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.state.run_export_busy = false;
                match res {
                    Ok(saved) => {
                        let msg = format!("已导出对局总结长图 PNG：{}", saved.display());
                        view.state.status_message = msg.clone();
                        view.state.run_export_status = Some((true, msg.clone(), Some(saved)));
                        view.show_toast(true, msg, cx);
                    }
                    Err(e) => {
                        let msg = format!("导出对局总结图失败：{e}");
                        view.state.run_export_status = Some((false, msg.clone(), None));
                        view.show_toast(false, msg, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_update_script(&mut self, action: &'static str, cx: &mut Context<Self>) {
        if self.state.running_update.is_some() {
            return;
        }
        self.state.running_update = Some(action.to_string());
        self.state.status_message = if action == "catalog" {
            "正在后台运行 update.ps1 catalog 更新公开资料库...".into()
        } else {
            "正在后台运行 update.ps1 icons 补全缺失图标...".into()
        };
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { run_update_script(action) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.state.apply_update_outcome(outcome);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_hot_catalog_picker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    pick_file_with_filter_via_powershell(
                        "选择热更新资料库 JSON 文件",
                        "资料库 JSON (*.json)|*.json|所有文件 (*.*)|*.*",
                    )
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(Some(path)) => view.state.hot_import_catalog_file(&path),
                    Ok(None) => {}
                    Err(msg) => {
                        view.state.last_error = Some(msg);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_cold_zip_picker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    pick_file_with_filter_via_powershell(
                        "选择新版 IsaacAtlas 便携压缩包 (.zip) 执行冷更新",
                        "便携压缩包 (*.zip)|*.zip|所有文件 (*.*)|*.*",
                    )
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(Some(path)) => {
                        let pstr = path.to_string_lossy().to_string();
                        view.trigger_cold_update_and_quit(pstr, None, "local-zip".into(), cx);
                    }
                    Ok(None) => {}
                    Err(msg) => {
                        view.state.last_error = Some(msg);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_export_recap_png(
        &mut self,
        prefer_run_recap: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(report) = self.state.report.clone() else {
            self.state.recap_export_status = Some((
                false,
                "请先加载一份存档，再导出本地战绩卡 PNG。".into(),
                None,
            ));
            cx.notify();
            return;
        };
        let recap = if prefer_run_recap {
            self.state.latest_run_recap.clone()
        } else {
            None
        };
        let privacy_mask = self.state.prefs.recap_export_privacy_mask;
        let payload = build_recap_card_payload(&self.state, &report, recap.as_ref(), privacy_mask);
        let default_name = if recap.is_some() {
            "IsaacAtlas_本局战报卡.png".to_string()
        } else {
            "IsaacAtlas_死神进度名片.png".to_string()
        };

        self.state.recap_export_status = Some((true, "正在选择保存位置并渲染战绩卡 PNG...".into(), None));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let picked = save_png_file_via_powershell(&default_name)?;
                    let Some(target) = picked else {
                        return Ok(None);
                    };
                    let saved = render_recap_card_png(&payload, &target)?;
                    Ok::<Option<std::path::PathBuf>, String>(Some(saved))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                match outcome {
                    Ok(Some(path)) => {
                        let msg = format!(
                            "战绩卡 PNG 已导出至：{}{}",
                            path.display(),
                            if privacy_mask {
                                "（已脱敏，不含 Steam ID 与路径）"
                            } else {
                                ""
                            }
                        );
                        view.state.recap_export_status = Some((true, msg.clone(), Some(path)));
                        view.state.status_message = msg;
                    }
                    Ok(None) => {
                        view.state.recap_export_status = None;
                    }
                    Err(e) => {
                        view.state.recap_export_status = Some((false, e.clone(), None));
                        view.state.last_error = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_app_update_check(&mut self, cx: &mut Context<Self>) {
        if self.state.checking_app_update {
            return;
        }
        let url = DEFAULT_GITHUB_RELEASE_API_URL.to_string();
        self.state.checking_app_update = true;
        self.state.update_log = format!("[app-check] 正在连接 GitHub 官方发布源检查更新：{url}");
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { run_app_check_script(&url) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.state.checking_app_update = false;
                match res {
                    Ok(raw) => match parse_update_manifest_json(&raw) {
                        Ok(manifest) => {
                            let check = evaluate_update_check(APP_VERSION, manifest);
                            view.state.last_update_ok = Some(true);
                            view.state.update_log = if check.has_app_update {
                                format!(
                                    "[app-check] 发现新版本 v{}（当前 v{}），可点击「下载校验并重启升级」。",
                                    check.remote_version, check.current_version
                                )
                            } else {
                                format!(
                                    "[app-check] 已是最新版本（当前 v{} / 远端 v{}）。",
                                    check.current_version, check.remote_version
                                )
                            };
                            view.state.update_check_result = Some(check);
                            view.state.refresh_update_metadata();
                        }
                        Err(e) => {
                            view.state.last_update_ok = Some(false);
                            view.state.update_log = format!("[app-check] 清单解析失败：{e}");
                        }
                    },
                    Err(e) => {
                        view.state.last_update_ok = Some(false);
                        view.state.update_log = format!("[app-check] 检查更新失败：{e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_cold_update_and_quit(
        &mut self,
        package_zip: String,
        expected_sha256: Option<String>,
        to_ver: String,
        cx: &mut Context<Self>,
    ) {
        match launch_cold_update_apply(
            &package_zip,
            expected_sha256.as_deref(),
            APP_VERSION,
            &to_ver,
        ) {
            Ok(()) => {
                self.state.last_update_ok = Some(true);
                self.state.update_log =
                    "[cold-update] 外部冷更新器已启动，正在退出当前进程以完成校验替换并自动重启..."
                        .into();
                cx.notify();
                cx.quit();
            }
            Err(e) => {
                self.state.last_update_ok = Some(false);
                self.state.update_log = format!("[cold-update] 启动冷更新失败：{e}");
                self.state.last_error = Some(self.state.update_log.clone());
                cx.notify();
            }
        }
    }

    pub(crate) fn trigger_cold_rollback_and_quit(
        &mut self,
        rollback_dir: std::path::PathBuf,
        to_ver: String,
        cx: &mut Context<Self>,
    ) {
        match launch_cold_update_rollback(&rollback_dir, APP_VERSION, &to_ver) {
            Ok(()) => {
                self.state.last_update_ok = Some(true);
                self.state.update_log =
                    "[cold-rollback] 正在退出当前进程以回滚至上一版本并自动重启...".into();
                cx.notify();
                cx.quit();
            }
            Err(e) => {
                self.state.last_update_ok = Some(false);
                self.state.update_log = format!("[cold-rollback] 启动冷回滚失败：{e}");
                self.state.last_error = Some(self.state.update_log.clone());
                cx.notify();
            }
        }
    }

    fn handle_dropped_paths(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        let picked = paths
            .paths()
            .iter()
            .find(|p| {
                p.is_file()
                    && p.extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("dat"))
            })
            .cloned();
        if let Some(path) = picked {
            self.state
                .load_save_file(&path, SaveSource::ExternalImported, None, None);
            self.state.active_tab = ActiveTab::Overview;
        } else {
            let msg = "需要 .dat 存档文件：未在拖入内容中检测到有效的 .dat 存档文件。".to_string();
            self.state.last_error = Some(msg.clone());
            self.state.status_message = msg;
        }
        cx.notify();
    }

    fn palette(&self) -> Palette {
        Palette::new(self.state.theme)
    }

    // ------------------------------------------------------------------
    // 顶部栏 & 侧边栏
    // ------------------------------------------------------------------

    fn render_sidebar(&mut self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let active_tab = self.state.active_tab;
        let current_theme = self.state.theme;
        let accounts = self.state.discovery.accounts.clone();
        let expanded_id = self.state.expanded_account_id.clone();
        let active_path = self.state.active_save_path.clone();

        div()
            .w(px(262.))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .child(
                // 品牌头部（含当前主题真实原版门扉微章）
                {
                    let lore = theme_art::theme_lore(current_theme);
                    let hdr_door = self.theme_art.door_for(current_theme);
                    div()
                        .relative()
                        .px(px(18.))
                        .pt(px(18.))
                        .pb(px(14.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .border_b_1()
                        .border_color(p.border_strong)
                        .child(motion::vektor_top_rim(0.0, p.comet_accent, 0.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(10.))
                                        .child(
                                            div()
                                                .w(px(36.))
                                                .h(px(36.))
                                                .flex_shrink_0()
                                                .rounded(px(10.))
                                                .border_1()
                                                .border_color(p.border_strong)
                                                .shadow(p.card_shadows())
                                                .overflow_hidden()
                                                .child(
                                                    img(self.app_icon.clone())
                                                        .w(px(36.))
                                                        .h(px(36.))
                                                        .object_fit(ObjectFit::Contain),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_lg()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(p.text)
                                                        .child("IsaacAtlas"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.text_muted)
                                                        .child(lore.room_badge_zh),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(28.))
                                        .h(px(28.))
                                        .flex_shrink_0()
                                        .rounded(px(8.))
                                        .border_1()
                                        .border_color(lore.banner_border)
                                        .overflow_hidden()
                                        .child(
                                            img(hdr_door)
                                                .w(px(28.))
                                                .h(px(28.))
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                ),
                        )
                },
            )
            // 可滚动导航与账号槽位区
            .child(
                div()
                    .id("sidebar-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.sidebar_scroll)
                    .px(px(12.))
                    .py(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    // 导航标签
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .px(px(8.))
                                    .pb(px(4.))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_muted)
                                    .child("工作区"),
                            )
                            .children(ActiveTab::ALL.into_iter().map(|tab| {
                                let selected = tab == active_tab;
                                div()
                                    .id(SharedString::from(format!("nav-{}", tab.badge_code())))
                                    .relative()
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(9.))
                                    .rounded(px(10.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.))
                                    .bg(if selected {
                                        p.card
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .border_1()
                                    .border_color(if selected {
                                        p.drop_border
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .when(selected, |s| s.shadow(p.card_shadows()))
                                    .hover(|s| {
                                        if selected {
                                            s
                                        } else {
                                            s.bg(p.card_hover)
                                        }
                                    })
                                    .active(|s| s.bg(p.card_active))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        if this.state.active_tab != tab {
                                            this.state.active_tab = tab;
                                            this.state.bump_motion();
                                        }
                                        this.state.selected_item_id = None;
                                        cx.notify();
                                    }))
                                    .when(selected, |s| {
                                        s.child(
                                            div()
                                                .absolute()
                                                .left(px(0.))
                                                .top(px(8.))
                                                .bottom(px(8.))
                                                .w(px(3.))
                                                .rounded(px(999.))
                                                .bg(p.accent),
                                        )
                                    })
                                    .child(
                                        div()
                                            .pl(if selected { px(3.) } else { px(0.) })
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if selected {
                                                p.accent
                                            } else {
                                                p.text_muted
                                            })
                                            .child(tab.badge_code()),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(if selected {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if selected { p.text } else { p.text_secondary })
                                            .child(tab.label_zh()),
                                    )
                            })),
                    )
                    // 账号与 3 槽位切换区
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .px(px(8.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_muted)
                                            .child(format!("本机存档 ({})", accounts.len())),
                                    )
                                    .child(
                                        div()
                                            .id("rescan-accounts")
                                            .cursor_pointer()
                                            .px(px(6.))
                                            .py(px(2.))
                                            .rounded(px(5.))
                                            .text_xs()
                                            .text_color(p.accent)
                                            .hover(|s| s.bg(p.accent_soft))
                                            .active(|s| s.bg(p.card_active))
                                            .on_click(cx.listener(|this, _, _w, cx| {
                                                this.state.rescan_local_accounts();
                                                cx.notify();
                                            }))
                                            .child("扫描"),
                                    ),
                            )
                            .when(accounts.is_empty(), |el| {
                                el.child(
                                    div()
                                        .mx(px(4.))
                                        .p(px(10.))
                                        .rounded(px(8.))
                                        .bg(p.card)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("未自动发现 Steam/本地存档目录，可点击顶部「导入存档分析」或直接拖入 DAT 文件。"),
                                )
                            })
                            .children(accounts.into_iter().enumerate().map(|(aidx, acc)| {
                                let is_expanded =
                                    expanded_id.as_deref() == Some(acc.id.as_str());
                                let acc_id = acc.id.clone();
                                let source_badge = match acc.source {
                                    SaveSource::SteamCloudLocalCopy => ("云副本", p.info, p.info_soft),
                                    SaveSource::LocalNoCloud => ("本地档", p.success, p.success_soft),
                                    SaveSource::ExternalImported => ("导入", p.warning, p.warning_soft),
                                };
                                div()
                                    .rounded(px(10.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(if is_expanded { p.border_strong } else { p.border })
                                    .shadow(p.card_shadows())
                                    .flex()
                                    .flex_col()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("acc-hdr-{aidx}")))
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(8.))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.))
                                            .hover(|s| s.bg(p.card_hover))
                                            .active(|s| s.bg(p.card_active))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                if this.state.expanded_account_id.as_deref()
                                                    == Some(acc_id.as_str())
                                                {
                                                    this.state.expanded_account_id = None;
                                                } else {
                                                    this.state.expanded_account_id =
                                                        Some(acc_id.clone());
                                                }
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(acc.label.clone()),
                                            )
                                            .child(pill(source_badge.0, source_badge.1, source_badge.2)),
                                    )
                                    .when(is_expanded, |box_el| {
                                        box_el.child(
                                            div()
                                                .px(px(8.))
                                                .pb(px(8.))
                                                .pt(px(2.))
                                                .flex()
                                                .flex_col()
                                                .gap(px(4.))
                                                .border_t_1()
                                                .border_color(p.border)
                                                .children(acc.slots.into_iter().map(|slot| {
                                                    let is_active = active_path.as_deref()
                                                        == Some(slot.path.as_path());
                                                    let slot_path = slot.path.clone();
                                                    let slot_source = slot.source;
                                                    let slot_acc_id = acc.id.clone();
                                                    let slot_num = slot.slot;
                                                    let exists = slot.exists;
                                                    let size_text = slot
                                                        .file_size
                                                        .map(|sz| format!("{:.1} KB", sz as f64 / 1024.0))
                                                        .unwrap_or_else(|| "空槽位".into());

                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "slot-{aidx}-{slot_num}"
                                                        )))
                                                        .cursor(if exists {
                                                            CursorStyle::PointingHand
                                                        } else {
                                                            CursorStyle::Arrow
                                                        })
                                                        .px(px(8.))
                                                        .py(px(6.))
                                                        .rounded(px(6.))
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .bg(if is_active {
                                                            p.accent_soft
                                                        } else {
                                                            p.card_alt
                                                        })
                                                        .border_1()
                                                        .border_color(if is_active {
                                                            p.accent
                                                        } else {
                                                            rgba(0x00000000)
                                                        })
                                                        .when(exists, |s| {
                                                            s.hover(|h| h.bg(p.card_hover))
                                                                .active(|h| h.bg(p.card_active))
                                                                .on_click(
                                                                cx.listener(move |this, _, _w, cx| {
                                                                    this.state.load_save_file(
                                                                        &slot_path,
                                                                        slot_source,
                                                                        Some(slot_acc_id.clone()),
                                                                        Some(slot_num),
                                                                    );
                                                                    this.state.active_tab =
                                                                        ActiveTab::Overview;
                                                                    cx.notify();
                                                                }),
                                                            )
                                                        })
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(if is_active {
                                                                    FontWeight::BOLD
                                                                } else {
                                                                    FontWeight::NORMAL
                                                                })
                                                                .text_color(if exists {
                                                                    p.text
                                                                } else {
                                                                    p.text_muted
                                                                })
                                                                .child(format!("存档槽 {slot_num}")),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(if is_active {
                                                                    p.accent
                                                                } else {
                                                                    p.text_muted
                                                                })
                                                                .child(size_text),
                                                        )
                                                })),
                                        )
                                    })
                            })),
                    ),
            )
            // 底部：房间门扉视觉徽章卡 + 四主题 2×2 磨砂胶囊切换器
            .child({
                let lore = theme_art::theme_lore(current_theme);
                let door_img = self.theme_art.door_for(current_theme);
                let next_theme = current_theme.next();
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .border_t_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    // 房间门扉插画小卡（点击快捷循环切换四套主题）
                    .child(
                        div()
                            .id("sidebar-room-portal")
                            .cursor_pointer()
                            .p(px(7.))
                            .rounded(px(12.))
                            .bg(p.card)
                            .border_1()
                            .border_color(lore.banner_border)
                            .shadow(p.card_shadows())
                            .hover(|s| s.bg(p.card_hover))
                            .active(|s| s.bg(p.card_active))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                this.apply_theme_with_toast(next_theme, cx);
                                cx.notify();
                            }))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(9.))
                            .child(
                                div()
                                    .w(px(44.))
                                    .h(px(44.))
                                    .flex_shrink_0()
                                    .rounded(px(9.))
                                    .overflow_hidden()
                                    .border_1()
                                    .border_color(lore.banner_border)
                                    .child(
                                        img(door_img)
                                            .w(px(44.))
                                            .h(px(44.))
                                            .object_fit(ObjectFit::Cover),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .truncate()
                                            .child(lore.room_title_zh),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .truncate()
                                            .child(lore.room_flavor_zh),
                                    ),
                            ),
                    )
                    // 2×2 四主题磨砂紧凑胶囊网格
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .p(px(4.))
                            .rounded(px(10.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .children(AppTheme::ALL.chunks(2).map(|pair| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(4.))
                                    .children(pair.iter().copied().map(|theme| {
                                        let active = theme == current_theme;
                                        let dot_color = theme_dot_color(theme);
                                        div()
                                            .id(SharedString::from(format!(
                                                "theme-{}",
                                                theme.as_str()
                                            )))
                                            .flex_1()
                                            .min_w_0()
                                            .cursor_pointer()
                                            .px(px(7.))
                                            .py(px(5.))
                                            .rounded(px(7.))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(5.))
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .bg(if active { p.card } else { rgba(0x00000000) })
                                            .text_color(if active {
                                                p.text
                                            } else {
                                                p.text_secondary
                                            })
                                            .when(active, |s| {
                                                s.shadow(p.card_shadows())
                                                    .border_1()
                                                    .border_color(p.border_strong)
                                            })
                                            .hover(|s| if active { s } else { s.bg(p.card_hover) })
                                            .active(|s| s.bg(p.card_active))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.apply_theme_with_toast(theme, cx);
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .w(px(6.))
                                                    .h(px(6.))
                                                    .flex_shrink_0()
                                                    .rounded(px(999.))
                                                    .bg(dot_color),
                                            )
                                            .child(
                                                div()
                                                    .whitespace_nowrap()
                                                    .truncate()
                                                    .child(theme.label_zh()),
                                            )
                                    }))
                            })),
                    )
            })
    }

    fn render_topbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let save_badge = match (&self.state.active_save_path, self.state.active_save_source) {
            (Some(path), Some(source)) => {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("存档.dat")
                    .to_string();
                let (fg, bg) = match source {
                    SaveSource::SteamCloudLocalCopy => (p.info, p.info_soft),
                    SaveSource::LocalNoCloud => (p.success, p.success_soft),
                    SaveSource::ExternalImported => (p.warning, p.warning_soft),
                };
                Some((name, source.display_zh(), fg, bg))
            }
            _ => None,
        };
        let can_return_local = self.state.active_save_source == Some(SaveSource::ExternalImported)
            && (self.state.prefs.last_save_path.is_some()
                || !self.state.discovery.accounts.is_empty());
        let running = self.state.running_update.as_deref();

        div()
            .h(px(62.))
            .w_full()
            .min_w_0()
            .overflow_x_hidden()
            .px(px(24.))
            .flex_shrink_0()
            .bg(p.topbar)
            .border_b_1()
            .border_color(p.border)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(14.))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child(self.state.active_tab.label_zh()),
                    )
                    .when_some(save_badge, |el, (name, src, fg, bg)| {
                        el.child(pill_truncate(&format!("{name} · {src}"), fg, bg))
                    })
                    .when(can_return_local, |el| {
                        el.child(
                            div()
                                .id("top-return-local")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .cursor_pointer()
                                .px(px(9.))
                                .py(px(3.))
                                .rounded(px(999.))
                                .bg(p.card)
                                .border_1()
                                .border_color(p.border_strong)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.accent)
                                .hover(|s| s.bg(p.accent_soft).border_color(p.accent))
                                .active(|s| s.bg(p.card_active))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.state.return_to_local_save();
                                    cx.notify();
                                }))
                                .child("返回本机存档"),
                        )
                    })
                    .when(self.state.active_save_path.is_none(), |el| {
                        el.child(pill_truncate(
                            "未选择存档（仅浏览公开图鉴）",
                            p.text_muted,
                            p.neutral_soft,
                        ))
                    }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .when(running == Some("icons"), |el| {
                        el.child(pill("正在自动补图...", p.info, p.info_soft))
                    })
                    .when_some(self.state.gamepad_kind, |el, gk| {
                        el.child(motion::vektor_status_pill(
                            gk.label_zh(),
                            p.success,
                            p.success_soft,
                            p.success,
                        ))
                    })
                    .child(self.topbar_action_btn(
                        "top-update-catalog",
                        if running == Some("catalog") {
                            "更新资料中..."
                        } else {
                            "更新资料"
                        },
                        running.is_some(),
                        false,
                        p,
                        cx,
                        |this, cx| this.trigger_update_script("catalog", cx),
                    ))
                    .child(self.topbar_action_btn(
                        "top-import",
                        "导入存档",
                        false,
                        true,
                        p,
                        cx,
                        |this, cx| this.open_file_picker(cx),
                    )),
            )
    }

    /// 全局顶部悬浮胶囊导航栏（`NavLayout::TopCapsule` 模式：隐藏左侧栏，释放 100% 视口宽度）。
    fn render_top_capsule_dock(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let active_tab = self.state.active_tab;
        let current_theme = self.state.theme;
        let next_theme = current_theme.next();
        let current_lore = theme_art::theme_lore(current_theme);
        let current_door = self.theme_art.door_for(current_theme);
        let save_name = self
            .state
            .active_save_path
            .as_ref()
            .and_then(|path| path.file_name())
            .and_then(|s| s.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| "选择存档".to_string());
        let save_dot_color = match self.state.active_save_source {
            Some(SaveSource::SteamCloudLocalCopy) => p.info,
            Some(SaveSource::LocalNoCloud) => p.success,
            Some(SaveSource::ExternalImported) => p.warning,
            None => p.text_muted,
        };
        let popover_open = self.state.show_save_popover;

        div()
            .w_full()
            .flex_shrink_0()
            .px(px(20.))
            .py(px(10.))
            .child(
                div()
                    .relative()
                    .w_full()
                    .min_w_0()
                    .px(px(14.))
                    .py(px(7.))
                    .rounded(px(999.))
                    .bg(p.topbar)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow(p.card_shadows())
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 999.0))
                    // 左侧品牌标识（24×24 图标 + IsaacAtlas）
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .flex_shrink_0()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .overflow_hidden()
                                    .child(
                                        img(self.app_icon.clone())
                                            .w(px(24.))
                                            .h(px(24.))
                                            .object_fit(ObjectFit::Contain),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .whitespace_nowrap()
                                    .child("IsaacAtlas"),
                            ),
                    )
                    // 中央 8 个主标签页紧凑胶囊（内嵌磨砂托盘）
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_center()
                            .gap(px(4.))
                            .children(ActiveTab::ALL.into_iter().map(|tab| {
                                let selected = tab == active_tab;
                                div()
                                    .id(SharedString::from(format!(
                                        "capsule-tab-{}",
                                        tab.badge_code()
                                    )))
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .px(px(11.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(if selected {
                                        p.accent
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .when(selected, |s| s.shadow(p.card_shadows()))
                                    .text_xs()
                                    .font_weight(if selected {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if selected {
                                        p.on_accent
                                    } else {
                                        p.text_secondary
                                    })
                                    .hover(|s| {
                                        if selected {
                                            s.bg(p.accent_hover)
                                        } else {
                                            s.bg(p.card_hover).text_color(p.text)
                                        }
                                    })
                                    .active(|s| {
                                        if selected {
                                            s.bg(p.accent_hover)
                                        } else {
                                            s.bg(p.card_active)
                                        }
                                    })
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        if this.state.active_tab != tab {
                                            this.state.active_tab = tab;
                                            this.state.bump_motion();
                                        }
                                        this.state.selected_item_id = None;
                                        this.state.show_save_popover = false;
                                        cx.notify();
                                    }))
                                    .child(tab.label_zh())
                            })),
                    )
                    // 右侧：主题真实房门循环胶囊 + 当前存档下拉触发胶囊
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(7.))
                            .when_some(self.state.gamepad_kind, |el, gk| {
                                el.child(motion::vektor_status_pill(
                                    gk.label_zh(),
                                    p.success,
                                    p.success_soft,
                                    p.success,
                                ))
                            })
                            .child(
                                div()
                                    .id("capsule-theme-next")
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .pl(px(4.))
                                    .pr(px(10.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(current_lore.banner_border)
                                    .shadow(p.card_shadows())
                                    .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                    .active(|s| s.bg(p.card_active))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.apply_theme_with_toast(next_theme, cx);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .w(px(20.))
                                            .h(px(20.))
                                            .flex_shrink_0()
                                            .rounded(px(999.))
                                            .border_1()
                                            .border_color(current_lore.banner_border)
                                            .overflow_hidden()
                                            .child(
                                                img(current_door)
                                                    .w(px(20.))
                                                    .h(px(20.))
                                                    .object_fit(ObjectFit::Cover),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .rounded(px(999.))
                                            .bg(theme_dot_color(current_theme)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(current_theme.label_zh()),
                                    ),
                            )
                            .child(
                                div()
                                    .id("capsule-save-trigger")
                                    .flex_shrink_0()
                                    .max_w(px(210.))
                                    .cursor_pointer()
                                    .px(px(11.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(if popover_open { p.accent_soft } else { p.card })
                                    .border_1()
                                    .border_color(if popover_open {
                                        p.accent
                                    } else {
                                        p.border_strong
                                    })
                                    .shadow(p.card_shadows())
                                    .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                    .active(|s| s.bg(p.card_active))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.show_save_popover = !this.state.show_save_popover;
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .w(px(7.))
                                            .h(px(7.))
                                            .flex_shrink_0()
                                            .rounded(px(999.))
                                            .bg(save_dot_color),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .truncate()
                                            .child(save_name),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(if popover_open { "▴" } else { "▾" }),
                                    ),
                            ),
                    ),
            )
    }

    /// 顶部胶囊栏右侧展开的磨砂玻璃存档下拉浮层（点击空白背景关闭）。
    fn render_save_popover_overlay(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let accounts = self.state.discovery.accounts.clone();
        let active_path = self.state.active_save_path.clone();
        let can_return_local = self.state.active_save_source == Some(SaveSource::ExternalImported)
            && (self.state.prefs.last_save_path.is_some()
                || !self.state.discovery.accounts.is_empty());

        div()
            .id("save-popover-backdrop")
            .absolute()
            .inset_0()
            .on_click(cx.listener(|this, _, _w, cx| {
                this.state.show_save_popover = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("save-popover-panel")
                    .absolute()
                    .top(px(62.))
                    .right(px(20.))
                    .w(px(344.))
                    .max_h(px(520.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow(p.modal_shadows())
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                    // 浮层头部
                    .child(
                        div()
                            .px(px(14.))
                            .py(px(11.))
                            .bg(p.topbar)
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child(format!("本机存档切换 ({})", accounts.len())),
                            )
                            .child(
                                div()
                                    .id("popover-rescan")
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.accent)
                                    .hover(|s| s.bg(p.accent_soft).border_color(p.accent))
                                    .active(|s| s.bg(p.card_active))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.rescan_local_accounts();
                                        let msg = this.state.status_message.clone();
                                        this.show_toast(true, msg, cx);
                                        cx.notify();
                                    }))
                                    .child("重新扫描本机存档"),
                            ),
                    )
                    // 账号与 1-3 槽位列表
                    .child(
                        div()
                            .id("save-popover-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p(px(12.))
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .when(accounts.is_empty(), |el| {
                                el.child(
                                    div()
                                        .p(px(12.))
                                        .rounded(px(10.))
                                        .bg(p.card_alt)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("未自动发现 Steam/本地存档目录，可点击下方「导入外部 DAT 存档」或直接拖入 .dat 文件。"),
                                )
                            })
                            .children(accounts.into_iter().enumerate().map(|(aidx, acc)| {
                                let source_badge = match acc.source {
                                    SaveSource::SteamCloudLocalCopy => ("云副本", p.info, p.info_soft),
                                    SaveSource::LocalNoCloud => ("本地档", p.success, p.success_soft),
                                    SaveSource::ExternalImported => ("导入", p.warning, p.warning_soft),
                                };
                                div()
                                    .rounded(px(10.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .p(px(9.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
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
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(acc.label.clone()),
                                            )
                                            .child(pill(source_badge.0, source_badge.1, source_badge.2)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .children(acc.slots.into_iter().map(|slot| {
                                                let is_active = active_path.as_deref()
                                                    == Some(slot.path.as_path());
                                                let slot_path = slot.path.clone();
                                                let slot_source = slot.source;
                                                let slot_acc_id = acc.id.clone();
                                                let slot_num = slot.slot;
                                                let exists = slot.exists;
                                                let size_text = slot
                                                    .file_size
                                                    .map(|sz| format!("{:.1} KB", sz as f64 / 1024.0))
                                                    .unwrap_or_else(|| "空槽位".into());

                                                div()
                                                    .id(SharedString::from(format!(
                                                        "popover-slot-{aidx}-{slot_num}"
                                                    )))
                                                    .cursor(if exists {
                                                        CursorStyle::PointingHand
                                                    } else {
                                                        CursorStyle::Arrow
                                                    })
                                                    .px(px(9.))
                                                    .py(px(6.))
                                                    .rounded(px(7.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .bg(if is_active {
                                                        p.accent_soft
                                                    } else {
                                                        p.card
                                                    })
                                                    .border_1()
                                                    .border_color(if is_active {
                                                        p.accent
                                                    } else {
                                                        p.border
                                                    })
                                                    .when(exists, |s| {
                                                        s.hover(|h| {
                                                            h.bg(p.card_hover)
                                                                .border_color(p.accent)
                                                        })
                                                        .active(|h| h.bg(p.card_active))
                                                        .on_click(cx.listener(
                                                            move |this, _, _w, cx| {
                                                                this.state.load_save_file(
                                                                    &slot_path,
                                                                    slot_source,
                                                                    Some(slot_acc_id.clone()),
                                                                    Some(slot_num),
                                                                );
                                                                this.state.show_save_popover = false;
                                                                this.state.active_tab =
                                                                    ActiveTab::Overview;
                                                                cx.notify();
                                                            },
                                                        ))
                                                    })
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(if is_active {
                                                                FontWeight::BOLD
                                                            } else {
                                                                FontWeight::MEDIUM
                                                            })
                                                            .text_color(if exists {
                                                                p.text
                                                            } else {
                                                                p.text_muted
                                                            })
                                                            .child(format!("存档槽 {slot_num}")),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(if is_active {
                                                                p.accent
                                                            } else {
                                                                p.text_muted
                                                            })
                                                            .child(size_text),
                                                    )
                                            })),
                                    )
                            })),
                    )
                    // 底部操作按钮区
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(10.))
                            .bg(p.topbar)
                            .border_t_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id("popover-import-dat")
                                    .cursor_pointer()
                                    .w_full()
                                    .py(px(7.))
                                    .rounded(px(9.))
                                    .bg(p.accent)
                                    .hover(|s| s.bg(p.accent_hover))
                                    .active(|s| s.bg(p.accent_hover))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_accent)
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.show_save_popover = false;
                                        this.open_file_picker(cx);
                                    }))
                                    .child("导入外部 DAT 存档"),
                            )
                            .when(can_return_local, |el| {
                                el.child(
                                    div()
                                        .id("popover-return-local")
                                        .cursor_pointer()
                                        .w_full()
                                        .py(px(6.))
                                        .rounded(px(9.))
                                        .bg(p.card)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .hover(|s| s.bg(p.accent_soft).border_color(p.accent))
                                        .active(|s| s.bg(p.card_active))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.accent)
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.state.show_save_popover = false;
                                            this.state.return_to_local_save();
                                            cx.notify();
                                        }))
                                        .child("返回本机存档"),
                                )
                            }),
                    ),
            )
    }

    /// 全局顶部居中磨砂浮层 Toast 通知条（4.5s 自动收起，支持手动点击 ✕ 关闭）。
    fn render_global_toast(
        &self,
        ok: bool,
        msg: String,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let dot_color = if ok { p.success } else { p.danger };
        let border_col = if ok { p.success } else { p.danger };

        div()
            .absolute()
            .top(px(72.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .px(px(24.))
            .child(
                div()
                    .id("global-toast-card")
                    .max_w(px(620.))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(999.))
                    .bg(p.topbar)
                    .border_1()
                    .border_color(border_col)
                    .shadow(p.modal_shadows())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .w(px(8.))
                            .h(px(8.))
                            .flex_shrink_0()
                            .rounded(px(999.))
                            .bg(dot_color),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(msg),
                    )
                    .child(
                        div()
                            .id("global-toast-close")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .w(px(20.))
                            .h(px(20.))
                            .rounded(px(999.))
                            .bg(p.card_alt)
                            .hover(|s| s.bg(p.card_hover))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(p.text_muted)
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.dismiss_toast();
                                cx.notify();
                            }))
                            .child("✕"),
                    ),
            )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn topbar_action_btn(
        &self,
        id: &'static str,
        label: &'static str,
        disabled: bool,
        primary: bool,
        p: Palette,
        cx: &mut Context<Self>,
        on_click: fn(&mut Self, &mut Context<Self>),
    ) -> impl IntoElement {
        div()
            .id(id)
            .flex_shrink_0()
            .whitespace_nowrap()
            .cursor(if disabled {
                CursorStyle::Arrow
            } else {
                CursorStyle::PointingHand
            })
            .px(px(14.))
            .py(px(7.))
            .rounded(px(999.))
            .bg(if primary {
                if disabled {
                    p.accent_soft
                } else {
                    p.accent
                }
            } else {
                p.card
            })
            .border_1()
            .border_color(if primary { p.accent } else { p.border_strong })
            .when(!disabled, |s| s.shadow(p.card_shadows()))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if primary {
                if disabled {
                    p.accent
                } else {
                    p.on_accent
                }
            } else if disabled {
                p.text_muted
            } else {
                p.text
            })
            .when(!disabled, |el| {
                el.hover(|s| {
                    if primary {
                        s.bg(p.accent_hover)
                    } else {
                        s.bg(p.card_hover)
                    }
                })
                .active(|s| {
                    if primary {
                        s.bg(p.accent_hover)
                    } else {
                        s.bg(p.card_active)
                    }
                })
                .on_click(cx.listener(move |this, _, _w, cx| on_click(this, cx)))
            })
            .child(label)
    }

    // ------------------------------------------------------------------
    // 视图 1：总览
    // ------------------------------------------------------------------

    fn render_overview(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let report = self.state.report.as_ref();
        let epoch = self.state.motion_epoch;
        let q4_locked = report
            .and_then(|r| r.quality_stats.get(&4))
            .map(|b| b.locked)
            .unwrap_or(0);
        let q3_locked = report
            .and_then(|r| r.quality_stats.get(&3))
            .map(|b| b.locked)
            .unwrap_or(0);
        let ach_unlocked = report.map(|r| r.unlocked_achievements_count).unwrap_or(0);
        let collected = report.map(|r| r.collected_items_count).unwrap_or(0);
        let total_items = self.state.catalog.items.len();

        let active_strategy = self.state.prefs.preferred_strategy;
        let top_recs = report
            .and_then(|r| r.recommendations.get(&active_strategy))
            .map(|list| list.iter().take(4).cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        let spotlight_rec = top_recs.first().cloned();

        // 左 Hero Bento 卡（stagger 0, delay 0ms, comet = true）
        let hero_card = div()
            .w_full()
            .h_full()
            .p(px(22.))
            .rounded(px(16.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
            .shadow(p.card_shadows())
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(18.))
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
                            .flex_1()
                            .min_w(px(180.))
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child("忏悔+ · 进度概览"),
                    )
                    .when(report.is_some(), |el| {
                        el.child(
                            div()
                                .id("ov-go-planner")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .cursor_pointer()
                                .px(px(16.))
                                .py(px(9.))
                                .rounded(px(999.))
                                .bg(p.accent)
                                .shadow(p.card_shadows())
                                .hover(|s| s.bg(p.accent_hover))
                                .active(|s| s.bg(p.accent_hover))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.on_accent)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.state.active_tab = ActiveTab::Planner;
                                    this.state.bump_motion();
                                    cx.notify();
                                }))
                                .child("查看下一局推荐 →"),
                        )
                    }),
            )
            // 4 个紧凑 KPI Bento 磁贴
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(10.))
                            .child(kpi_card(
                                "品质 4 缺失",
                                if report.is_some() {
                                    q4_locked.to_string()
                                } else {
                                    "—".into()
                                },
                                if report.is_some() {
                                    "确定未解锁"
                                } else {
                                    "加载存档后统计"
                                },
                                p.danger,
                                p,
                            ))
                            .child(kpi_card(
                                "品质 3 缺失",
                                if report.is_some() {
                                    q3_locked.to_string()
                                } else {
                                    "—".into()
                                },
                                if report.is_some() {
                                    "确定未解锁"
                                } else {
                                    "加载存档后统计"
                                },
                                p.warning,
                                p,
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(10.))
                            .child(kpi_card(
                                "已解锁成就",
                                if report.is_some() {
                                    ach_unlocked.to_string()
                                } else {
                                    "—".into()
                                },
                                &format!("资料库共 {} 条", self.state.catalog.achievements.len()),
                                p.success,
                                p,
                            ))
                            .child(kpi_card(
                                "图鉴已收集",
                                if report.is_some() {
                                    collected.to_string()
                                } else {
                                    "—".into()
                                },
                                &format!("资料库共 {total_items} 件"),
                                p.info,
                                p,
                            )),
                    ),
            );

        // 右 Spotlight Bento 卡（stagger 1, delay 90ms, comet = true）
        let spotlight_card = match spotlight_rec {
            Some(rec) => {
                let primary_mark = rec.targets.iter().find_map(|t| t.mark_kind);
                let char_id = rec.character_id;
                let reward_target = rec.targets.iter().find(|t| t.reward_item_id.is_some()).cloned()
                    .or_else(|| rec.targets.first().cloned());

                let char_portrait: Option<AnyElement> = char_id
                    .and_then(|cid| self.state.char_image(cid))
                    .map(|image| {
                        div()
                            .w(px(48.))
                            .h(px(48.))
                            .flex_shrink_0()
                            .rounded(px(12.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border_strong)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(img(image).w(px(40.)).h(px(40.)).object_fit(ObjectFit::Contain))
                            .into_any_element()
                    });

                let boss_portrait: Option<AnyElement> = primary_mark
                    .and_then(|mk| self.state.boss_image(mk))
                    .map(|image| {
                        div()
                            .w(px(48.))
                            .h(px(48.))
                            .flex_shrink_0()
                            .rounded(px(12.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border_strong)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(img(image).w(px(40.)).h(px(40.)).object_fit(ObjectFit::Contain))
                            .into_any_element()
                    });
                let has_both_portraits = char_portrait.is_some() && boss_portrait.is_some();

                let reward_el: AnyElement = if let Some(t) = reward_target {
                    let (q_fg, q_bg) = p.quality_colors(t.reward_quality);
                    let item_id = t.reward_item_id;
                    let resolved_img: Option<Arc<Image>> = item_id
                        .and_then(|iid| self.state.item_image(iid))
                        .or_else(|| {
                            t.reward_character_id
                                .and_then(|rcid| self.state.char_image(rcid))
                        })
                        .or_else(|| {
                            t.achievement_id.and_then(|aid| {
                                self.state
                                    .catalog
                                    .unlockables
                                    .iter()
                                    .find(|u| u.achievement_id == Some(aid))
                                    .and_then(|u| {
                                        self.state
                                            .unlockable_image(&u.id, u.category, u.numeric_id)
                                    })
                            })
                        })
                        .or_else(|| t.mark_kind.and_then(|mk| self.state.boss_image(mk)))
                        .or_else(|| char_id.and_then(|cid| self.state.char_image(cid)));
                    let icon_box: Option<AnyElement> = resolved_img.map(|image| {
                        div()
                            .w(px(36.))
                            .h(px(36.))
                            .flex_shrink_0()
                            .rounded(px(8.))
                            .bg(p.card)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(img(image).w(px(28.)).h(px(28.)).object_fit(ObjectFit::Contain))
                            .into_any_element()
                    });

                    div()
                        .id("ov-spotlight-reward")
                        .w_full()
                        .min_w_0()
                        .cursor(if item_id.is_some() {
                            CursorStyle::PointingHand
                        } else {
                            CursorStyle::Arrow
                        })
                        .p(px(10.))
                        .rounded(px(12.))
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(p.border)
                        .when_some(item_id, |el, iid| {
                            el.hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                .active(|s| s.bg(p.card_active))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    this.state.selected_item_id = Some(iid);
                                    cx.notify();
                                }))
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .when_some(icon_box, |el, bx| el.child(bx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.text)
                                                .truncate()
                                                .child(t.reward_name_zh),
                                        )
                                        .when(t.reward_quality.is_some(), |el| {
                                            el.child(pill(Palette::quality_label(t.reward_quality), q_fg, q_bg))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(if item_id.is_some() {
                                            "点击查看五彩道具详情"
                                        } else {
                                            "达成路线目标即可解锁"
                                        }),
                                ),
                        )
                        .into_any_element()
                } else {
                    div().into_any_element()
                };

                div()
                    .w_full()
                    .h_full()
                    .p(px(22.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(div().w(px(7.)).h(px(7.)).rounded(px(999.)).bg(p.accent))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child("下一局首推目标"),
                                    ),
                            )
                            .child(pill(&rec.route_label_zh, p.accent, p.accent_soft)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(12.))
                            .when_some(char_portrait, |el, cp| el.child(cp))
                            .when(has_both_portraits, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text_muted)
                                        .child("→"),
                                )
                            })
                            .when_some(boss_portrait, |el, bp| el.child(bp))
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
                                            .child(rec.character_name_zh),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .truncate()
                                            .child(rec.title),
                                    ),
                            ),
                    )
                    .child(reward_el)
                    .child(
                        div()
                            .id("ov-spotlight-go")
                            .cursor_pointer()
                            .w_full()
                            .py(px(8.))
                            .rounded(px(10.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border_strong)
                            .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                            .active(|s| s.bg(p.card_active))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.active_tab = ActiveTab::Planner;
                                this.state.bump_motion();
                                cx.notify();
                            }))
                            .child("查看完整推荐路线 →"),
                    )
            }
            None => div()
                .w_full()
                .h_full()
                .p(px(22.))
                .rounded(px(16.))
                .bg(p.card)
                .border_1()
                .border_color(p.border)
                .shadow(p.card_shadows())
                .flex()
                .flex_col()
                .justify_between()
                .gap(px(14.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child(if report.is_some() {
                                    "当前策略暂无推荐"
                                } else {
                                    "选择或拖入 DAT 存档"
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .line_height(relative(1.5))
                                .child(if report.is_some() {
                                    "当前策略下暂无确定未解锁目标，可前往下一局推荐页切换其它策略查看。"
                                } else {
                                    "在左侧展开本机存档并点击槽位 1~3，或直接将任意 .dat 文件拖入本窗口。也可直接浏览离线公开图鉴。"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("empty-import")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .cursor_pointer()
                                .px(px(15.))
                                .py(px(8.))
                                .rounded(px(999.))
                                .bg(p.accent)
                                .shadow(p.card_shadows())
                                .hover(|s| s.bg(p.accent_hover))
                                .active(|s| s.bg(p.accent_hover))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.on_accent)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.open_file_picker(cx);
                                }))
                                .child("选择 DAT 存档"),
                        )
                        .child(
                            div()
                                .id("empty-browse")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .cursor_pointer()
                                .px(px(15.))
                                .py(px(8.))
                                .rounded(px(999.))
                                .bg(p.card_alt)
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.bg(p.card_hover))
                                .active(|s| s.bg(p.card_active))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.state.active_tab = ActiveTab::Items;
                                    this.state.bump_motion();
                                    cx.notify();
                                }))
                                .child(format!("浏览图鉴 ({total_items})")),
                        ),
                ),
        };

        // Row 1 不对称双栏容器（左 1.35 : 右 1.0，窄窗自动换行）
        let mut left_col = div().min_w(px(360.));
        left_col.style().flex_grow = Some(1.35);
        left_col.style().flex_basis = Some(px(0.).into());
        let left_col = left_col.child(motion::with_bento_entrance(
            "ov-hero",
            epoch,
            0,
            p.comet_accent,
            16.0,
            true,
            hero_card,
        ));

        let mut right_col = div().min_w(px(280.));
        right_col.style().flex_grow = Some(1.0);
        right_col.style().flex_basis = Some(px(0.).into());
        let right_col = right_col.child(motion::with_bento_entrance(
            "ov-spotlight",
            epoch,
            90,
            p.comet_accent,
            16.0,
            true,
            spotlight_card,
        ));

        // Row 2 全宽品质分布 Bento 卡（stagger 2, delay 180ms, comet = true）
        let dist_card = div()
            .w_full()
            .p(px(20.))
            .rounded(px(16.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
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
                            .child("各品质解锁与收集分布（点击行直达筛选）"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(10.))
                            .child(legend_dot("已收集", p.success, p))
                            .child(legend_dot("已解锁未收集", p.info, p))
                            .child(legend_dot("初始可用", p.neutral, p))
                            .child(legend_dot("未解锁", p.danger, p)),
                    ),
            )
            .children((0..=4u8).rev().map(|q| {
                let (q_fg, q_bg) = p.quality_colors(Some(q));
                let total_in_cat = self.state.quality_total_in_catalog(Some(q));
                let stats = report.and_then(|r| r.quality_stats.get(&q));
                let (uc, uu, def, lock, denom) = match stats {
                    Some(b) => (
                        b.unlocked_collected,
                        b.unlocked_uncollected,
                        b.default_unlocked,
                        b.locked,
                        b.total_verified_known_quality.max(1),
                    ),
                    None => (0, 0, 0, 0, total_in_cat.max(1)),
                };
                let pct = |n: usize| (n as f32 / denom as f32).clamp(0.0, 1.0);

                div()
                    .id(SharedString::from(format!("qrow-{q}")))
                    .cursor_pointer()
                    .px(px(12.))
                    .py(px(9.))
                    .rounded(px(10.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .hover(|s| s.bg(p.card_hover).border_color(p.border_strong))
                    .active(|s| s.bg(p.card_active))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.state.quality_filter = QualityFilter::Exact(q);
                        this.state.state_filter =
                            if report_has_save(this) { Some(ItemState::Locked) } else { None };
                        this.state.page_index = 0;
                        this.state.active_tab = ActiveTab::Items;
                        this.state.bump_motion();
                        cx.notify();
                    }))
                    .child(pill(Palette::quality_label(Some(q)), q_fg, q_bg))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(60.))
                            .h(px(10.))
                            .rounded(px(999.))
                            .bg(p.border)
                            .overflow_hidden()
                            .flex()
                            .flex_row()
                            .when(uc > 0, |b| b.child(div().h_full().w(relative(pct(uc))).bg(p.success)))
                            .when(uu > 0, |b| b.child(div().h_full().w(relative(pct(uu))).bg(p.info)))
                            .when(def > 0, |b| b.child(div().h_full().w(relative(pct(def))).bg(p.neutral)))
                            .when(lock > 0, |b| b.child(div().h_full().w(relative(pct(lock))).bg(p.danger))),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .text_right()
                            .child(match stats {
                                Some(b) => format!(
                                    "未解锁 {} · 待收集 {} · 共 {}",
                                    b.locked, b.unlocked_uncollected, b.total_verified_known_quality
                                ),
                                None => format!("资料库共 {total_in_cat} 件"),
                            }),
                    )
            }));

        // Row 3 推荐预览 2×2 Bento 网格（stagger 3, delay 260ms, comet = true）
        let rec_rows: Vec<Vec<_>> = top_recs.chunks(2).map(|c| c.to_vec()).collect();
        let rec_preview_card = (!rec_rows.is_empty()).then(|| {
            div()
                .w_full()
                .p(px(20.))
                .rounded(px(16.))
                .bg(p.card)
                .border_1()
                .border_color(p.border_strong)
                .shadow(p.card_shadows())
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child(format!(
                                    "下一局推荐预览 · {}",
                                    active_strategy.display_zh()
                                )),
                        )
                        .child(
                            div()
                                .id("ov-all-recs")
                                .cursor_pointer()
                                .px(px(10.))
                                .py(px(4.))
                                .rounded(px(999.))
                                .bg(p.accent_soft)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.accent)
                                .hover(|s| s.bg(p.card_hover))
                                .active(|s| s.bg(p.card_active))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.state.active_tab = ActiveTab::Planner;
                                    this.state.bump_motion();
                                    cx.notify();
                                }))
                                .child("切换策略与查看全部 →"),
                        ),
                )
                .children(rec_rows.into_iter().enumerate().map(|(ridx, pair)| {
                    let single = pair.len() == 1;
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .gap(px(10.))
                        .children(pair.into_iter().enumerate().map(|(cidx, rec)| {
                            let first_target = rec
                                .targets
                                .iter()
                                .find(|t| t.reward_item_id.is_some())
                                .or_else(|| rec.targets.iter().find(|t| t.reward_character_id.is_some()))
                                .or_else(|| rec.targets.first())
                                .cloned();
                            let item_id = first_target.as_ref().and_then(|t| t.reward_item_id);
                            let (q_fg, q_bg) = p.quality_colors(first_target.as_ref().and_then(|t| t.reward_quality));
                            let resolved_img: Option<Arc<Image>> = item_id
                                .and_then(|iid| self.state.item_image(iid))
                                .or_else(|| {
                                    first_target
                                        .as_ref()
                                        .and_then(|t| t.reward_character_id)
                                        .and_then(|cid| self.state.char_image(cid))
                                })
                                .or_else(|| {
                                    first_target
                                        .as_ref()
                                        .and_then(|t| t.achievement_id)
                                        .and_then(|aid| {
                                            self.state
                                                .catalog
                                                .unlockables
                                                .iter()
                                                .find(|u| u.achievement_id == Some(aid))
                                                .and_then(|u| {
                                                    self.state.unlockable_image(
                                                        &u.id,
                                                        u.category,
                                                        u.numeric_id,
                                                    )
                                                })
                                        })
                                })
                                .or_else(|| {
                                    first_target
                                        .as_ref()
                                        .and_then(|t| t.mark_kind)
                                        .and_then(|mk| self.state.boss_image(mk))
                                })
                                .or_else(|| {
                                    rec.character_id.and_then(|cid| self.state.char_image(cid))
                                });

                            let icon_el: AnyElement = if let Some(image) = resolved_img {
                                div()
                                    .w(px(42.))
                                    .h(px(42.))
                                    .flex_shrink_0()
                                    .rounded(px(10.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(img(image).w(px(34.)).h(px(34.)).object_fit(ObjectFit::Contain))
                                    .into_any_element()
                            } else if let Some(iid) = item_id {
                                div()
                                    .w(px(42.))
                                    .h(px(42.))
                                    .flex_shrink_0()
                                    .rounded(px(10.))
                                    .bg(q_bg)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(q_fg)
                                    .child(format!("C{iid}"))
                                    .into_any_element()
                            } else {
                                div()
                                    .w(px(42.))
                                    .h(px(42.))
                                    .flex_shrink_0()
                                    .rounded(px(10.))
                                    .bg(p.accent_soft)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.accent)
                                    .child(short_name_glyph(&rec.character_name_zh))
                                    .into_any_element()
                            };

                            div()
                                .id(SharedString::from(format!("ov-rec-{ridx}-{cidx}")))
                                .flex_1()
                                .min_w_0()
                                .cursor_pointer()
                                .p(px(12.))
                                .rounded(px(12.))
                                .bg(p.card_alt)
                                .border_1()
                                .border_color(p.border)
                                .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                .active(|s| s.bg(p.card_active))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    if let Some(iid) = item_id {
                                        this.state.selected_item_id = Some(iid);
                                    } else {
                                        this.state.active_tab = ActiveTab::Planner;
                                        this.state.bump_motion();
                                    }
                                    cx.notify();
                                }))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(11.))
                                .child(icon_el)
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
                                                        .text_sm()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(p.text)
                                                        .truncate()
                                                        .child(rec.title),
                                                )
                                                .child(pill(&rec.route_label_zh, p.accent, p.accent_soft)),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(pill(&rec.character_name_zh, p.info, p.info_soft))
                                                .when_some(first_target.and_then(|t| t.reward_quality), |el, q| {
                                                    let (fg, bg) = p.quality_colors(Some(q));
                                                    el.child(pill(Palette::quality_label(Some(q)), fg, bg))
                                                }),
                                        ),
                                )
                        }))
                        .when(single, |row| row.child(div().flex_1().min_w_0()))
                }))
        });

        let recap_banner = self
            .state
            .latest_run_recap
            .as_ref()
            .map(|r| self.render_run_recap_banner(r, p, cx));
        let dead_god_bento = self.render_dead_god_and_counters_bento(p, cx);
        let export_toast = self.state.recap_export_status.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            // 战绩卡导出反馈条
            .when_some(export_toast, |el, (ok, msg, saved_path)| {
                let open_dir = saved_path
                    .as_ref()
                    .and_then(|sp| sp.parent())
                    .map(|d| d.to_string_lossy().to_string());
                el.child(
                    div()
                        .p(px(12.))
                        .rounded(px(12.))
                        .bg(if ok { p.success_soft } else { p.danger_soft })
                        .border_1()
                        .border_color(if ok { p.success } else { p.danger })
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if ok { p.success } else { p.danger })
                                .child(msg),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.))
                                .when_some(open_dir, |row, dir| {
                                    row.child(
                                        div()
                                            .id("export-open-dir")
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded(px(999.))
                                            .bg(p.card)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_xs()
                                            .text_color(p.text)
                                            .on_click(move |_, _, _| open_external(&dir))
                                            .child("打开所在目录"),
                                    )
                                })
                                .child(
                                    div()
                                        .id("export-toast-close")
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(4.))
                                        .rounded(px(999.))
                                        .bg(p.card)
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.state.recap_export_status = None;
                                            cx.notify();
                                        }))
                                        .child("关闭"),
                                ),
                        ),
                )
            })
            // 若检测到存档刚刷新，顶部展示本局战报
            .when_some(recap_banner, |el, b| el.child(b))
            // Row 1：不对称双栏 Bento
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_stretch()
                    .gap(px(14.))
                    .child(left_col)
                    .child(right_col),
            )
            // Row 1.5：死神四维总进度 + 捐款机/伊甸币/连胜计数器
            .when_some(dead_god_bento, |el, b| el.child(b))
            // Row 2：品质分布 Bento 卡
            .child(motion::with_bento_entrance(
                "ov-dist",
                epoch,
                180,
                p.comet_accent,
                16.0,
                true,
                dist_card,
            ))
            // Row 3：推荐预览 2×2 Bento 网格
            .when_some(rec_preview_card, |el, card| {
                el.child(motion::with_bento_entrance(
                    "ov-recs",
                    epoch,
                    260,
                    p.comet_accent,
                    16.0,
                    true,
                    card,
                ))
            })
    }

    // ------------------------------------------------------------------
    // 视图 2：道具图鉴（搜索、多维筛选、分页、独立解锁/收集、详情抽屉）
    // ------------------------------------------------------------------

    fn render_items(&mut self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.state.items_view_mode;
        let unl_count = self.state.catalog.unlockables.len();
        let mode_bar = div()
            .p(px(5.))
            .rounded(px(12.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadows())
            .flex()
            .flex_row()
            .gap(px(6.))
            .children([
                (ItemsViewMode::Browse, format!("道具图鉴 ({})", self.state.catalog.items.len())),
                (ItemsViewMode::Unlockables, format!("掉落解锁 · 饰品/胶囊/卡牌/符文 ({unl_count})")),
                (ItemsViewMode::FarmingGuide, "未收集池组合速刷".to_string()),
            ].into_iter().map(|(m, label)| {
                let active = m == mode;
                div()
                    .id(SharedString::from(format!("items-mode-{m:?}")))
                    .flex_1()
                    .cursor_pointer()
                    .py(px(8.))
                    .px(px(12.))
                    .rounded(px(9.))
                    .bg(if active { p.accent } else { rgba(0x00000000) })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                    .text_color(if active { p.on_accent } else { p.text_secondary })
                    .hover(|s| if active { s } else { s.bg(p.card_hover) })
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.state.items_view_mode = m;
                        this.state.bump_motion();
                        cx.notify();
                    }))
                    .child(label)
            }));

        if mode == ItemsViewMode::Unlockables {
            return div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(mode_bar)
                .child(self.render_unlockables_view(p, cx))
                .into_any_element();
        }

        if mode == ItemsViewMode::FarmingGuide {
            return div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(mode_bar)
                .child(self.render_farming_guide_view(p, cx))
                .into_any_element();
        }

        let all_items = self.state.filtered_items_arc();
        let total = all_items.len();
        let (page_idx, total_pages) = self.state.clamp_page(total);
        let start = page_idx * self.state.page_size;
        let end = (start + self.state.page_size).min(total);
        let page_items = &all_items[start..end];

        let quality_filter = self.state.quality_filter;
        let state_filter = self.state.state_filter;
        let collected_filter = self.state.collected_filter;
        let pool_filter = self.state.pool_filter.clone();
        let page_size = self.state.page_size;
        let selected_id = self.state.selected_item_id;
        let pools = self.state.all_pools.clone();

        let epoch = self.state.motion_epoch;

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(mode_bar)
            // 筛选工具栏卡片
            .child(
                div()
                    .relative()
                    .overflow_hidden()
                    .p(px(16.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
                    // 搜索框 + 每页数量 + 重置
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(200.))
                                    .rounded(px(8.))
                                    .bg(p.input_bg)
                                    .child(Input::new(&self.search_input).cleanable(true)),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(4.))
                                    .children([24usize, 48, 96].into_iter().map(|sz| {
                                        let active = page_size == sz;
                                        self.chip(
                                            SharedString::from(format!("psz-{sz}")),
                                            format!("{sz}/页"),
                                            active,
                                            p,
                                            cx,
                                            move |this| {
                                                this.state.page_size = sz;
                                                this.state.page_index = 0;
                                            },
                                        )
                                    })),
                            )
                            .child(
                                div()
                                    .id("reset-filters")
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(px(7.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .hover(|s| s.bg(p.card_hover))
                                    .active(|s| s.bg(p.card_active))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.clear_search_and_filters(window, cx);
                                    }))
                                    .child("清空筛选"),
                            ),
                    )
                    // 效果语义标签筛选行（支持与自然语言搜索联动）
                    .child({
                        let eff_filter = self.state.effect_tag_filter;
                        let parsed_q = self.state.parsed_item_query();
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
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
                                            .w(px(42.))
                                            .child("效果"),
                                    )
                                    .child(self.chip(
                                        "ef-all".into(),
                                        "全部效果".into(),
                                        eff_filter.is_none(),
                                        p,
                                        cx,
                                        |this| {
                                            this.state.effect_tag_filter = None;
                                            this.state.page_index = 0;
                                        },
                                    ))
                                    .children(EffectTag::ALL.into_iter().map(|tag| {
                                        self.chip(
                                            SharedString::from(format!("ef-{tag:?}")),
                                            tag.label_zh().into(),
                                            eff_filter == Some(tag),
                                            p,
                                            cx,
                                            move |this| {
                                                this.state.effect_tag_filter =
                                                    if this.state.effect_tag_filter == Some(tag) {
                                                        None
                                                    } else {
                                                        Some(tag)
                                                    };
                                                this.state.page_index = 0;
                                            },
                                        )
                                    })),
                            )
                            .when(parsed_q.has_structured_intent(), |el| {
                                let mut parts = Vec::new();
                                for t in &parsed_q.tags {
                                    parts.push(t.label_zh().to_string());
                                }
                                if let Some(ty) = parsed_q.item_type {
                                    parts.push(if ty == "passive" { "被动道具" } else { "主动道具" }.into());
                                }
                                if parsed_q.prefer_locked {
                                    parts.push("优先未解锁".into());
                                }
                                if parsed_q.prefer_uncollected {
                                    parts.push("优先未收集".into());
                                }
                                el.child(
                                    div()
                                        .pl(px(48.))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(pill(
                                            &format!("语义识别：{}", parts.join(" + ")),
                                            p.info,
                                            p.info_soft,
                                        )),
                                )
                            })
                    })
                    // 品质筛选行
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
                                    .w(px(42.))
                                    .child("品质"),
                            )
                            .child(self.chip(
                                "qf-all".into(),
                                "全部".into(),
                                quality_filter == QualityFilter::All,
                                p,
                                cx,
                                |this| {
                                    this.state.quality_filter = QualityFilter::All;
                                    this.state.page_index = 0;
                                },
                            ))
                            .children((0..=4u8).rev().map(|q| {
                                self.chip(
                                    SharedString::from(format!("qf-{q}")),
                                    format!("品质 {q}"),
                                    quality_filter == QualityFilter::Exact(q),
                                    p,
                                    cx,
                                    move |this| {
                                        this.state.quality_filter = QualityFilter::Exact(q);
                                        this.state.page_index = 0;
                                    },
                                )
                            }))
                            .child(self.chip(
                                "qf-unk".into(),
                                "品质未知".into(),
                                quality_filter == QualityFilter::Unknown,
                                p,
                                cx,
                                |this| {
                                    this.state.quality_filter = QualityFilter::Unknown;
                                    this.state.page_index = 0;
                                },
                            )),
                    )
                    // 五态解锁筛选行
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .w(px(42.))
                                    .child("状态"),
                            )
                            .child(self.chip(
                                "sf-all".into(),
                                "全部状态".into(),
                                state_filter.is_none(),
                                p,
                                cx,
                                |this| {
                                    this.state.state_filter = None;
                                    this.state.page_index = 0;
                                },
                            ))
                            .children(
                                [
                                    ItemState::Locked,
                                    ItemState::UnlockedUncollected,
                                    ItemState::UnlockedCollected,
                                    ItemState::DefaultUnlocked,
                                    ItemState::PendingVerification,
                                ]
                                .into_iter()
                                .map(|st| {
                                    self.chip(
                                        SharedString::from(format!("sf-{st:?}")),
                                        st.display_zh().into(),
                                        state_filter == Some(st),
                                        p,
                                        cx,
                                        move |this| {
                                            this.state.state_filter = Some(st);
                                            this.state.page_index = 0;
                                        },
                                    )
                                }),
                            ),
                    )
                    // 独立收集状态筛选行
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .w(px(42.))
                                    .child("收集"),
                            )
                            .child(self.chip(
                                "cf-all".into(),
                                "全部".into(),
                                collected_filter == CollectedFilter::All,
                                p,
                                cx,
                                |this| {
                                    this.state.collected_filter = CollectedFilter::All;
                                    this.state.page_index = 0;
                                },
                            ))
                            .child(self.chip(
                                "cf-yes".into(),
                                "已收集".into(),
                                collected_filter == CollectedFilter::Collected,
                                p,
                                cx,
                                |this| {
                                    this.state.collected_filter = CollectedFilter::Collected;
                                    this.state.page_index = 0;
                                },
                            ))
                            .child(self.chip(
                                "cf-no".into(),
                                "未收集".into(),
                                collected_filter == CollectedFilter::Uncollected,
                                p,
                                cx,
                                |this| {
                                    this.state.collected_filter = CollectedFilter::Uncollected;
                                    this.state.page_index = 0;
                                },
                            )),
                    )
                    // 道具池筛选行（展示全部道具池）
                    .when(!pools.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .w(px(42.))
                                        .child("道具池"),
                                )
                                .child(self.chip(
                                    "pf-all".into(),
                                    "全部池".into(),
                                    pool_filter.is_none(),
                                    p,
                                    cx,
                                    |this| {
                                        this.state.pool_filter = None;
                                        this.state.page_index = 0;
                                    },
                                ))
                                .children(pools.into_iter().map(|pool| {
                                    let active = pool_filter.as_deref() == Some(pool.as_str());
                                    let pool_val = pool.clone();
                                    self.chip(
                                        SharedString::from(format!("pf-{pool}")),
                                        pool,
                                        active,
                                        p,
                                        cx,
                                        move |this| {
                                            this.state.pool_filter = Some(pool_val.clone());
                                            this.state.page_index = 0;
                                        },
                                    )
                                })),
                        )
                    }),
            )
            // 结果统计与当前页摘要
            .child(
                div()
                    .px(px(4.))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(format!(
                                "共匹配 {total} 件道具 · 当前显示 {}–{} 条（点击任意卡片查看详情与来源）",
                                if total == 0 { 0 } else { start + 1 },
                                end
                            )),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!(
                                "本机图标缓存 {}/{}",
                                self.state.icon_count_present,
                                self.state.catalog.items.len()
                            )),
                    ),
            )
            // 道具卡片列表（双列网格感布局 + 柔和错峰上浮入场）
            .when(page_items.is_empty(), |el| {
                el.child(
                    div()
                        .p(px(36.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(p.text_muted)
                        .child("没有符合当前筛选条件的道具，请尝试清空筛选或更换关键词。"),
                )
            })
            .when(!page_items.is_empty(), |el| {
                el.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .children(page_items.chunks(2).enumerate().map(|(ridx, pair)| {
                            let row = div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .flex_row()
                                .gap(px(10.))
                                .children(pair.iter().map(|item| {
                                    self.render_item_card(
                                        item,
                                        selected_id == Some(item.id),
                                        p,
                                        cx,
                                    )
                                }))
                                .when(pair.len() == 1, |row| row.child(div().flex_1().min_w_0()));
                            motion::with_bento_entrance(
                                SharedString::from(format!("items-row-{page_idx}-{ridx}")),
                                epoch,
                                ((ridx as u64) * 25).min(150),
                                p.comet_accent,
                                14.0,
                                false,
                                row,
                            )
                        })),
                )
            })
            // 分页栏
            .child(self.render_pagination(page_idx, total_pages, total, p, cx))
            .into_any_element()
    }

    fn render_item_card(
        &self,
        item: &DisplayItem,
        selected: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let item_id = item.id;
        let (q_fg, q_bg) = p.quality_colors(item.quality);

        let icon_el: AnyElement = if let Some(image) = self.state.item_image(item.id) {
            div()
                .w(px(48.))
                .h(px(48.))
                .flex_shrink_0()
                .rounded(px(10.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(img(image).w(px(38.)).h(px(38.)).object_fit(ObjectFit::Contain))
                .into_any_element()
        } else {
            // 缺图占位：优雅展示编号与名称首字
            div()
                .w(px(48.))
                .h(px(48.))
                .flex_shrink_0()
                .rounded(px(10.))
                .bg(q_bg)
                .border_1()
                .border_color(p.border_strong)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(1.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(q_fg)
                        .child(format!("C{}", item.id)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .truncate()
                        .child(short_name_glyph(&item.name_zh)),
                )
                .into_any_element()
        };

        div()
            .id(SharedString::from(format!("item-card-{item_id}")))
            .flex_1()
            .min_w_0()
            .cursor_pointer()
            .p(px(13.))
            .rounded(px(14.))
            .bg(if selected { p.card_selected } else { p.card })
            .border_1()
            .border_color(if selected { p.accent } else { p.border })
            .shadow(p.card_shadows())
            .hover(|s| {
                if selected {
                    s
                } else {
                    s.bg(p.card_hover).border_color(p.border_strong)
                }
            })
            .active(|s| s.bg(p.card_active))
            .on_click(cx.listener(move |this, _, _w, cx| {
                this.state.selected_item_id = Some(item_id);
                cx.notify();
            }))
            .flex()
            .flex_row()
            .gap(px(12.))
            .child(icon_el)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    // 标题行：中文名 + 英文名 + 品质徽章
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
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .truncate()
                                            .child(item.name_zh.clone()),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .truncate()
                                            .child(format!("C{} · {}", item.id, item.name_en)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .child(pill(Palette::quality_label(item.quality), q_fg, q_bg)),
                            ),
                    )
                    // 简约版道具效果介绍（直接在卡片内展示）
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .line_height(relative(1.45))
                            .child(brief_item_effect(&item.effect_zh)),
                    )
                    // 底部弱化解锁提示（单行截断）
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_xs()
                            .text_color(p.text_muted)
                            .truncate()
                            .child(format_unlock_hint(&item.unlock_method_zh)),
                    ),
            )
    }

    fn render_pagination(
        &self,
        page_idx: usize,
        total_pages: usize,
        total_items: usize,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let win_start = page_idx.saturating_sub(2);
        let win_end = (win_start + 5).min(total_pages);
        let win_start = win_end.saturating_sub(5);

        div()
            .p(px(12.))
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
            .gap(px(8.))
            .child(
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(format!("第 {} / {} 页 · 共 {total_items} 条", page_idx + 1, total_pages)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .child(self.page_btn("pg-first", "首页", page_idx == 0, 0, p, cx))
                    .child(self.page_btn(
                        "pg-prev",
                        "上一页",
                        page_idx == 0,
                        page_idx.saturating_sub(1),
                        p,
                        cx,
                    ))
                    .children((win_start..win_end).map(|i| {
                        let active = i == page_idx;
                        div()
                            .id(SharedString::from(format!("pg-{i}")))
                            .flex_shrink_0()
                            .cursor_pointer()
                            .min_w(px(28.))
                            .h(px(28.))
                            .px(px(6.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(if active {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .bg(if active { p.accent } else { p.card_alt })
                            .border_1()
                            .border_color(if active { p.accent } else { p.border })
                            .text_color(if active {
                                p.on_accent
                            } else {
                                p.text_secondary
                            })
                            .hover(|s| if active { s } else { s.bg(p.card_hover) })
                            .active(|s| if active { s } else { s.bg(p.card_active) })
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                if this.state.page_index != i {
                                    this.state.page_index = i;
                                    this.state.bump_motion();
                                }
                                cx.notify();
                            }))
                            .child(format!("{}", i + 1))
                    }))
                    .child(self.page_btn(
                        "pg-next",
                        "下一页",
                        page_idx + 1 >= total_pages,
                        (page_idx + 1).min(total_pages - 1),
                        p,
                        cx,
                    ))
                    .child(self.page_btn(
                        "pg-last",
                        "末页",
                        page_idx + 1 >= total_pages,
                        total_pages - 1,
                        p,
                        cx,
                    )),
            )
    }

    fn page_btn(
        &self,
        id: &'static str,
        label: &'static str,
        disabled: bool,
        target: usize,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .flex_shrink_0()
            .whitespace_nowrap()
            .h(px(28.))
            .px(px(10.))
            .rounded(px(6.))
            .bg(p.card_alt)
            .border_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .text_color(if disabled { p.text_muted } else { p.text })
            .cursor(if disabled {
                CursorStyle::Arrow
            } else {
                CursorStyle::PointingHand
            })
            .when(!disabled, |el| {
                el.hover(|s| s.bg(p.card_hover))
                    .active(|s| s.bg(p.card_active))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        if this.state.page_index != target {
                            this.state.page_index = target;
                            this.state.bump_motion();
                        }
                        cx.notify();
                    }))
            })
            .child(label)
    }

    /// 居中道具详情弹窗（点击卡片打开）。
    fn render_item_detail_modal(
        &self,
        item: &DisplayItem,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (q_fg, q_bg) = p.quality_colors(item.quality);
        let icon_el: AnyElement = if let Some(image) = self.state.item_image(item.id) {
            div()
                .w(px(76.))
                .h(px(76.))
                .flex_shrink_0()
                .rounded(px(12.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border_strong)
                .flex()
                .items_center()
                .justify_center()
                .child(img(image).w(px(64.)).h(px(64.)).object_fit(ObjectFit::Contain))
                .into_any_element()
        } else {
            div()
                .w(px(76.))
                .h(px(76.))
                .flex_shrink_0()
                .rounded(px(12.))
                .bg(q_bg)
                .border_1()
                .border_color(p.border_strong)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(q_fg)
                        .child(format!("C{}", item.id)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(short_name_glyph(&item.name_zh)),
                )
                .into_any_element()
        };

        let effect_lines: Vec<String> = item
            .effect_zh
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();

        let panel = div()
            .id("detail-panel")
            .w(px(720.))
            .max_w_full()
            .max_h(px(540.))
            .rounded(px(18.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
            .shadow(p.modal_shadows())
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_click(|_, _, cx| {
                cx.stop_propagation();
            })
            .child(motion::vektor_top_rim(0.0, p.comet_accent, 18.0))
                    // 固定头部
                    .child(
                        div()
                            .flex_shrink_0()
                            .px(px(22.))
                            .py(px(18.))
                            .bg(p.topbar)
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_muted)
                                            .child(format!("道具介绍 · C{}", item.id)),
                                    )
                                    .child(
                                        div()
                                            .id("close-detail")
                                            .cursor_pointer()
                                            .px(px(12.))
                                            .py(px(4.))
                                            .rounded(px(6.))
                                            .bg(p.card)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .hover(|s| s.bg(p.card_hover))
                                            .active(|s| s.bg(p.card_active))
                                            .on_click(cx.listener(|this, _, _w, cx| {
                                                this.state.selected_item_id = None;
                                                cx.notify();
                                            }))
                                            .child("关闭"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(16.))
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
                                                    .gap(px(10.))
                                                    .child(
                                                        div()
                                                            .text_xl()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(p.text)
                                                            .child(item.name_zh.clone()),
                                                    )
                                                    .child(pill(
                                                        Palette::quality_label(item.quality),
                                                        q_fg,
                                                        q_bg,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(p.text_muted)
                                                    .child(format!("{} · C{}", item.name_en, item.id)),
                                            ),
                                    ),
                            ),
                    )
                    // 可滚动正文
                    .child(
                        div()
                            .id("detail-body-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p(px(22.))
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            // 1. 解锁与收集状态行（含成就 ID）
                            .child(
                                div()
                                    .p(px(12.))
                                    .rounded(px(10.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .when_some(item.state, |el, st| {
                                        let (fg, bg) = p.state_colors(st);
                                        let raw_unlock = match item.unlocked {
                                            Some(true) => ("原始解锁: 已解锁", p.success, p.success_soft),
                                            Some(false) => ("原始解锁: 未解锁", p.danger, p.danger_soft),
                                            None => ("原始解锁: 未知", p.text_muted, p.neutral_soft),
                                        };
                                        el.child(pill(st.display_zh(), fg, bg))
                                            .child(pill(raw_unlock.0, raw_unlock.1, raw_unlock.2))
                                            .child(if item.collected == Some(true) {
                                                pill("图鉴已收集", p.success, p.success_soft)
                                            } else {
                                                pill("图鉴未收集", p.text_muted, p.neutral_soft)
                                            })
                                    })
                                    .when(item.state.is_none(), |el| {
                                        el.child(if item.default_unlocked {
                                            pill("初始可用", p.neutral, p.neutral_soft)
                                        } else {
                                            pill("未加载存档", p.text_muted, p.neutral_soft)
                                        })
                                    })
                                    .when_some(item.achievement_id, |el, aid| {
                                        el.child(pill(&format!("成就 #{aid}"), p.info, p.info_soft))
                                    })
                                    .when(
                                        self.state.active_save_path.is_some()
                                            && item.achievement_id.is_some()
                                            && item.unlocked == Some(false),
                                        |el| {
                                            let unlock_id = item.id;
                                            let is_running = self.state.isaac_running;
                                            el.child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "detail-quick-unlock-{unlock_id}"
                                                    )))
                                                    .cursor(if is_running {
                                                        CursorStyle::Arrow
                                                    } else {
                                                        CursorStyle::PointingHand
                                                    })
                                                    .px(px(12.))
                                                    .py(px(4.))
                                                    .rounded(px(999.))
                                                    .bg(if is_running {
                                                        p.neutral_soft
                                                    } else {
                                                        p.accent
                                                    })
                                                    .border_1()
                                                    .border_color(if is_running {
                                                        p.border
                                                    } else {
                                                        p.accent
                                                    })
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(if is_running {
                                                        p.text_muted
                                                    } else {
                                                        p.on_accent
                                                    })
                                                    .when(!is_running, |b| {
                                                        b.hover(|s| s.bg(p.accent_hover))
                                                            .active(|s| s.bg(p.accent_hover))
                                                    })
                                                    .on_click(cx.listener(
                                                        move |this, _, _w, cx| {
                                                            match this
                                                                .state
                                                                .quick_unlock_item(unlock_id)
                                                            {
                                                                Ok(msg) => {
                                                                    this.show_toast(true, msg, cx);
                                                                }
                                                                Err(err) => {
                                                                    this.show_toast(false, err, cx);
                                                                }
                                                            }
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(if is_running {
                                                        "请先关闭游戏后解锁"
                                                    } else {
                                                        "⚡ 一键解锁道具（自动备份）"
                                                    }),
                                            )
                                        },
                                    ),
                            )
                            // 2. 物品介绍（五彩语义化词条着色，自适应明暗主题）
                            .child(
                                div()
                                    .p(px(14.))
                                    .rounded(px(10.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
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
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text_muted)
                                                    .child("物品介绍"),
                                            )
                                            .when_some(
                                                effect_lines
                                                    .first()
                                                    .filter(|l| {
                                                        l.starts_with("类型：")
                                                            || l.starts_with("类型:")
                                                    })
                                                    .cloned(),
                                                |el, type_line| {
                                                    let (tfg, tbg, ticon) =
                                                        item_type_badge_style(&type_line, p.dark);
                                                    el.child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .px(px(9.))
                                                            .py(px(3.))
                                                            .rounded(px(999.))
                                                            .bg(tbg)
                                                            .border_1()
                                                            .border_color(tfg)
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(tfg)
                                                            .child(format!("{ticon} {type_line}")),
                                                    )
                                                },
                                            ),
                                    )
                                    .when(effect_lines.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_sm()
                                                .text_color(p.text_muted)
                                                .child("暂无中文效果描述，可点击下方链接查看灰机 Wiki 完整词条。"),
                                        )
                                    })
                                    .children(
                                        effect_lines
                                            .into_iter()
                                            .enumerate()
                                            .filter(|(idx, l)| {
                                                !(*idx == 0
                                                    && (l.starts_with("类型：")
                                                        || l.starts_with("类型:")))
                                            })
                                            .map(|(_, line)| {
                                                let clean = strip_bullet_prefix(&line);
                                                let (fg, bg, bar, icon) =
                                                    semantic_clause_style(clean, p.dark);
                                                div()
                                                    .w_full()
                                                    .min_w_0()
                                                    .rounded(px(8.))
                                                    .bg(bg)
                                                    .overflow_hidden()
                                                    .flex()
                                                    .flex_row()
                                                    .items_stretch()
                                                    .child(
                                                        div()
                                                            .w(px(3.))
                                                            .flex_shrink_0()
                                                            .bg(bar),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .px(px(10.))
                                                            .py(px(7.))
                                                            .flex()
                                                            .flex_row()
                                                            .items_start()
                                                            .gap(px(7.))
                                                            .child(
                                                                div()
                                                                    .flex_shrink_0()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(fg)
                                                                    .child(icon),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .text_sm()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(fg)
                                                                    .child(clean.to_string()),
                                                            ),
                                                    )
                                            }),
                                    ),
                            )
                            // 3. 解锁条件与所属道具池
                            .child(detail_section(
                                "解锁条件",
                                &format!(
                                    "{}{}",
                                    item.unlock_method_zh,
                                    item.achievement_id
                                        .map(|id| format!("\n对应成就编号：{id}"))
                                        .unwrap_or_default()
                                ),
                                p,
                            ))
                            .when(!item.pools.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.text_muted)
                                                .child("所属道具池"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .gap(px(6.))
                                                .children(item.pools.iter().map(|pool| {
                                                    pill(pool, p.text_secondary, p.card_alt)
                                                })),
                                        ),
                                )
                            })
                            .when(!item.verification_note.is_empty(), |el| {
                                el.child(detail_section("核实备注", &item.verification_note, p))
                            })
                            // 4. Wiki 突出入口与其他数据来源
                            .child(
                                div()
                                    .p(px(14.))
                                    .rounded(px(10.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_muted)
                                            .child("百科词条与数据来源"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .gap(px(8.))
                                            .child({
                                                let g_wiz = GoalRef::Item(item.id);
                                                div()
                                                    .id("modal-item-wizard")
                                                    .cursor_pointer()
                                                    .px(px(12.))
                                                    .py(px(7.))
                                                    .rounded(px(8.))
                                                    .bg(p.card)
                                                    .border_1()
                                                    .border_color(p.border_strong)
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                                        cx.stop_propagation();
                                                        this.state.open_goal_wizard_for(g_wiz.clone());
                                                        cx.notify();
                                                    }))
                                                    .child("反查解锁前置链 →")
                                            })
                                            .child({
                                                let g_pin = GoalRef::Item(item.id);
                                                let pinned = self.state.is_goal_pinned(&g_pin);
                                                div()
                                                    .id("modal-item-pin")
                                                    .cursor_pointer()
                                                    .px(px(12.))
                                                    .py(px(7.))
                                                    .rounded(px(8.))
                                                    .bg(if pinned { p.warning_soft } else { p.card })
                                                    .border_1()
                                                    .border_color(if pinned { p.warning } else { p.border_strong })
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(if pinned { p.warning } else { p.text })
                                                    .hover(|s| s.bg(p.card_hover))
                                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                                        cx.stop_propagation();
                                                        this.state.toggle_pin_goal(g_pin.clone());
                                                        cx.notify();
                                                    }))
                                                    .child(if pinned {
                                                        "已置顶到悬浮窗（点击取消）"
                                                    } else {
                                                        "置顶目标到悬浮窗"
                                                    })
                                            }),
                                    )
                                    .when_some(item.huiji_page.clone(), |el, page_url| {
                                        let label = format!(
                                            "在浏览器打开灰机 Wiki 完整词条 (C{}) ↗",
                                            item.id
                                        );
                                        let u = page_url.clone();
                                        el.child(
                                            div()
                                                .id("src-link-huiji-page")
                                                .cursor_pointer()
                                                .px(px(14.))
                                                .py(px(10.))
                                                .rounded(px(8.))
                                                .bg(p.accent)
                                                .shadow(p.card_shadows())
                                                .hover(|s| s.bg(p.accent_hover))
                                                .active(|s| s.bg(p.accent_hover))
                                                .on_click(move |_, _, cx| {
                                                    cx.stop_propagation();
                                                    open_external(&u);
                                                })
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.on_accent)
                                                        .child(label),
                                                ),
                                        )
                                    })
                                    .when(!item.sources.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .gap(px(8.))
                                                .children(item.sources.iter().enumerate().map(
                                                    |(idx, (lbl, url))| {
                                                        let u = url.clone();
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "src-link-{idx}"
                                                            )))
                                                            .cursor_pointer()
                                                            .px(px(10.))
                                                            .py(px(6.))
                                                            .rounded(px(7.))
                                                            .bg(p.card)
                                                            .border_1()
                                                            .border_color(p.border_strong)
                                                            .hover(|s| {
                                                                s.bg(p.card_hover)
                                                                    .border_color(p.accent)
                                                            })
                                                            .active(|s| s.bg(p.card_active))
                                                            .on_click(move |_, _, cx| {
                                                                cx.stop_propagation();
                                                                open_external(&u);
                                                            })
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.accent)
                                                            .child(format!("{lbl} ↗"))
                                                    },
                                                )),
                                        )
                                    }),
                            ),
                    );

        div()
            .id("detail-backdrop")
            .absolute()
            .inset_0()
            .bg(p.scrim)
            .flex()
            .items_center()
            .justify_center()
            .p(px(28.))
            .on_click(cx.listener(|this, _, _w, cx| {
                this.state.selected_item_id = None;
                cx.notify();
            }))
            .child(motion::with_modal_entrance(
                SharedString::from(format!("modal-item-{}", item.id)),
                panel,
            ))
    }

    // ------------------------------------------------------------------
    // 视图 3：角色与 12 项通关标记
    // ------------------------------------------------------------------

    fn render_characters(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let cf = self.state.char_filter;
        let selected_cid = self.state.selected_character_id;
        let has_save = self.state.report.is_some();

        let (total_chars, regular_chars, tainted_chars) = if let Some(rep) = &self.state.report {
            let total = rep.characters.len();
            let reg = rep.characters.iter().filter(|c| !c.is_tainted).count();
            (total, reg, total.saturating_sub(reg))
        } else {
            let total = self.state.catalog.characters.len();
            let reg = self.state.catalog.characters.iter().filter(|c| !c.is_tainted).count();
            (total, reg, total.saturating_sub(reg))
        };

        let rows: Vec<(
            u32,
            String,
            String,
            bool,
            Option<bool>,
            Option<u32>,
            String,
            Vec<(MarkKind, MarkCompletion)>,
            usize,
        )> = if let Some(rep) = &self.state.report {
            rep.characters
                .iter()
                .filter(|c| match cf {
                    CharacterFilter::All => true,
                    CharacterFilter::Regular => !c.is_tainted,
                    CharacterFilter::Tainted => c.is_tainted,
                })
                .map(|c| {
                    let marks = MarkKind::ALL_POST_IT
                        .iter()
                        .map(|&mk| {
                            (
                                mk,
                                c.marks.get(&mk).copied().unwrap_or(MarkCompletion::NotBeaten),
                            )
                        })
                        .collect();
                    (
                        c.id,
                        c.name_zh.clone(),
                        c.name_en.clone(),
                        c.is_tainted,
                        c.unlocked,
                        c.unlock_achievement_id,
                        c.unlock_method_zh.clone(),
                        marks,
                        c.hard_count,
                    )
                })
                .collect()
        } else {
            self.state
                .catalog
                .characters
                .iter()
                .filter(|c| match cf {
                    CharacterFilter::All => true,
                    CharacterFilter::Regular => !c.is_tainted,
                    CharacterFilter::Tainted => c.is_tainted,
                })
                .map(|c| {
                    let marks = MarkKind::ALL_POST_IT
                        .iter()
                        .map(|&mk| (mk, MarkCompletion::NotBeaten))
                        .collect();
                    (
                        c.id,
                        c.name_zh.clone(),
                        c.name_en.clone(),
                        c.is_tainted,
                        None,
                        c.unlock_achievement_id,
                        c.unlock_method_zh.clone(),
                        marks,
                        0,
                    )
                })
                .collect()
        };

        let selected_row = rows.iter().find(|r| Some(r.0) == selected_cid).cloned();

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .relative()
                    .overflow_hidden()
                    .p(px(14.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(self.char_filter_chip(
                                "char-filter-all",
                                format!("全部 {total_chars}"),
                                CharacterFilter::All,
                                cf,
                                p,
                                cx,
                            ))
                            .child(self.char_filter_chip(
                                "cf-reg",
                                format!("表角色 {regular_chars}"),
                                CharacterFilter::Regular,
                                cf,
                                p,
                                cx,
                            ))
                            .child(self.char_filter_chip(
                                "cf-tnt",
                                format!("堕化角色 {tainted_chars}"),
                                CharacterFilter::Tainted,
                                cf,
                                p,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(12.))
                            .child(legend_dot("困难标记", p.danger, p))
                            .child(legend_dot("普通标记", p.warning, p))
                            .child(legend_dot("未达成", p.text_muted, p)),
                    ),
            )
            // 选中角色置顶详情卡（点击下方任意角色立即在顶部刷新，不再沉底 2000px）
            .when_some(selected_row, |el, (cid, name_zh, name_en, tainted, _u, aid, method, marks, hc)| {
                let big_avatar: AnyElement = if let Some(image) = self.state.char_image(cid) {
                    div()
                        .w(px(52.))
                        .h(px(52.))
                        .flex_shrink_0()
                        .rounded(px(12.))
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(p.border_strong)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(img(image).w(px(44.)).h(px(44.)).object_fit(ObjectFit::Contain))
                        .into_any_element()
                } else {
                    div()
                        .w(px(52.))
                        .h(px(52.))
                        .flex_shrink_0()
                        .rounded(px(12.))
                        .bg(if tainted { p.accent_soft } else { p.info_soft })
                        .border_1()
                        .border_color(p.border_strong)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if tainted { p.accent } else { p.info })
                        .child(short_name_glyph(&name_zh))
                        .into_any_element()
                };

                let detail_card = div()
                    .w_full()
                    .p(px(18.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap(px(14.))
                            .child(big_avatar)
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
                                                            .child(format!("{name_zh} ({name_en}) · 角色 #{cid}")),
                                                    )
                                                    .child(if tainted {
                                                        motion::vektor_status_pill("堕化角色", p.accent, p.accent_soft, p.accent)
                                                    } else {
                                                        motion::vektor_status_pill("表角色", p.info, p.info_soft, p.info)
                                                    }),
                                            )
                                            .child(motion::vektor_status_pill(
                                                format!("HARD {hc}/12"),
                                                if hc == 12 { p.success } else { p.accent },
                                                if hc == 12 { p.success_soft } else { p.accent_soft },
                                                if hc == 12 { p.success } else { p.accent },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .line_height(relative(1.5))
                                            .child(character_intro_zh(cid)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(format!(
                                                "解锁方式：{method}{}",
                                                aid.map(|id| format!("（成就编号 {id}）")).unwrap_or_default()
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .children(marks.chunks(6).map(|chunk| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.))
                                    .children(chunk.iter().map(|&(mk, status)| {
                                        let (fg, bg) = p.mark_colors(status);
                                        let st_lbl = match status {
                                            MarkCompletion::Hard => "困难",
                                            MarkCompletion::Normal => "普通",
                                            MarkCompletion::NotBeaten => "未完成",
                                        };
                                        let boss_img = self.state.boss_image(mk);
                                        let dim = status == MarkCompletion::NotBeaten;
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .px(px(8.))
                                            .py(px(5.))
                                            .rounded(px(8.))
                                            .bg(bg)
                                            .border_1()
                                            .border_color(if dim { p.border } else { fg })
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(5.))
                                            .text_xs()
                                            .font_weight(if status == MarkCompletion::Hard {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(fg)
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(5.))
                                                    .when_some(boss_img, |d, im| {
                                                        d.child(
                                                            div()
                                                                .w(px(18.))
                                                                .h(px(18.))
                                                                .flex_shrink_0()
                                                                .opacity(if dim { 0.45 } else { 1.0 })
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .child(
                                                                    img(im)
                                                                        .w(px(18.))
                                                                        .h(px(18.))
                                                                        .object_fit(ObjectFit::Contain),
                                                                ),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .child(mark_short_zh(mk)),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_size(px(10.))
                                                    .child(st_lbl),
                                            )
                                    }))
                            })),
                    );

                el.child(motion::with_bento_entrance(
                    SharedString::from(format!("char-detail-{cid}")),
                    self.state.motion_epoch,
                    0,
                    p.comet_accent,
                    16.0,
                    true,
                    detail_card,
                ))
            })
            // 角色矩阵卡片列表（含 36×36 真实头像）
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(rows.into_iter().map(|(cid, name_zh, name_en, tainted, unlocked, _aid, _method, marks, hard_count)| {
                        let is_sel = selected_cid == Some(cid);
                        let avatar: AnyElement = if let Some(image) = self.state.char_image(cid) {
                            div()
                                .w(px(36.))
                                .h(px(36.))
                                .flex_shrink_0()
                                .rounded(px(9.))
                                .bg(p.card_alt)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(img(image).w(px(30.)).h(px(30.)).object_fit(ObjectFit::Contain))
                                .into_any_element()
                        } else {
                            div()
                                .w(px(36.))
                                .h(px(36.))
                                .flex_shrink_0()
                                .rounded(px(9.))
                                .bg(if tainted { p.accent_soft } else { p.info_soft })
                                .border_1()
                                .border_color(p.border_strong)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(if tainted { p.accent } else { p.info })
                                .child(short_name_glyph(&name_zh))
                                .into_any_element()
                        };

                        div()
                            .id(SharedString::from(format!("char-row-{cid}")))
                            .cursor_pointer()
                            .px(px(13.))
                            .py(px(10.))
                            .rounded(px(14.))
                            .bg(if is_sel { p.card_selected } else { p.card })
                            .border_1()
                            .border_color(if is_sel { p.accent } else { p.border })
                            .shadow(p.card_shadows())
                            .hover(|s| if is_sel { s } else { s.bg(p.card_hover).border_color(p.border_strong) })
                            .active(|s| s.bg(p.card_active))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                this.state.selected_character_id = Some(cid);
                                cx.notify();
                            }))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(11.))
                            .child(avatar)
                            .child(
                                div()
                                    .w(px(155.))
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(name_zh),
                                            )
                                            .child(if tainted {
                                                pill("里", p.accent, p.accent_soft)
                                            } else {
                                                pill("表", p.info, p.info_soft)
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .truncate()
                                            .child(format!(
                                                "{name_en} · {}",
                                                match (has_save, unlocked) {
                                                    (true, Some(true)) => "已解锁",
                                                    (true, Some(false)) => "未解锁",
                                                    (true, None) => "待核实",
                                                    (false, _) => "未加载存档",
                                                }
                                            )),
                                    ),
                            )
                            // 12 项通关标记紧凑徽章行
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(4.))
                                    .children(marks.into_iter().map(|(mk, status)| {
                                        let (fg, bg) = p.mark_colors(status);
                                        let boss_img = self.state.boss_image(mk);
                                        let dim = status == MarkCompletion::NotBeaten;
                                        div()
                                            .flex_shrink_0()
                                            .whitespace_nowrap()
                                            .px(px(6.))
                                            .py(px(3.))
                                            .rounded(px(6.))
                                            .bg(bg)
                                            .border_1()
                                            .border_color(if dim { p.border } else { fg })
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(4.))
                                            .text_xs()
                                            .font_weight(if status == MarkCompletion::Hard {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(fg)
                                            .when_some(boss_img, |d, im| {
                                                d.child(
                                                    div()
                                                        .w(px(18.))
                                                        .h(px(18.))
                                                        .flex_shrink_0()
                                                        .opacity(if dim { 0.42 } else { 1.0 })
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(
                                                            img(im)
                                                                .w(px(18.))
                                                                .h(px(18.))
                                                                .object_fit(ObjectFit::Contain),
                                                        ),
                                                )
                                            })
                                            .child(mark_short_zh(mk))
                                    })),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .w(px(58.))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_right()
                                    .text_color(if hard_count == 12 {
                                        p.success
                                    } else {
                                        p.text_secondary
                                    })
                                    .child(format!("{hard_count}/12")),
                            )
                    })),
            )
    }

    fn char_filter_chip(
        &self,
        id: &'static str,
        label: String,
        value: CharacterFilter,
        current: CharacterFilter,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.chip(id.into(), label, current == value, p, cx, move |this| {
            this.state.char_filter = value;
        })
    }

    // ------------------------------------------------------------------
    // 视图 4：成就进度
    // ------------------------------------------------------------------

    fn render_achievements(&mut self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.state.ach_view_mode;
        let ch_done = self
            .state
            .report
            .as_ref()
            .map(|r| r.challenges_completed_count)
            .unwrap_or(0);
        let mode_bar = div()
            .p(px(5.))
            .rounded(px(12.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadows())
            .flex()
            .flex_row()
            .gap(px(6.))
            .children([
                (
                    AchViewMode::Achievements,
                    format!("成就进度 ({})", self.state.catalog.achievements.len()),
                ),
                (
                    AchViewMode::Challenges,
                    format!("45 项挑战进度 ({ch_done}/45)"),
                ),
            ].into_iter().map(|(m, label)| {
                let active = m == mode;
                div()
                    .id(SharedString::from(format!("ach-mode-{m:?}")))
                    .flex_1()
                    .cursor_pointer()
                    .py(px(8.))
                    .px(px(12.))
                    .rounded(px(9.))
                    .bg(if active { p.accent } else { rgba(0x00000000) })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                    .text_color(if active { p.on_accent } else { p.text_secondary })
                    .hover(|s| if active { s } else { s.bg(p.card_hover) })
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.state.ach_view_mode = m;
                        this.state.bump_motion();
                        cx.notify();
                    }))
                    .child(label)
            }));

        if mode == AchViewMode::Challenges {
            return div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(mode_bar)
                .child(self.render_challenges_view(p, cx))
                .into_any_element();
        }

        let kw = self.state.ach_search_query.trim().to_ascii_lowercase();
        let af = self.state.ach_filter;
        let snap = self.state.active_snapshot.as_ref();
        let has_save = snap.is_some();

        let filtered: Vec<_> = self
            .state
            .catalog
            .achievements
            .iter()
            .filter(|a| {
                let unlocked = snap.map(|s| s.is_achievement_unlocked(a.id));
                let st_ok = match af {
                    AchievementFilter::All => true,
                    AchievementFilter::Unlocked => unlocked == Some(true),
                    AchievementFilter::Locked => unlocked == Some(false),
                };
                let kw_ok = kw.is_empty()
                    || a.name_zh.to_ascii_lowercase().contains(&kw)
                    || a.name_en
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&kw)
                    || a.unlock_method_zh.to_ascii_lowercase().contains(&kw)
                    || a.id.to_string().contains(&kw);
                st_ok && kw_ok
            })
            .collect();

        let total = filtered.len();
        let per_page = 30usize;
        let total_pages = total.div_ceil(per_page).max(1);
        let page = self.state.ach_page_index.min(total_pages - 1);
        let start = page * per_page;
        let end = (start + per_page).min(total);
        let page_rows: Vec<_> = filtered[start..end]
            .iter()
            .map(|a| {
                let reward_img: Option<Arc<Image>> = self
                    .state
                    .catalog
                    .items
                    .iter()
                    .find(|it| it.achievement_id == Some(a.id))
                    .and_then(|it| self.state.item_image(it.id))
                    .or_else(|| {
                        self.state
                            .catalog
                            .characters
                            .iter()
                            .find(|c| c.unlock_achievement_id == Some(a.id))
                            .and_then(|c| self.state.char_image(c.id))
                    })
                    .or_else(|| {
                        self.state
                            .catalog
                            .unlockables
                            .iter()
                            .find(|u| u.achievement_id == Some(a.id))
                            .and_then(|u| {
                                self.state.unlockable_image(&u.id, u.category, u.numeric_id)
                            })
                    });
                (
                    (*a).clone(),
                    snap.map(|s| s.is_achievement_unlocked(a.id)),
                    reward_img,
                )
            })
            .collect();
        drop(filtered);
        self.state.ach_page_index = page;

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(mode_bar)
            .child(
                div()
                    .relative()
                    .overflow_hidden()
                    .p(px(14.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(200.))
                            .rounded(px(8.))
                            .bg(p.input_bg)
                            .child(Input::new(&self.ach_search_input).cleanable(true)),
                    )
                    .child(self.chip(
                        "af-all".into(),
                        "全部".into(),
                        af == AchievementFilter::All,
                        p,
                        cx,
                        |this| {
                            this.state.ach_filter = AchievementFilter::All;
                            this.state.ach_page_index = 0;
                        },
                    ))
                    .child(self.chip(
                        "af-yes".into(),
                        "已解锁".into(),
                        af == AchievementFilter::Unlocked,
                        p,
                        cx,
                        |this| {
                            this.state.ach_filter = AchievementFilter::Unlocked;
                            this.state.ach_page_index = 0;
                        },
                    ))
                    .child(self.chip(
                        "af-no".into(),
                        "未解锁".into(),
                        af == AchievementFilter::Locked,
                        p,
                        cx,
                        |this| {
                            this.state.ach_filter = AchievementFilter::Locked;
                            this.state.ach_page_index = 0;
                        },
                    )),
            )
            .when(page_rows.is_empty(), |el| {
                el.child(
                    div()
                        .p(px(32.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_sm()
                                .text_color(p.text_secondary)
                                .child(if !has_save && af != AchievementFilter::All {
                                    "当前未加载存档，无法按「已解锁 / 未解锁」筛选成就。请先在左侧选择存档槽，或直接拖入 / 选择 .dat 存档文件。"
                                } else {
                                    "没有符合当前搜索或筛选条件的成就。"
                                }),
                        )
                        .when(!has_save && af != AchievementFilter::All, |box_el| {
                            box_el.child(
                                div()
                                    .id("ach-empty-import")
                                    .cursor_pointer()
                                    .px(px(14.))
                                    .py(px(7.))
                                    .rounded(px(7.))
                                    .bg(p.accent)
                                    .shadow(p.card_shadows())
                                    .hover(|s| s.bg(p.accent_hover))
                                    .active(|s| s.bg(p.accent_hover))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.on_accent)
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.open_file_picker(cx);
                                    }))
                                    .child("选择或拖入 DAT 存档"),
                            )
                        }),
                )
            })
            .when(!page_rows.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .children(page_rows.chunks(2).map(|pair| {
                            let is_single = pair.len() == 1;
                            div()
                                .flex()
                                .flex_row()
                                .items_stretch()
                                .gap(px(8.))
                                .children(pair.iter().map(|(ach, unlocked, reward_img)| {
                                    let icon_tile: AnyElement = if let Some(image) = reward_img.clone() {
                                        div()
                                            .w(px(30.))
                                            .h(px(30.))
                                            .flex_shrink_0()
                                            .rounded(px(8.))
                                            .bg(p.card_alt)
                                            .border_1()
                                            .border_color(p.border_strong)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                img(image)
                                                    .w(px(24.))
                                                    .h(px(24.))
                                                    .object_fit(ObjectFit::Contain),
                                            )
                                            .into_any_element()
                                    } else {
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
                                            .text_size(px(10.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_muted)
                                            .child(format!("#{}", ach.id))
                                            .into_any_element()
                                    };

                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .relative()
                                        .px(px(14.))
                                        .py(px(11.))
                                        .rounded(px(12.))
                                        .bg(p.card)
                                        .border_1()
                                        .border_color(p.border)
                                        .shadow(p.card_shadows())
                                        .flex()
                                        .flex_row()
                                        .items_start()
                                        .gap(px(10.))
                                        .child(icon_tile)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .justify_between()
                                                .gap(px(7.))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_start()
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
                                                                    format!("#{}", ach.id),
                                                                    p.text_secondary,
                                                                    p.card_alt,
                                                                    p.border,
                                                                ))
                                                                .child(
                                                                    div()
                                                                        .text_sm()
                                                                        .font_weight(FontWeight::SEMIBOLD)
                                                                        .text_color(p.text)
                                                                        .child(ach.name_zh.clone()),
                                                                ),
                                                        )
                                                        .child(match unlocked {
                                                            Some(true) => motion::vektor_status_pill(
                                                                "UNLOCKED",
                                                                p.success,
                                                                p.success_soft,
                                                                p.success,
                                                            ),
                                                            Some(false) => motion::vektor_status_pill(
                                                                "LOCKED",
                                                                p.danger,
                                                                p.danger_soft,
                                                                p.danger,
                                                            ),
                                                            None => motion::vektor_status_pill(
                                                                "NO SAVE",
                                                                p.text_muted,
                                                                p.neutral_soft,
                                                                p.border,
                                                            ),
                                                        }),
                                                )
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
                                                                .text_xs()
                                                                .text_color(p.text_secondary)
                                                                .child(ach.unlock_method_zh.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_shrink_0()
                                                                .flex()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(4.))
                                                                .when(ach.is_hard_only, |d| {
                                                                    d.child(pill("仅困难", p.danger, p.danger_soft))
                                                                })
                                                                .child(pill(&ach.reward_kind, p.info, p.info_soft)),
                                                        ),
                                                ),
                                        )
                                }))
                                .when(is_single, |row| row.child(div().flex_1().min_w_0()))
                        })),
                )
            })
            .when(total_pages > 1, |el| {
                let prev_disabled = page == 0;
                let next_disabled = page + 1 >= total_pages;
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
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!("第 {} / {total_pages} 页 · 共 {total} 条成就", page + 1)),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .flex_row()
                                .gap(px(6.))
                                .child(self.ach_page_btn(
                                    "ach-prev",
                                    "上一页",
                                    prev_disabled,
                                    page.saturating_sub(1),
                                    p,
                                    cx,
                                ))
                                .child(self.ach_page_btn(
                                    "ach-next",
                                    "下一页",
                                    next_disabled,
                                    (page + 1).min(total_pages - 1),
                                    p,
                                    cx,
                                )),
                        ),
                )
            })
            .into_any_element()
    }

    fn ach_page_btn(
        &self,
        id: &'static str,
        label: &'static str,
        disabled: bool,
        target: usize,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .flex_shrink_0()
            .whitespace_nowrap()
            .h(px(28.))
            .px(px(10.))
            .rounded(px(6.))
            .bg(p.card_alt)
            .border_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .text_color(if disabled { p.text_muted } else { p.text })
            .cursor(if disabled {
                CursorStyle::Arrow
            } else {
                CursorStyle::PointingHand
            })
            .when(!disabled, |el| {
                el.hover(|s| s.bg(p.card_hover))
                    .active(|s| s.bg(p.card_active))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.state.ach_page_index = target;
                        cx.notify();
                    }))
            })
            .child(label)
    }

    // ------------------------------------------------------------------
    // 视图 5：下一局推荐（五种策略自由切换）
    // ------------------------------------------------------------------

    fn render_planner(&mut self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let pmode = self.state.planner_view_mode;
        let pinned_n = self.state.prefs.pinned_goals.len();
        let planner_mode_bar = div()
            .p(px(5.))
            .rounded(px(12.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadows())
            .flex()
            .flex_row()
            .gap(px(6.))
            .children([
                (PlannerViewMode::Routes, "智能路线推荐（按策略）".to_string()),
                (
                    PlannerViewMode::GoalWizard,
                    if pinned_n > 0 {
                        format!("目标反查与依赖向导 · 已置顶 {pinned_n} 个")
                    } else {
                        "目标反查与依赖向导（倒推前置链）".to_string()
                    },
                ),
            ].into_iter().map(|(m, label)| {
                let active = m == pmode;
                div()
                    .id(SharedString::from(format!("planner-mode-{m:?}")))
                    .flex_1()
                    .cursor_pointer()
                    .py(px(8.))
                    .px(px(12.))
                    .rounded(px(9.))
                    .bg(if active { p.accent } else { rgba(0x00000000) })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                    .text_color(if active { p.on_accent } else { p.text_secondary })
                    .hover(|s| if active { s } else { s.bg(p.card_hover) })
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.state.planner_view_mode = m;
                        this.state.bump_motion();
                        cx.notify();
                    }))
                    .child(label)
            }));

        if pmode == PlannerViewMode::GoalWizard {
            return div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(planner_mode_bar)
                .child(self.render_goal_wizard_view(p, cx))
                .into_any_element();
        }

        let active = self.state.prefs.preferred_strategy;
        let epoch = self.state.motion_epoch;
        let recs = self
            .state
            .report
            .as_ref()
            .and_then(|r| r.recommendations.get(&active))
            .cloned()
            .unwrap_or_default();

        let desc = match active {
            RouteStrategy::Quality4First => "优先解锁尚未获得的品质 4 强力道具；若奖励道具已解锁但缺通关标记，本策略自动跳过。",
            RouteStrategy::Quality3PlusFirst => "覆盖品质 3 与品质 4 的确定未解锁道具，跳过已解锁项与待核实项。",
            RouteStrategy::CharacterUnlockFirst => "优先补齐尚未解锁的表角色与堕化角色（回溯家层红色贮藏室）。",
            RouteStrategy::MultiTargetSingleRun => "仅组合路线兼容的目标为一局（不会混搭母亲/祸兽/贪婪），并标出限时与随机入口条件。",
            RouteStrategy::AllAchievementsFirst => "以真全成就为目标：即使奖励成就已解锁（如错误王冠），只要对应通关标记缺失仍会提示补标记。",
        };

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(planner_mode_bar)
            // 5 策略均匀一字排开（消除 4+1 孤立换行）
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(RouteStrategy::ALL.into_iter().map(|st| {
                        let is_act = st == active;
                        div()
                            .id(SharedString::from(format!("strat-{st:?}")))
                            .flex_1()
                            .min_w(px(116.))
                            .cursor_pointer()
                            .p(px(12.))
                            .rounded(px(14.))
                            .bg(if is_act { p.card_selected } else { p.card })
                            .border_1()
                            .border_color(if is_act { p.accent } else { p.border })
                            .shadow(p.card_shadows())
                            .hover(|s| if is_act { s } else { s.bg(p.card_hover).border_color(p.border_strong) })
                            .active(|s| s.bg(p.card_active))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                this.state.set_strategy(st);
                                cx.notify();
                            }))
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if is_act { p.accent } else { p.text })
                                    .child(st.display_zh()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(match &self.state.report {
                                        Some(r) => format!(
                                            "{} 条建议",
                                            r.recommendations.get(&st).map(|v| v.len()).unwrap_or(0)
                                        ),
                                        None => "需加载存档".into(),
                                    }),
                            )
                    })),
            )
            // 策略规则说明
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(format!("当前策略规则：{desc}")),
                    ),
            )
            .when(self.state.report.is_none(), |el| {
                el.child(
                    div()
                        .p(px(32.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_sm()
                                .text_color(p.text_secondary)
                                .child("尚未加载存档，无法生成个性化下一局推荐。"),
                        )
                        .child(
                            div()
                                .id("plan-import")
                                .cursor_pointer()
                                .px(px(15.))
                                .py(px(8.))
                                .rounded(px(999.))
                                .bg(p.accent)
                                .shadow(p.card_shadows())
                                .hover(|s| s.bg(p.accent_hover))
                                .active(|s| s.bg(p.accent_hover))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.on_accent)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.open_file_picker(cx);
                                }))
                                .child("选择或拖入 DAT 存档"),
                        ),
                )
            })
            .when(self.state.report.is_some() && recs.is_empty(), |el| {
                el.child(
                    div()
                        .p(px(28.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .text_sm()
                        .text_color(p.text_muted)
                        .child("当前策略与已加载资料库下暂无确定可推荐目标。"),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .children(recs.into_iter().enumerate().map(|(idx, rec)| {
                        let primary_mark = rec.targets.iter().find_map(|t| t.mark_kind);
                        let char_id = rec.character_id;
                        let is_tainted_char = char_id.is_some_and(|cid| {
                            self.state
                                .catalog
                                .characters
                                .iter()
                                .find(|c| c.id == cid)
                                .map(|c| c.is_tainted)
                                .unwrap_or(cid >= 17)
                        });
                        let char_avatar: Option<AnyElement> = char_id
                            .and_then(|cid| self.state.char_image(cid))
                            .map(|image| {
                                div()
                                    .w(px(48.))
                                    .h(px(48.))
                                    .flex_shrink_0()
                                    .rounded(px(10.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(img(image).w(px(40.)).h(px(40.)).object_fit(ObjectFit::Contain))
                                    .into_any_element()
                            });
                        let boss_avatar: Option<AnyElement> = primary_mark
                            .and_then(|mk| self.state.boss_image(mk))
                            .map(|image| {
                                div()
                                    .w(px(48.))
                                    .h(px(48.))
                                    .flex_shrink_0()
                                    .rounded(px(10.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(img(image).w(px(40.)).h(px(40.)).object_fit(ObjectFit::Contain))
                                    .into_any_element()
                            });
                        let char_intro = match char_id {
                            Some(cid) => character_intro_zh(cid).to_string(),
                            None => rec.rationale.clone(),
                        };
                        let boss_intro = match primary_mark {
                            Some(mk) => boss_intro_zh(mk).to_string(),
                            None => rec.rationale.clone(),
                        };
                        let targets = rec.targets;
                        let target_rows: Vec<Vec<_>> =
                            targets.chunks(2).map(|c| c.to_vec()).collect();

                        let card = div()
                            .w_full()
                            .p(px(18.))
                            .rounded(px(16.))
                            .bg(p.card)
                            .border_1()
                            .border_color(p.border_strong)
                            .shadow(p.card_shadows())
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            // 顶部：优先级 + 标题 + 条件标签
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
                                            .min_w(px(220.))
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(pill(&format!("#{}", idx + 1), p.accent, p.accent_soft))
                                            .child(
                                                div()
                                                    .text_base()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .child(rec.title),
                                            ),
                                    )
                                    .when(!rec.conditions.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .gap(px(6.))
                                                .children(rec.conditions.into_iter().map(|c| {
                                                    pill(&c, p.warning, p.warning_soft)
                                                })),
                                        )
                                    }),
                            )
                            // 中间双栏：使用角色 | 击败首领
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(10.))
                                    // 左栏：需要使用的角色
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(260.))
                                            .p(px(12.))
                                            .rounded(px(10.))
                                            .bg(p.card_alt)
                                            .border_1()
                                            .border_color(p.border)
                                            .flex()
                                            .flex_col()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text_muted)
                                                    .child("需要使用的角色"),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_start()
                                                    .gap(px(10.))
                                                    .when_some(char_avatar, |el, av| el.child(av))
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
                                                                    .gap(px(6.))
                                                                    .child(
                                                                        div()
                                                                            .text_sm()
                                                                            .font_weight(FontWeight::BOLD)
                                                                            .text_color(p.text)
                                                                            .child(rec.character_name_zh),
                                                                    )
                                                                    .child(match char_id {
                                                                        Some(_) if is_tainted_char => {
                                                                            pill("堕化角色", p.accent, p.accent_soft)
                                                                        }
                                                                        Some(_) => {
                                                                            pill("表角色", p.info, p.info_soft)
                                                                        }
                                                                        None => {
                                                                            pill("解锁目标", p.warning, p.warning_soft)
                                                                        }
                                                                    }),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(p.text_secondary)
                                                                    .line_height(relative(1.45))
                                                                    .child(char_intro),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    // 右栏：需要击败的 Boss / 目标
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(260.))
                                            .p(px(12.))
                                            .rounded(px(10.))
                                            .bg(p.card_alt)
                                            .border_1()
                                            .border_color(p.border)
                                            .flex()
                                            .flex_col()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text_muted)
                                                    .child("需要击败的 Boss / 目标"),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_start()
                                                    .gap(px(10.))
                                                    .when_some(boss_avatar, |el, av| el.child(av))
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
                                                                    .gap(px(6.))
                                                                    .child(
                                                                        div()
                                                                            .text_sm()
                                                                            .font_weight(FontWeight::BOLD)
                                                                            .text_color(p.text)
                                                                            .child(rec.route_label_zh),
                                                                    )
                                                                    .when_some(primary_mark, |el, mk| {
                                                                        el.child(pill(
                                                                            mark_short_zh(mk),
                                                                            p.danger,
                                                                            p.danger_soft,
                                                                        ))
                                                                    }),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(p.text_secondary)
                                                                    .line_height(relative(1.45))
                                                                    .child(boss_intro),
                                                            ),
                                                    ),
                                            ),
                                    ),
                            )
                            // 底部：即将获得的奖励道具 / 解锁角色（有真实图标则展示，无图则不留文字占位框）
                            .when(!target_rows.is_empty(), |el| {
                                let total_targets: usize = target_rows.iter().map(|r| r.len()).sum();
                                let all_char_unlock = target_rows
                                    .iter()
                                    .flatten()
                                    .all(|t| t.reward_character_id.is_some());
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.text_muted)
                                                .child(if all_char_unlock {
                                                    "即将解锁的角色"
                                                } else {
                                                    "即将获得的奖励道具（点击道具卡片查看完整详情）"
                                                }),
                                        )
                                        .children(target_rows.into_iter().enumerate().map(
                                            |(ridx, row)| {
                                                let single = row.len() == 1;
                                                div()
                                                    .w_full()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_row()
                                                    .gap(px(8.))
                                                    .children(row.into_iter().enumerate().map(
                                                        |(cidx, t)| {
                                                            let (fg, bg) =
                                                                p.quality_colors(t.reward_quality);
                                                            if let Some(item_id) = t.reward_item_id
                                                            {
                                                                let item_icon: Option<AnyElement> =
                                                                    self.state
                                                                        .item_image(item_id)
                                                                        .map(|image| {
                                                                            div()
                                                                                .w(px(40.))
                                                                                .h(px(40.))
                                                                                .flex_shrink_0()
                                                                                .rounded(px(8.))
                                                                                .bg(p.card)
                                                                                .border_1()
                                                                                .border_color(p.border)
                                                                                .flex()
                                                                                .items_center()
                                                                                .justify_center()
                                                                                .child(
                                                                                    img(image)
                                                                                        .w(px(32.))
                                                                                        .h(px(32.))
                                                                                        .object_fit(
                                                                                            ObjectFit::Contain,
                                                                                        ),
                                                                                )
                                                                                .into_any_element()
                                                                        });
                                                                let effect_brief = self
                                                                    .state
                                                                    .catalog
                                                                    .items
                                                                    .iter()
                                                                    .find(|d| d.id == item_id)
                                                                    .map(|d| {
                                                                        brief_item_effect(
                                                                            &d.effect_zh,
                                                                        )
                                                                    })
                                                                    .unwrap_or_else(|| {
                                                                        "点击查看完整道具效果与来源".into()
                                                                    });

                                                                div()
                                                                    .id(SharedString::from(
                                                                        format!(
                                                                            "plan-rew-{idx}-{ridx}-{cidx}-{item_id}"
                                                                        ),
                                                                    ))
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .cursor_pointer()
                                                                    .p(px(10.))
                                                                    .rounded(px(10.))
                                                                    .bg(p.card_alt)
                                                                    .border_1()
                                                                    .border_color(p.border)
                                                                    .hover(|s| {
                                                                        s.bg(p.card_hover)
                                                                            .border_color(p.accent)
                                                                    })
                                                                    .active(|s| s.bg(p.card_active))
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _w, cx| {
                                                                            this.state
                                                                                .selected_item_id =
                                                                                Some(item_id);
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_start()
                                                                    .gap(px(10.))
                                                                    .when_some(item_icon, |el, ic| el.child(ic))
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
                                                                                    .flex_wrap()
                                                                                    .items_center()
                                                                                    .gap(px(6.))
                                                                                    .child(
                                                                                        div()
                                                                                            .text_sm()
                                                                                            .font_weight(FontWeight::BOLD)
                                                                                            .text_color(p.text)
                                                                                            .child(t.reward_name_zh),
                                                                                    )
                                                                                    .child(pill(
                                                                                        Palette::quality_label(t.reward_quality),
                                                                                        fg,
                                                                                        bg,
                                                                                    ))
                                                                                    .child(pill(
                                                                                        &t.kind_label_zh,
                                                                                        p.text_secondary,
                                                                                        p.neutral_soft,
                                                                                    )),
                                                                            )
                                                                            .child(
                                                                                div()
                                                                                    .text_xs()
                                                                                    .text_color(p.text_secondary)
                                                                                    .line_height(relative(1.4))
                                                                                    .child(effect_brief),
                                                                            ),
                                                                    )
                                                                    .into_any_element()
                                                            } else {
                                                                let reward_icon_img: Option<Arc<Image>> = t
                                                                    .reward_character_id
                                                                    .and_then(|cid| {
                                                                        self.state.char_image(cid)
                                                                    })
                                                                    .or_else(|| {
                                                                        t.achievement_id.and_then(|aid| {
                                                                            self.state
                                                                                .catalog
                                                                                .unlockables
                                                                                .iter()
                                                                                .find(|u| {
                                                                                    u.achievement_id
                                                                                        == Some(aid)
                                                                                })
                                                                                .and_then(|u| {
                                                                                    self.state
                                                                                        .unlockable_image(
                                                                                            &u.id,
                                                                                            u.category,
                                                                                            u.numeric_id,
                                                                                        )
                                                                                })
                                                                        })
                                                                    })
                                                                    .or_else(|| {
                                                                        t.mark_kind.and_then(|mk| {
                                                                            self.state.boss_image(mk)
                                                                        })
                                                                    });
                                                                let char_reward_icon: Option<AnyElement> =
                                                                    reward_icon_img.map(|image| {
                                                                        div()
                                                                            .w(px(40.))
                                                                            .h(px(40.))
                                                                            .flex_shrink_0()
                                                                            .rounded(px(8.))
                                                                            .bg(p.card)
                                                                            .border_1()
                                                                            .border_color(p.border)
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .child(
                                                                                img(image)
                                                                                    .w(px(34.))
                                                                                    .h(px(34.))
                                                                                    .object_fit(
                                                                                        ObjectFit::Contain,
                                                                                    ),
                                                                            )
                                                                            .into_any_element()
                                                                    });

                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .p(px(10.))
                                                                    .rounded(px(10.))
                                                                    .bg(p.card_alt)
                                                                    .border_1()
                                                                    .border_color(p.border)
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(10.))
                                                                    .when_some(char_reward_icon, |el, ic| el.child(ic))
                                                                    .child(
                                                                        div()
                                                                            .flex_1()
                                                                            .min_w_0()
                                                                            .flex()
                                                                            .flex_col()
                                                                            .gap(px(2.))
                                                                            .child(
                                                                                div()
                                                                                    .flex()
                                                                                    .flex_row()
                                                                                    .flex_wrap()
                                                                                    .items_center()
                                                                                    .gap(px(6.))
                                                                                    .child(
                                                                                        div()
                                                                                            .text_sm()
                                                                                            .font_weight(FontWeight::BOLD)
                                                                                            .text_color(p.text)
                                                                                            .child(t.reward_name_zh),
                                                                                    )
                                                                                    .child(pill(
                                                                                        &t.kind_label_zh,
                                                                                        p.info,
                                                                                        p.info_soft,
                                                                                    )),
                                                                            )
                                                                            .child(
                                                                                div()
                                                                                    .text_xs()
                                                                                    .text_color(p.text_muted)
                                                                                    .child(
                                                                                        t.achievement_id
                                                                                            .map(|aid| format!("成就 #{aid} · {}", t.mark_kind.map(mark_short_zh).unwrap_or("解锁")))
                                                                                            .unwrap_or_else(|| "完成对应条件即可解锁".into()),
                                                                                    ),
                                                                            ),
                                                                    )
                                                                    .into_any_element()
                                                            }
                                                        },
                                                    ))
                                                    // 仅在多目标最后一行为单卡时补齐半宽；单目标推荐直接全宽撑满，不留 50% 空白
                                                    .when(single && total_targets > 1, |el| el.child(div().flex_1().min_w_0()))
                                            },
                                        )),
                                )
                            });
                        if idx < 6 {
                            motion::with_bento_entrance(
                                SharedString::from(format!("plan-card-{idx}")),
                                epoch,
                                (idx as u64) * 70,
                                p.comet_accent,
                                16.0,
                                idx < 4,
                                card,
                            )
                            .into_any_element()
                        } else {
                            card.into_any_element()
                        }
                    })),
            )
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // 视图 6：数据、图标与隐私设置
    // ------------------------------------------------------------------

    fn render_settings(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let current_theme = self.state.theme;
        let current_layout = self.state.nav_layout;
        let mod_env = &self.state.mod_env;
        let mod_busy = self.state.mod_busy_action.clone();
        let is_mod_busy = mod_busy.is_some();
        let pad_enabled = self.state.prefs.gamepad_enabled;
        let auto_sync_mod = self.state.prefs.auto_sync_mod_data;
        let rec_short = self.state.prefs.record_short_resets;
        let mod_feedback = self.state.mod_action_feedback.clone();
        let installed_ver_label = mod_env
            .mod_installed_version
            .as_deref()
            .unwrap_or("0.5.0")
            .to_string();
        let bundled_ver_label = mod_env
            .bundled_mod_version
            .as_deref()
            .unwrap_or("0.5.0")
            .to_string();

        // 1. 导航与界面布局热切换卡（左侧边栏 ↔ 全局顶部悬浮胶囊栏）
        let nav_layout_card = div()
            .w_full()
            .p(px(18.))
            .rounded(px(14.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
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
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("导航与界面布局"),
                            )
                            .child(motion::vektor_status_pill(
                                current_layout.label_zh(),
                                p.accent,
                                p.accent_soft,
                                p.accent,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("实时热切换 · 自动保存至本地偏好"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(
                        [
                            (
                                NavLayout::Sidebar,
                                "左侧边栏导航",
                                "经典磨砂侧栏常驻 8 大工作区与 Steam 3 槽位快速切换，适合多槽位频繁对照。",
                            ),
                            (
                                NavLayout::TopCapsule,
                                "全局顶部悬浮胶囊栏",
                                "隐藏左侧栏释放 100% 横向视野，顶部悬浮磨砂胶囊集成 8 页签、主题轮换与下拉存档浮层。",
                            ),
                        ]
                        .into_iter()
                        .map(|(layout, title, desc)| {
                            let active = layout == current_layout;
                            div()
                                .id(SharedString::from(format!(
                                    "set-nav-layout-{}",
                                    layout.as_str()
                                )))
                                .flex_1()
                                .min_w(px(260.))
                                .cursor_pointer()
                                .p(px(13.))
                                .rounded(px(12.))
                                .bg(if active { p.card_selected } else { p.card_alt })
                                .border_1()
                                .border_color(if active { p.accent } else { p.border })
                                .when(active, |s| s.shadow(p.card_shadows()))
                                .hover(|s| {
                                    if active {
                                        s
                                    } else {
                                        s.bg(p.card_hover).border_color(p.border_strong)
                                    }
                                })
                                .active(|s| s.bg(p.card_active))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    this.apply_nav_layout_with_toast(layout, cx);
                                    cx.notify();
                                }))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if active { p.accent } else { p.text })
                                                .child(title),
                                        )
                                        .child(motion::vektor_status_pill(
                                            if active { "当前使用" } else { "点击切换" },
                                            if active { p.on_accent } else { p.text_muted },
                                            if active { p.accent } else { p.card },
                                            if active { p.accent } else { p.border },
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .line_height(relative(1.45))
                                        .child(desc),
                                )
                        }),
                    ),
            );

        // 2. 四套磨砂主题与原版游戏材质展廊（2×2 严整网格）
        let theme_gallery_card = div()
            .w_full()
            .p(px(18.))
            .rounded(px(14.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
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
                            .child("四套游戏磨砂主题展廊"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("实装游戏原版地板底纹、雕像水印、门扉徽章与全界面磨砂材质"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .children(AppTheme::ALL.chunks(2).map(|pair| {
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap(px(12.))
                            .children(pair.iter().copied().map(|theme| {
                                let active = theme == current_theme;
                                let lore = theme_art::theme_lore(theme);
                                let plate_img = self
                                    .theme_art
                                    .bg_plate_for(theme)
                                    .unwrap_or_else(|| self.theme_art.scene_for(theme));
                                let emblem_img = self.theme_art.emblem_for(theme);
                                let door_img = self.theme_art.door_for(theme);
                                let theme_pal = Palette::new(theme);
                                div()
                                    .id(SharedString::from(format!("set-theme-{}", theme.as_str())))
                                    .flex_1()
                                    .min_w_0()
                                    .cursor_pointer()
                                    .rounded(px(14.))
                                    .overflow_hidden()
                                    .bg(if active { p.card_selected } else { p.card_alt })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .shadow(p.card_shadows())
                                    .hover(|s| s.border_color(p.accent))
                                    .active(|s| s.bg(p.card_active))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.apply_theme_with_toast(theme, cx);
                                        cx.notify();
                                    }))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .relative()
                                            .w_full()
                                            .h(px(102.))
                                            .bg(theme_pal.canvas)
                                            .overflow_hidden()
                                            .child(
                                                img(plate_img)
                                                    .size_full()
                                                    .object_fit(ObjectFit::Cover),
                                            )
                                            .when_some(emblem_img, |el, em| {
                                                el.child(
                                                    div()
                                                        .absolute()
                                                        .right(px(10.))
                                                        .bottom(px(6.))
                                                        .w(px(66.))
                                                        .h(px(66.))
                                                        .opacity(0.45)
                                                        .child(
                                                            img(em)
                                                                .size_full()
                                                                .object_fit(ObjectFit::Contain),
                                                        ),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .absolute()
                                                    .top(px(8.))
                                                    .left(px(8.))
                                                    .px(px(8.))
                                                    .py(px(2.))
                                                    .rounded(px(999.))
                                                    .bg(theme_pal.topbar)
                                                    .border_1()
                                                    .border_color(theme_pal.border_strong)
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme_pal.text)
                                                    .child(lore.room_badge_zh),
                                            )
                                            .when(active, |el| {
                                                el.child(
                                                    div()
                                                        .absolute()
                                                        .top(px(8.))
                                                        .right(px(8.))
                                                        .px(px(8.))
                                                        .py(px(3.))
                                                        .rounded(px(999.))
                                                        .bg(p.accent)
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(p.on_accent)
                                                        .child("当前主题"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .p(px(12.))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(10.))
                                            .child(
                                                div()
                                                    .w(px(38.))
                                                    .h(px(38.))
                                                    .flex_shrink_0()
                                                    .rounded(px(8.))
                                                    .overflow_hidden()
                                                    .border_1()
                                                    .border_color(lore.banner_border)
                                                    .child(
                                                        img(door_img)
                                                            .w(px(38.))
                                                            .h(px(38.))
                                                            .object_fit(ObjectFit::Cover),
                                                    ),
                                            )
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
                                                            .child(format!(
                                                                "{} · {}",
                                                                theme.label_zh(),
                                                                lore.room_title_zh
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(p.text_muted)
                                                            .truncate()
                                                            .child(lore.room_flavor_zh),
                                                    ),
                                            ),
                                    )
                            }))
                    })),
            );

        // 3. 统一异步原生 HUD 模组管理中心（全软件唯一 Mod 控制入口）
        let hud_mod_card = div()
            .w_full()
            .p(px(18.))
            .rounded(px(14.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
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
                                    .child("游戏内原生 HUD 模组管理中心"),
                            )
                            .child(motion::vektor_status_pill(
                                if mod_env.mod_installed {
                                    format!("MOD v{installed_ver_label}")
                                } else {
                                    "MOD 未安装".into()
                                },
                                if mod_env.mod_installed { p.success } else { p.warning },
                                if mod_env.mod_installed {
                                    p.success_soft
                                } else {
                                    p.warning_soft
                                },
                                if mod_env.mod_installed { p.success } else { p.warning },
                            ))
                            .when(mod_env.mod_update_available, |el| {
                                el.child(motion::vektor_status_pill(
                                    format!("发现新版 v{bundled_ver_label}，可一键更新"),
                                    p.warning,
                                    p.warning_soft,
                                    p.warning,
                                ))
                            })
                            .child(motion::vektor_status_pill(
                                if mod_env.mcm_installed {
                                    "MCM 2494192799 已就绪"
                                } else {
                                    "未检测到 MCM 2494192799"
                                },
                                if mod_env.mcm_installed { p.info } else { p.danger },
                                if mod_env.mcm_installed { p.info_soft } else { p.danger_soft },
                                if mod_env.mcm_installed { p.info } else { p.danger },
                            ))
                            .child(motion::vektor_status_pill(
                                match mod_env.mods_enabled_in_options {
                                    Some(true) => "EnableMods=1",
                                    Some(false) => "EnableMods=0",
                                    None => "EnableMods=未知",
                                },
                                match mod_env.mods_enabled_in_options {
                                    Some(true) => p.success,
                                    Some(false) => p.danger,
                                    None => p.text_muted,
                                },
                                match mod_env.mods_enabled_in_options {
                                    Some(true) => p.success_soft,
                                    Some(false) => p.danger_soft,
                                    None => p.neutral_soft,
                                },
                                match mod_env.mods_enabled_in_options {
                                    Some(true) => p.success,
                                    Some(false) => p.danger,
                                    None => p.border,
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(self.topbar_action_btn(
                                "set-install-hud-mod",
                                if mod_env.mod_update_available {
                                    "一键更新模组"
                                } else if mod_env.mod_installed {
                                    "重新安装/更新"
                                } else {
                                    "一键安装模组"
                                },
                                is_mod_busy,
                                true,
                                p,
                                cx,
                                |this, cx| this.trigger_mod_install_or_update(cx),
                            ))
                            .child(self.topbar_action_btn(
                                "set-sync-hud-mod",
                                "同步存档缺口",
                                is_mod_busy || !mod_env.mod_installed,
                                false,
                                p,
                                cx,
                                |this, cx| this.trigger_mod_sync(cx),
                            ))
                            .child(self.topbar_action_btn(
                                "set-import-mod-runs",
                                "立即导入战史",
                                is_mod_busy,
                                false,
                                p,
                                cx,
                                |this, cx| this.trigger_mod_import_runs(cx),
                            ))
                            .when(mod_env.mod_installed, |el| {
                                el.child(self.topbar_action_btn(
                                    "set-uninstall-hud-mod",
                                    "卸载模组",
                                    is_mod_busy,
                                    false,
                                    p,
                                    cx,
                                    |this, cx| this.trigger_mod_uninstall(cx),
                                ))
                            }),
                    ),
            )
            .when_some(mod_busy, |el, busy_msg| {
                el.child(
                    div()
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(p.info_soft)
                        .border_1()
                        .border_color(p.info)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.))
                        .child(div().w(px(7.)).h(px(7.)).rounded(px(999.)).bg(p.info))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.info)
                                .child(busy_msg),
                        ),
                )
            })
            .child(
                div()
                    .text_xs()
                    .text_color(p.text_secondary)
                    .line_height(relative(1.5))
                    .child("由随包内置的官方 Lua 模组（isaac_atlas_hud）在游戏内原生绘制缺失红标、车轮战/死寂倒计时、置顶目标与图鉴首亮飘字，并在每局结束时完整采集全部数值、道具、楼层与 Boss 战史；所有操作均在后台线程异步执行，绝不卡顿界面。游戏内按 L 键可通过 MCM (2494192799) 自由调整 HUD。"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("set-auto-sync-mod")
                            .cursor_pointer()
                            .px(px(12.))
                            .py(px(6.))
                            .rounded(px(999.))
                            .bg(if auto_sync_mod { p.success_soft } else { p.card_alt })
                            .border_1()
                            .border_color(if auto_sync_mod { p.success } else { p.border })
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if auto_sync_mod { p.success } else { p.text_secondary })
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.toggle_auto_sync_mod();
                                cx.notify();
                            }))
                            .child(if auto_sync_mod {
                                "✓ 存档变动/置顶目标自动同步至原生 HUD"
                            } else {
                                "○ 手动同步存档缺口至原生 HUD"
                            }),
                    )
                    .child(
                        div()
                            .id("set-rec-short-resets")
                            .cursor_pointer()
                            .px(px(12.))
                            .py(px(6.))
                            .rounded(px(999.))
                            .bg(if rec_short { p.info_soft } else { p.card_alt })
                            .border_1()
                            .border_color(if rec_short { p.info } else { p.border })
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if rec_short { p.info } else { p.text_secondary })
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.toggle_record_short_resets();
                                cx.notify();
                            }))
                            .child(if rec_short {
                                "✓ 战史包含 <2 分钟快速 R 重开"
                            } else {
                                "✓ 默认过滤 <2 分钟快速 R 重开"
                            }),
                    )
                    .child(
                        div()
                            .id("set-desktop-gamepad")
                            .cursor_pointer()
                            .px(px(12.))
                            .py(px(6.))
                            .rounded(px(999.))
                            .bg(if pad_enabled { p.success_soft } else { p.card_alt })
                            .border_1()
                            .border_color(if pad_enabled { p.success } else { p.border })
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if pad_enabled { p.success } else { p.text_secondary })
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.toggle_gamepad_enabled();
                                this.gamepad.set_enabled(this.state.prefs.gamepad_enabled);
                                cx.notify();
                            }))
                            .child(if pad_enabled {
                                format!(
                                    "✓ 主窗口手柄浏览已开启（{}）",
                                    self.state
                                        .gamepad_kind
                                        .map(|k| k.label_zh())
                                        .unwrap_or("聚焦时按需检测")
                                )
                            } else {
                                "○ 主窗口手柄浏览已关闭".into()
                            }),
                    )
                    .when(!mod_env.mcm_installed, |el| {
                        el.child(
                            div()
                                .id("set-open-mcm-workshop")
                                .cursor_pointer()
                                .px(px(12.))
                                .py(px(6.))
                                .rounded(px(999.))
                                .bg(p.warning_soft)
                                .border_1()
                                .border_color(p.warning)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.warning)
                                .on_click(cx.listener(|_, _, _w, _| {
                                    let _ = open_external(
                                        "https://steamcommunity.com/sharedfiles/filedetails/?id=2494192799",
                                    );
                                }))
                                .child("打开 MCM 中文版创意工坊 (2494192799) ↗"),
                        )
                    }),
            )
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(10.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(format!(
                                "环境状态：{} · options.ini EnableMods={}",
                                mod_env.last_sync_summary,
                                mod_env
                                    .mods_enabled_in_options
                                    .map(|b| if b { "1 (已启用)" } else { "0 (未启用)" })
                                    .unwrap_or("未知")
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!("已累计收录 {} 局战史", self.state.run_history.len())),
                    ),
            )
            .when_some(mod_feedback, |el, (ok, msg)| {
                el.child(
                    div()
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(if ok { p.success_soft } else { p.danger_soft })
                        .border_1()
                        .border_color(if ok { p.success } else { p.danger })
                        .text_xs()
                        .text_color(if ok { p.success } else { p.danger })
                        .child(msg),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 1. 导航与界面布局
            .child(motion::with_bento_entrance(
                "set-nav-layout-card",
                self.state.motion_epoch,
                0,
                p.comet_accent,
                14.0,
                true,
                nav_layout_card,
            ))
            // 2. 四套磨砂主题展廊
            .child(motion::with_bento_entrance(
                "set-theme-gallery-card",
                self.state.motion_epoch,
                0,
                p.comet_accent,
                14.0,
                true,
                theme_gallery_card,
            ))
            // 3. 统一异步原生 HUD 模组管理中心
            .child(motion::with_bento_entrance(
                "set-hud-mod-card",
                self.state.motion_epoch,
                0,
                p.comet_accent,
                14.0,
                true,
                hud_mod_card,
            ))
            // 软件热更新 / 冷更新中心
            .child(self.render_update_center(p, cx))
            // 更新脚本日志框
            .child(
                div()
                    .p(px(16.))
                    .rounded(px(14.))
                    .bg(p.input_bg)
                    .border_1()
                    .border_color(match self.state.last_update_ok {
                        Some(true) => p.success,
                        Some(false) => p.danger,
                        None => p.border,
                    })
                    .shadow(p.card_shadows())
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
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_muted)
                                    .child("update.ps1 执行日志"),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .truncate()
                                    .child(self.state.status_message.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id("update-log-scroll")
                            .min_w_0()
                            .w_full()
                            .max_h(px(200.))
                            .overflow_y_scroll()
                            .overflow_x_hidden()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(self.state.update_log.clone()),
                    ),
            )
            // 本机环境探测信息（仅本机只读展示）
            .child({
                let steam_text = self
                    .state
                    .discovery
                    .steam_dir
                    .as_ref()
                    .map(|d| d.display().to_string())
                    .unwrap_or_else(|| "未检测到 Steam 目录".into());
                let game_text = self
                    .state
                    .discovery
                    .game_dir
                    .as_ref()
                    .map(|d| d.display().to_string())
                    .unwrap_or_else(|| "未检测到游戏安装目录".into());
                let warnings = self.state.discovery.warnings.clone();

                div()
                    .min_w_0()
                    .w_full()
                    .p(px(18.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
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
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("本机环境探测结果（只读）"),
                            )
                            .child(pill("仅本机展示 · 绝不上传", p.success, p.success_soft)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap(px(6.))
                            .text_xs()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(p.text_muted)
                                    .child("Steam 目录："),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(p.text_secondary)
                                    .truncate()
                                    .child(steam_text),
                            ),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap(px(6.))
                            .text_xs()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(p.text_muted)
                                    .child("游戏目录："),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(p.text_secondary)
                                    .truncate()
                                    .child(game_text),
                            ),
                    )
                    .when(!warnings.is_empty(), |el| {
                        el.child(
                            div()
                                .mt(px(4.))
                                .p(px(10.))
                                .rounded(px(8.))
                                .bg(p.warning_soft)
                                .border_1()
                                .border_color(p.warning)
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.warning)
                                        .child("环境扫描提示"),
                                )
                                .children(warnings.into_iter().map(|w| {
                                    div()
                                        .min_w_0()
                                        .w_full()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(format!("• {w}"))
                                })),
                        )
                    })
            })
            // 当前存档校验信息
            .when_some(self.state.active_snapshot.as_ref(), |el, snap| {
                el.child(
                    div()
                        .min_w_0()
                        .w_full()
                        .p(px(18.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child("当前存档只读校验详情"),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .w_full()
                                .flex()
                                .flex_row()
                                .gap(px(6.))
                                .text_xs()
                                .child(div().flex_shrink_0().text_color(p.text_muted).child("路径："))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(p.text_secondary)
                                        .truncate()
                                        .child(
                                            self.state
                                                .active_save_path
                                                .as_ref()
                                                .map(|d| d.display().to_string())
                                                .unwrap_or_default(),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .w_full()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child(format!(
                                    "来源：{}  |  格式：{}  |  大小：{} 字节",
                                    snap.source.display_zh(),
                                    snap.format_version.display_zh(),
                                    snap.file_size
                                )),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .w_full()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .child(format!(
                                    "CRC32 校验：文件 0x{:08X} / 计算 0x{:08X}（通过）",
                                    snap.checksum_expected, snap.checksum_actual
                                )),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .w_full()
                                .flex()
                                .flex_row()
                                .gap(px(6.))
                                .text_xs()
                                .child(div().flex_shrink_0().text_color(p.text_muted).child("SHA-256："))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(snap.file_sha256.clone()),
                                ),
                        ),
                )
            })
            // 自动监听存档变化与进度时间线设置
            .child({
                let watch_on = self.state.prefs.auto_watch_save;
                let tl_on = self.state.prefs.record_timeline;
                let tl_len = self.state.timeline.len();
                div()
                    .p(px(18.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("存档自动监听与进度时间线"),
                            )
                            .child(
                                div()
                                    .id("set-open-timeline")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(999.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.accent)
                                    .hover(|s| s.bg(p.card_hover))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.show_timeline_modal = true;
                                        cx.notify();
                                    }))
                                    .child(format!("查看历史时间线 ({tl_len})")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(10.))
                            .child(
                                div()
                                    .id("set-toggle-watch")
                                    .cursor_pointer()
                                    .px(px(12.))
                                    .py(px(7.))
                                    .rounded(px(10.))
                                    .bg(if watch_on { p.success_soft } else { p.card_alt })
                                    .border_1()
                                    .border_color(if watch_on { p.success } else { p.border })
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if watch_on { p.success } else { p.text_secondary })
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.toggle_auto_watch();
                                        cx.notify();
                                    }))
                                    .child(if watch_on {
                                        "✓ 已开启：每 2 秒自动监听存档刷新并弹出本局战报"
                                    } else {
                                        "○ 已关闭：手动选择或重新载入时才刷新存档"
                                    }),
                            )
                            .child(
                                div()
                                    .id("set-toggle-timeline")
                                    .cursor_pointer()
                                    .px(px(12.))
                                    .py(px(7.))
                                    .rounded(px(10.))
                                    .bg(if tl_on { p.info_soft } else { p.card_alt })
                                    .border_1()
                                    .border_color(if tl_on { p.info } else { p.border })
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if tl_on { p.info } else { p.text_secondary })
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.toggle_record_timeline();
                                        cx.notify();
                                    }))
                                    .child(if tl_on {
                                        "✓ 已开启：自动记录历史进度时间线"
                                    } else {
                                        "○ 已关闭：不追加历史进度记录"
                                    }),
                            ),
                    )
            })
            // 隐私与著作权声明
            .child(
                div()
                    .p(px(18.))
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
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child("隐私承诺与来源声明"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child("• 分析过程默认零修改，仅在「存档工坊」主动确认写入时才自动备份并原地更新存档；全程纯本地运行、绝不上传任何 Steam ID 或存档数据。"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child("• 公开资料库不保存任何玩家进度；分享包不包含个人存档、本机路径、偏好文件或玩家图标缓存。"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(ext_link_btn(
                                "link-huiji-items",
                                "灰机 Wiki 道具页 ↗",
                                "https://isaac.huijiwiki.com/wiki/道具",
                                p,
                            ))
                            .child(ext_link_btn(
                                "link-huiji-copy",
                                "灰机 Wiki 著作权说明 ↗",
                                "https://isaac.huijiwiki.com/wiki/Project:著作权声明和分享协议",
                                p,
                            ))
                            .child(ext_link_btn(
                                "link-repentogon",
                                "REPENTOGON 成就枚举 ↗",
                                "https://repentogon.com/enums/Achievement.html",
                                p,
                            )),
                    ),
            )
    }

    // ------------------------------------------------------------------
    // 通用芯片组件
    // ------------------------------------------------------------------

    fn chip(
        &self,
        id: SharedString,
        label: String,
        active: bool,
        p: Palette,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .cursor_pointer()
            .px(px(10.))
            .py(px(4.))
            .rounded(px(999.))
            .bg(if active { p.accent_soft } else { p.card_alt })
            .border_1()
            .border_color(if active { p.accent } else { p.border })
            .text_xs()
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if active { p.accent } else { p.text_secondary })
            .hover(|s| if active { s } else { s.bg(p.card_hover) })
            .active(|s| s.bg(p.card_active))
            .on_click(cx.listener(move |this, _, _w, cx| {
                on_click(this);
                cx.notify();
            }))
            .child(label)
    }
}

impl Render for AtlasApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.gamepad.set_window_focused(window.is_window_active());
        let p = self.palette();
        let tab = self.state.active_tab;
        let detail_item = self
            .state
            .selected_item_id
            .and_then(|id| self.state.display_item_by_id(id));

        let body: AnyElement = match tab {
            ActiveTab::Overview => self.render_overview(p, cx).into_any_element(),
            ActiveTab::Items => self.render_items(p, cx).into_any_element(),
            ActiveTab::Characters => self.render_characters(p, cx).into_any_element(),
            ActiveTab::Achievements => self.render_achievements(p, cx).into_any_element(),
            ActiveTab::Planner => self.render_planner(p, cx).into_any_element(),
            ActiveTab::RunHistory => {
                crate::views::run_history::render_run_history_view(self, p, cx).into_any_element()
            }
            ActiveTab::Workshop => self.render_workshop(p, cx).into_any_element(),
            ActiveTab::Settings => self.render_settings(p, cx).into_any_element(),
        };

        let drop_accent = p.accent;
        let drop_bg = p.drop_bg;
        let nav_layout = self.state.nav_layout;
        let show_save_popover =
            nav_layout == NavLayout::TopCapsule && self.state.show_save_popover;
        let toast_data = self.state.global_toast.clone();

        div()
            .id("atlas-root")
            .relative()
            .size_full()
            .bg(p.canvas)
            .text_color(p.text)
            .flex()
            .flex_row()
            .overflow_hidden()
            .drag_over::<ExternalPaths>(move |style, _, _, _| {
                style
                    .border_2()
                    .border_dashed()
                    .border_color(drop_accent)
                    .bg(drop_bg)
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _w, cx| {
                this.handle_dropped_paths(paths, cx);
            }))
            // 全窗口真实原版以撒材质底板 + 右下角典雅雕像水印（纯 div+img，0ms PathBuilder）
            .child(theme_art::render_theme_backdrop(
                &self.theme_art,
                self.state.theme,
            ))
            // 侧栏模式：显示磨砂左侧边栏；顶部胶囊模式：隐藏左侧栏释放 100% 横向视口宽度
            .when(nav_layout == NavLayout::Sidebar, |root| {
                root.child(self.render_sidebar(p, cx))
            })
            // 右侧主区域（或胶囊模式下 100% 全宽主区域）
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .w_full()
                    .overflow_x_hidden()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(match nav_layout {
                        NavLayout::Sidebar => self.render_topbar(p, cx).into_any_element(),
                        NavLayout::TopCapsule => {
                            self.render_top_capsule_dock(p, cx).into_any_element()
                        }
                    })
                    .child(
                        div()
                            .id("main-scroll")
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .w_full()
                            .overflow_x_hidden()
                            .overflow_y_scroll()
                            .track_scroll(&self.content_scroll)
                            .p(px(22.))
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(14.))
                                    // 全局错误提示横幅（任意标签页均可见）
                                    .when_some(self.state.last_error.clone(), |el, err| {
                                        el.child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .p(px(14.))
                                                .rounded(px(10.))
                                                .bg(p.danger_soft)
                                                .border_1()
                                                .border_color(p.danger)
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(12.))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w(px(180.))
                                                        .text_sm()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.danger)
                                                        .child(err),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(8.))
                                                        .child(
                                                            div()
                                                                .id("err-dismiss")
                                                                .flex_shrink_0()
                                                                .whitespace_nowrap()
                                                                .cursor_pointer()
                                                                .px(px(10.))
                                                                .py(px(5.))
                                                                .rounded(px(6.))
                                                                .bg(p.card)
                                                                .border_1()
                                                                .border_color(p.border_strong)
                                                                .text_xs()
                                                                .text_color(p.text_secondary)
                                                                .hover(|s| s.bg(p.card_hover))
                                                                .on_click(cx.listener(|this, _, _w, cx| {
                                                                    this.state.last_error = None;
                                                                    cx.notify();
                                                                }))
                                                                .child("忽略"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("err-repick")
                                                                .flex_shrink_0()
                                                                .whitespace_nowrap()
                                                                .cursor_pointer()
                                                                .px(px(10.))
                                                                .py(px(5.))
                                                                .rounded(px(6.))
                                                                .bg(p.danger)
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(p.on_accent)
                                                                .on_click(cx.listener(|this, _, _w, cx| {
                                                                    this.open_file_picker(cx);
                                                                }))
                                                                .child("重新选择"),
                                                        ),
                                                ),
                                        )
                                    })
                                    .child(body),
                            ),
                    ),
            )
            // 顶部胶囊模式：右侧磨砂存档切换下拉浮层
            .when(show_save_popover, |el| {
                el.child(self.render_save_popover_overlay(p, cx))
            })
            // 道具详情抽屉
            .when_some(detail_item, |el, item| {
                el.child(self.render_item_detail_modal(&item, p, cx))
            })
            // 进度时间线居中弹窗
            .when(self.state.show_timeline_modal, |el| {
                el.child(self.render_timeline_modal(p, cx))
            })
            // 全局顶部居中磨砂浮层 Toast
            .when_some(toast_data, |el, (ok, msg, _seq)| {
                el.child(self.render_global_toast(ok, msg, p, cx))
            })
    }
}

fn report_has_save(app: &AtlasApp) -> bool {
    app.state.report.is_some()
}

pub(crate) fn pill(text: &str, fg: Rgba, bg: Rgba) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(999.))
        .bg(bg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(text.to_string())
}

fn pill_truncate(text: &str, fg: Rgba, bg: Rgba) -> impl IntoElement {
    div()
        .min_w_0()
        .max_w_full()
        .overflow_hidden()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(999.))
        .bg(bg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .truncate()
        .child(text.to_string())
}

fn kpi_card(
    title: &str,
    value: String,
    subtitle: &str,
    accent: Rgba,
    p: Palette,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(140.))
        .p(px(14.))
        .rounded(px(12.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .child(div().w(px(7.)).h(px(7.)).rounded(px(999.)).bg(accent))
                .child(div().text_xs().text_color(p.text_secondary).child(title.to_string())),
        )
        .child(
            div()
                .text_2xl()
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(value),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_muted)
                .child(subtitle.to_string()),
        )
}

fn legend_dot(label: &str, color: Rgba, p: Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.))
        .child(div().w(px(8.)).h(px(8.)).rounded(px(999.)).bg(color))
        .child(div().text_xs().text_color(p.text_muted).child(label.to_string()))
}

fn detail_section(title: &str, body: &str, p: Palette) -> impl IntoElement {
    div()
        .p(px(12.))
        .rounded(px(10.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(p.text_muted)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_sm()
                .text_color(p.text_secondary)
                .child(body.to_string()),
        )
}

fn ext_link_btn(id: &'static str, label: &'static str, url: &'static str, p: Palette) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(12.))
        .py(px(6.))
        .rounded(px(999.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.accent)
        .hover(|s| s.bg(p.accent_soft).border_color(p.accent))
        .active(|s| s.bg(p.card_active))
        .on_click(move |_, _, _| open_external(url))
        .child(label)
}

pub(crate) fn short_name_glyph(name_zh: &str) -> String {
    name_zh.chars().take(2).collect()
}

fn strip_bullet_prefix(line: &str) -> &str {
    let s = line.trim();
    for prefix in ["• ", "· ", "- ", "* "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return rest.trim();
        }
    }
    s.strip_prefix('•')
        .or_else(|| s.strip_prefix('·'))
        .map(str::trim)
        .unwrap_or(s)
}

/// 生成卡片内展示的道具简约版效果说明（跳过第一行「类型：...」，拼接前 2~3 条核心词条）。
fn brief_item_effect(effect_zh: &str) -> String {
    let lines: Vec<&str> = effect_zh
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return "暂无效果简介，点击查看详情".into();
    }
    let clauses: Vec<&str> = lines
        .iter()
        .enumerate()
        .filter(|(idx, l)| !(*idx == 0 && (l.starts_with("类型：") || l.starts_with("类型:"))))
        .map(|(_, l)| strip_bullet_prefix(l))
        .filter(|c| !c.is_empty())
        .take(3)
        .collect();
    let joined = if clauses.is_empty() {
        strip_bullet_prefix(lines[0]).to_string()
    } else {
        clauses.join(" · ")
    };
    truncate_chars(&joined, 76)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn format_unlock_hint(unlock_method_zh: &str) -> String {
    let trimmed = unlock_method_zh.trim();
    if trimmed.is_empty() {
        "解锁：初始可用".into()
    } else if trimmed.starts_with("解锁：") || trimmed.starts_with("解锁:") {
        trimmed.to_string()
    } else {
        format!("解锁：{trimmed}")
    }
}

/// 返回道具类型头部标签颜色：(文字色, 柔和背景色, 语义图标)。
fn item_type_badge_style(type_line: &str, dark: bool) -> (Rgba, Rgba, &'static str) {
    if type_line.contains("主动") {
        if dark {
            (rgb(0xF7C348), rgba(0xF7C34824), "★")
        } else {
            (rgb(0x9E6400), rgba(0xD98A0020), "★")
        }
    } else if type_line.contains("跟班") {
        if dark {
            (rgb(0xC88FFF), rgba(0xC88FFF24), "◈")
        } else {
            (rgb(0x7636B8), rgba(0x7636B81C), "◈")
        }
    } else if dark {
        (rgb(0x6BB8FF), rgba(0x6BB8FF24), "✦")
    } else {
        (rgb(0x1B64B8), rgba(0x1B64B81C), "✦")
    }
}

/// 检测是否存在属性扣减标记（如 `射速-0.2`、`幸运-1`、` -1`），避免误判区间 `10-15`。
fn contains_negative_stat_mod(s: &str) -> bool {
    let chars: Vec<char> = s.chars().collect();
    for i in 0..chars.len() {
        if matches!(chars[i], '-' | '－') {
            let next_is_digit = chars.get(i + 1).is_some_and(|c| c.is_ascii_digit());
            let prev_is_digit = i > 0 && chars[i - 1].is_ascii_digit();
            let prev_is_plus = i > 0 && chars[i - 1] == '+';
            if next_is_digit && !prev_is_digit && !prev_is_plus {
                return true;
            }
        }
    }
    false
}

/// 根据语义词条分类着色，返回 (文字色, 柔和背景色, 左侧强调条色, 图标符号)。
fn semantic_clause_style(line: &str, dark: bool) -> (Rgba, Rgba, Rgba, &'static str) {
    let has_any = |kws: &[&str]| kws.iter().any(|k| line.contains(k));

    // 1. 负面属性 / 惩罚 / 危险
    if line.contains('↓')
        || line.contains('⚠')
        || has_any(&["降低", "减少", "扣血", "自伤", "受伤", "诅咒", "爆炸"])
        || contains_negative_stat_mod(line)
    {
        return if dark {
            (rgb(0xFF6E6E), rgba(0xFF6E6E1C), rgb(0xFF6E6E), "▼")
        } else {
            (rgb(0xC42B2B), rgba(0xC42B2B14), rgb(0xC42B2B), "▼")
        };
    }

    // 2. 天使 / 神圣 / 魂心 / 光环
    if has_any(&["天使", "神圣", "圣光", "魂心", "永恒", "光环", "祈祷"]) {
        return if dark {
            (rgb(0x6BB8FF), rgba(0x6BB8FF1A), rgb(0x6BB8FF), "✦")
        } else {
            (rgb(0x1B64B8), rgba(0x1B64B814), rgb(0x1B64B8), "✦")
        };
    }

    // 3. 金币 / 商店 / 幸运 / 充能 / 宝箱
    if has_any(&["金币", "硬币", "商店", "幸运", "品质", "充能", "金箱", "宝箱", "电池", "钥匙"])
    {
        return if dark {
            (rgb(0xF7C348), rgba(0xF7C3481A), rgb(0xF7C348), "★")
        } else {
            (rgb(0x9E6400), rgba(0xD98A0018), rgb(0xB87800), "★")
        };
    }

    // 4. 魔法 / 重置 / 符文 / 异常状态
    if has_any(&[
        "重置", "骰子", "隐藏", "符文", "卡牌", "胶囊", "药丸", "魅惑", "恐惧", "中毒", "混乱", "传送",
        "紫",
    ]) {
        return if dark {
            (rgb(0xC88FFF), rgba(0xC88FFF1A), rgb(0xC88FFF), "◈")
        } else {
            (rgb(0x7636B8), rgba(0x7636B814), rgb(0x7636B8), "◈")
        };
    }

    // 5. 移速 / 射速 / 射程 / 弹速 / 冰冻 / 泪弹
    if has_any(&["移速", "射速", "射程", "弹速", "冰冻", "减速", "泪弹", "眼泪"]) {
        return if dark {
            (rgb(0x52DDE6), rgba(0x52DDE61A), rgb(0x52DDE6), "●")
        } else {
            (rgb(0x0E7480), rgba(0x0E748014), rgb(0x0E7480), "●")
        };
    }

    // 6. 伤害 / 恶魔 / 硫磺 / 血 / 红心 / 黑心 / 火焰
    if has_any(&["伤害", "恶魔", "硫磺", "血", "红心", "黑心", "燃烧", "火焰", "献祭"]) {
        return if dark {
            (rgb(0xFF8566), rgba(0xFF85661A), rgb(0xFF8566), "◆")
        } else {
            (rgb(0xB83227), rgba(0xB8322714), rgb(0xB83227), "◆")
        };
    }

    // 7. 正面增益 / 生存 / 特殊能力
    if line.contains('↑')
        || line.contains('+')
        || has_any(&[
            "提升", "增加", "飞行", "追踪", "穿透", "免疫", "治疗", "回复", "复活", "护盾",
        ])
    {
        return if dark {
            (rgb(0x4CE08A), rgba(0x4CE08A1A), rgb(0x4CE08A), "▲")
        } else {
            (rgb(0x157A46), rgba(0x157A4614), rgb(0x157A46), "▲")
        };
    }

    // 8. 默认柔和靛青色调
    if dark {
        (rgb(0xA8B6FF), rgba(0x9EB0FF18), rgb(0x8FA2FF), "•")
    } else {
        (rgb(0x3F4A8A), rgba(0x3F4A8A12), rgb(0x5865A8), "•")
    }
}

pub(crate) fn mark_short_zh(mark: MarkKind) -> &'static str {
    match mark {
        MarkKind::MomsHeart => "妈心",
        MarkKind::Isaac => "以撒",
        MarkKind::Satan => "撒但",
        MarkKind::BossRush => "BR",
        MarkKind::BlueBaby => "蓝人",
        MarkKind::Lamb => "羔羊",
        MarkKind::MegaSatan => "超撒",
        MarkKind::Greedier => "贪婪",
        MarkKind::Hush => "Hush",
        MarkKind::Delirium => "百变",
        MarkKind::Mother => "母亲",
        MarkKind::Beast => "祸兽",
        MarkKind::AllHard => "全困",
    }
}

fn theme_dot_color(theme: AppTheme) -> Rgba {
    match theme {
        AppTheme::Parchment => rgb(0xB55017),
        AppTheme::AngelRoom => rgb(0xD89B1E),
        AppTheme::DevilRoom => rgb(0xE04646),
        AppTheme::VektorObsidian => rgb(0x38BDF8),
    }
}

/// 仅通过 `fs::metadata` 计算 Mod `save1..3.dat` 的轻量变化签名（空闲轮询零文件内容读取）。
fn compute_mod_runs_signature(game_dir: &Path) -> u64 {
    let mut candidate_dirs = vec![game_dir.join("data").join(HUD_MOD_FOLDER_NAME)];
    if let Some(docs) = dirs::document_dir() {
        let my_games = docs.join("My Games");
        for game_folder in [
            "Binding of Isaac Repentance+",
            "Binding of Isaac Repentance",
        ] {
            let base = my_games.join(game_folder);
            candidate_dirs.push(base.join("data").join(HUD_MOD_FOLDER_NAME));
            candidate_dirs.push(base.join(HUD_MOD_FOLDER_NAME));
        }
    }

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut found_any = false;
    for dir in candidate_dirs {
        for slot in 1..=3u8 {
            let dat_path = dir.join(format!("save{slot}.dat"));
            if let Ok(meta) = std::fs::metadata(&dat_path) {
                found_any = true;
                dat_path.to_string_lossy().hash(&mut hasher);
                meta.len().hash(&mut hasher);
                if let Ok(mt) = meta.modified() {
                    if let Ok(dur) = mt.duration_since(UNIX_EPOCH) {
                        dur.as_secs().hash(&mut hasher);
                        dur.subsec_nanos().hash(&mut hasher);
                    }
                }
            }
        }
    }
    if found_any {
        hasher.finish().max(1)
    } else {
        0
    }
}

/// 仅在后台线程读取文件末尾最多 `max_bytes` 字节并解码为 UTF-8。
fn read_file_tail_utf8(path: &Path, max_bytes: usize) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(max_bytes as u64);
    let _ = f.seek(SeekFrom::Start(start));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    Some(String::from_utf8_lossy(&buf).into_owned())
}
