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
    pub(crate) pages:crate::views::pages::PageState,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) command_palette_open: bool,
    pub(crate) command_palette_index: usize,
    pub(crate) command_input: Entity<InputState>,
    pub(crate) items_split: Entity<gpui_kit::component::resizable::ResizableState>,
    pub(crate) chars_split: Entity<gpui_kit::component::resizable::ResizableState>,
    pub(crate) ach_split: Entity<gpui_kit::component::resizable::ResizableState>,
    pub(crate) inline_value: Entity<InputState>,
    pub(crate) sheet_search: Entity<InputState>,
    pub(crate) studio:crate::views::studio::Studio,
    pub(crate) studio_search:Entity<InputState>,
    pub(crate) studio_value:Entity<InputState>,
    pub(crate) crop_input:Entity<InputState>,
    pub(crate) mod_path:Entity<InputState>,
    pub(crate) lab_input:Entity<InputState>,
    app_icon: std::sync::Arc<Image>,
    theme_art: ThemeArtworkBundle,
    gamepad: GamepadService,
    pub(crate) search_input: Entity<InputState>,
    pub(crate) ach_search_input: Entity<InputState>,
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
        let mut state = AtlasDesktopState::bootstrap();
        let mut test_pages = crate::views::pages::PageState::default();
        if std::env::var_os("ISAAC_ATLAS_TEST_HOME").is_some() {
            match std::env::var("ISAAC_ATLAS_TEST_PAGE").unwrap_or_default().as_str() {
                "matrix" => state.active_tab = ActiveTab::Characters,
                "index" => {
                    state.active_tab = ActiveTab::Items;
                    test_pages.item = Some(169);
                }
                "enc_list" => {
                    state.active_tab = ActiveTab::Items;
                    test_pages.enc_view = 1;
                    test_pages.list = true;
                    test_pages.item = Some(169);
                }
                "enc_compare" => {
                    state.active_tab = ActiveTab::Items;
                    test_pages.enc_view = 2;
                    test_pages.compare_items = vec![105, 118, 331];
                }
                "enc_rel" => {
                    state.active_tab = ActiveTab::Items;
                    test_pages.enc_view = 0;
                    test_pages.item = Some(118);
                }
                "enc_full" => {
                    state.active_tab = ActiveTab::Items;
                    test_pages.item = Some(331);
                    test_pages.full_object_item = Some(331);
                }
                "planner" => state.active_tab = ActiveTab::Planner,
                "ach" => {
                    state.active_tab = ActiveTab::Achievements;
                    test_pages.ach = Some(156);
                }
                "history" => state.active_tab = ActiveTab::RunHistory,
                "history_cmp" => {
                    state.active_tab = ActiveTab::RunHistory;
                    test_pages.compare_runs = state
                        .run_history
                        .iter()
                        .take(3)
                        .map(|r| r.run_id.clone())
                        .collect();
                }
                "settings" => state.active_tab = ActiveTab::Settings,
                "book" | "book_rune" | "book_drops" => {
                    state.active_tab = ActiveTab::Items;
                    state.items_view_mode = ItemsViewMode::Book;
                }
                "finder" => {
                    state.active_tab = ActiveTab::Items;
                    state.items_view_mode = ItemsViewMode::Finder;
                }
                "lab" | "lab_dmg" | "lab_luck" | "lab_deal" | "lab_charge" => {
                    state.active_tab = ActiveTab::Items;
                    state.items_view_mode = ItemsViewMode::Lab;
                }
                "editor" | "counters" | "extra" | "health" | "archive" => {
                    state.active_tab = ActiveTab::Workshop;
                    use crate::app_state::WorkshopSubTab as W;
                    state.workshop_tab = match std::env::var("ISAAC_ATLAS_TEST_PAGE")
                        .unwrap_or_default()
                        .as_str()
                    {
                        "counters" => W::Advanced,
                        "extra" => W::Extras,
                        "health" => W::Health,
                        "archive" => W::Archive,
                        _ => W::Editor,
                    };
                }
                _ => {}
            }
            if let Ok(theme_env) = std::env::var("ISAAC_ATLAS_TEST_THEME") {
                if !theme_env.trim().is_empty() {
                    state.theme = AppTheme::from_str(&theme_env);
                }
            }
            if let Ok(nav_env) = std::env::var("ISAAC_ATLAS_TEST_NAV") {
                if !nav_env.trim().is_empty() {
                    state.nav_layout = NavLayout::from_str(&nav_env);
                }
            }
        }
        crate::design::motion::sync_reduce_motion(state.prefs.reduce_motion, cx);
        let test_cmd_open = std::env::var_os("ISAAC_ATLAS_TEST_HOME").is_some()
            && std::env::var("ISAAC_ATLAS_TEST_CMD").ok().as_deref() == Some("1");
        let focus_handle = cx.focus_handle();
        let items_split = cx.new(|_| gpui_kit::component::resizable::ResizableState::default());
        let chars_split = cx.new(|_| gpui_kit::component::resizable::ResizableState::default());
        let ach_split = cx.new(|_| gpui_kit::component::resizable::ResizableState::default());
        let command_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("输入道具名/编号(C105)、成就(#433)、角色、页面(01-09)或命令（主题/识图/备份）...")
        });
        let sub_cmd = cx.subscribe_in(
            &command_input,
            window,
            |this: &mut Self, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.command_palette_index = 0;
                    cx.notify();
                }
            },
        );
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
        let mut studio = crate::views::studio::Studio::new(&state);
        if std::env::var_os("ISAAC_ATLAS_TEST_HOME").is_some() {
            match std::env::var("ISAAC_ATLAS_TEST_PAGE").unwrap_or_default().as_str() {
                "lab_dmg" => {
                    studio.tool = 0;
                    if let Ok(r) = isaac_atlas_core::library::calculate(0, "1 1.5 2 1.5", &state.catalog, None) {
                        studio.output = r.text;
                        studio.related = r.related;
                    }
                }
                "lab_luck" => {
                    studio.tool = 2;
                    if let Ok(r) = isaac_atlas_core::library::calculate(2, "0 5", &state.catalog, None) {
                        studio.output = r.text;
                        studio.related = r.related;
                    }
                }
                "book_rune" => {
                    studio.category = "符文与魂石".into();
                }
                "book_drops" => {
                    studio.category = "掉落物".into();
                }
                "lab_deal" => {
                    studio.tool = 3;
                    if let Ok(r) = isaac_atlas_core::library::calculate(3, "1 1 0 0 2 0 1", &state.catalog, None) {
                        studio.output = r.text;
                        studio.related = r.related;
                    }
                }
                "lab_charge" => {
                    studio.tool = 6;
                    if let Ok(r) = isaac_atlas_core::library::calculate(6, "6 1 1 0 1 5", &state.catalog, None) {
                        studio.output = r.text;
                        studio.related = r.related;
                    }
                }
                _ => {}
            }
        }
        let inline_value=cx.new(|cx|InputState::new(window,cx).placeholder("新值"));
        let sheet_search = cx.new(|cx| InputState::new(window, cx).placeholder("名称、编号或关键词"));
        let sheet_change = cx.subscribe_in(&sheet_search, window, |this: &mut Self, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.pages.sheet_page = 0;
                this.pages.editing = None;
                this.pages.selected.clear();
                cx.notify();
            }
        });
        let studio_search=cx.new(|cx|InputState::new(window,cx).placeholder("名称、编号或关键词"));
        let studio_value=cx.new(|cx|InputState::new(window,cx).placeholder("输入整数"));
        let crop_input=cx.new(|cx|InputState::new(window,cx).placeholder("可选裁剪区域 · x y 宽 高"));
        let mod_path=cx.new(|cx|InputState::new(window,cx).placeholder("选择的 Mod 文件夹路径，留空自动定位"));
        let lab_input=cx.new(|cx|InputState::new(window,cx).placeholder("输入参数，多个数值以空格分隔"));
        let studio_change=cx.subscribe_in(&studio_search,window,|this:&mut Self,s,event:&InputEvent,_,cx|{
            if matches!(event,InputEvent::Change){this.studio.query=s.read(cx).value().to_string();this.studio.page=0;cx.notify();}
        });
        let app = Self {
            state,studio,pages:test_pages,
            focus_handle,
            command_palette_open: test_cmd_open,
            command_palette_index: 0,
            command_input,
            items_split,
            chars_split,
            ach_split,
            inline_value,sheet_search,studio_search,studio_value,crop_input,mod_path,lab_input,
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
                sub_cmd,
                sheet_change,studio_change,sub_items,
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
        let default_name = if self.state.merge_draft { "IsaacAtlas-合并副本.dat".to_string() } else { self
            .state
            .active_save_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("rep+persistentgamedata2.dat")
            .to_string() };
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
        if let Some(file) = paths.paths().iter().find(|p| p.is_file() && p.extension().and_then(|v|v.to_str()).is_some_and(|v|matches!(v.to_ascii_lowercase().as_str(),"jpg"|"jpeg"|"png"|"webp"))) {
            self.dropped_image(file.clone(),cx);
            return;
        }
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
                                    .py(px(if self.pages.narrow { 5. } else { 9. }))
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
                            match gk {
                                crate::gamepad::GamepadKind::DualSenseWired => "DS5",
                                crate::gamepad::GamepadKind::XInput => "XBOX",
                            },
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

    /// v2.0 硬边瑞士水平全局导航栏（默认模式：去胶囊、01–09 编目索引、3px 强调底线、右侧 Ctrl+K/主题/存档控制簇）。
    fn render_top_capsule_dock(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let et = crate::design::tokens::EditorialTokens::from_palette(p);
        let active_tab = self.state.active_tab;
        let current_theme = self.state.theme;
        let next_theme = current_theme.next();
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
        let narrow = self.pages.narrow;
        let draft_count = self.state.editor_patch.change_count();

        div()
            .w_full()
            .h(px(52.))
            .flex_shrink_0()
            .bg(p.topbar)
            .border_b_1()
            .border_color(p.hairline)
            .px(px(16.))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(10.))
            // 左侧品牌标识（开放无边框）
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .pr(px(8.))
                    .child(
                        div()
                            .w(px(26.))
                            .h(px(26.))
                            .flex_shrink_0()
                            .rounded(px(7.))
                            .overflow_hidden()
                            .child(
                                img(self.app_icon.clone())
                                    .w(px(26.))
                                    .h(px(26.))
                                    .object_fit(ObjectFit::Contain),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_family(crate::design::tokens::FONT_MONO)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .whitespace_nowrap()
                                    .child("ISAACATLAS"),
                            )
                            .when(!narrow, |el| {
                                el.child(
                                    div()
                                        .font_family(crate::design::tokens::FONT_MONO)
                                        .text_size(px(9.5))
                                        .text_color(et.accent_primary)
                                        .whitespace_nowrap()
                                        .child("ARCHIVE // 2.1"),
                                )
                            }),
                    ),
            )
            // 中央 01–09 开放流式水平页签（去硬边框，用柔角底色与圆点提示激活态）
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(3.))
                    .overflow_hidden()
                    .children(ActiveTab::ALL.into_iter().map(|tab| {
                        let selected = tab == active_tab;
                        let code = tab.badge_code();
                        let show_dot = tab == ActiveTab::Workshop && draft_count > 0;
                        let short_label = match tab {
                            ActiveTab::Overview => "总览",
                            ActiveTab::Items => "百科",
                            ActiveTab::Workshop => "工坊",
                            ActiveTab::Characters => "角色",
                            ActiveTab::Achievements => "成就",
                            ActiveTab::Planner => "推荐",
                            ActiveTab::RunHistory => "战史",
                            ActiveTab::Settings => "设置",
                        };
                        div()
                            .id(SharedString::from(format!("capsule-tab-{code}")))
                            .relative()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .px(px(if narrow { 6. } else { 8. }))
                            .py(px(7.))
                            .rounded(px(9.))
                            .bg(if selected {
                                p.card
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| {
                                if selected {
                                    s.bg(p.card)
                                } else {
                                    s.bg(p.card_hover).text_color(p.text)
                                }
                            })
                            .active(|s| s.bg(p.card_active))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.))
                            .when(selected, |el| {
                                el.child(
                                    div()
                                        .w(px(5.))
                                        .h(px(5.))
                                        .rounded(px(999.))
                                        .bg(et.accent_primary),
                                )
                            })
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                if this.state.active_tab != tab {
                                    this.state.active_tab = tab;
                                    this.pages.full_object_item = None;
                                    this.state.bump_motion();
                                }
                                this.state.selected_item_id = None;
                                this.state.show_save_popover = false;
                                cx.notify();
                            }))
                            .when(!narrow && !selected, |el| {
                                el.child(
                                    div()
                                        .font_family(crate::design::tokens::FONT_MONO)
                                        .font_features(crate::design::tabular_nums())
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_muted)
                                        .child(code),
                                )
                            })
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(if selected {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if selected {
                                        p.text
                                    } else {
                                        p.text_secondary
                                    })
                                    .child(if narrow { short_label } else { tab.label_zh() }),
                            )
                            .when(show_dot, |el| {
                                el.child(
                                    div()
                                        .w(px(6.))
                                        .h(px(6.))
                                        .rounded(px(999.))
                                        .bg(et.accent_primary),
                                )
                            })
                    })),
            )
            // 右侧控制簇：去重框，采用柔和分级圆角（搜索 10px、按钮 8px）
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .when_some(self.state.gamepad_kind, |el, gk| {
                        el.child(motion::vektor_status_pill(
                            match gk {
                                crate::gamepad::GamepadKind::DualSenseWired => "DS5",
                                crate::gamepad::GamepadKind::XInput => "XBOX",
                            },
                            p.success,
                            p.success_soft,
                            p.success,
                        ))
                    })
                    .child(
                        div()
                            .id("top-cmd-palette-trigger")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .px(px(9.))
                            .py(px(5.))
                            .rounded(px(10.))
                            .bg(p.card)
                            .hover(|s| s.bg(p.card_hover))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.open_command_palette(w, cx);
                            }))
                            .when(!narrow, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_secondary)
                                        .child("命令"),
                                )
                            })
                            .child(crate::design::foundation::kbd_hint(p, "Ctrl+K")),
                    )
                    .child(
                        div()
                            .id("capsule-theme-next")
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .px(px(8.))
                            .py(px(5.))
                            .rounded(px(8.))
                            .bg(p.card)
                            .hover(|s| s.bg(p.card_hover))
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
                                    .w(px(16.))
                                    .h(px(16.))
                                    .flex_shrink_0()
                                    .rounded(px(4.))
                                    .overflow_hidden()
                                    .child(
                                        img(current_door)
                                            .w(px(16.))
                                            .h(px(16.))
                                            .object_fit(ObjectFit::Cover),
                                    ),
                            )
                            .when(!narrow, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(current_theme.label_zh()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("capsule-save-trigger")
                            .flex_shrink_0()
                            .max_w(px(if narrow { 132. } else { 166. }))
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(8.))
                            .bg(if popover_open { p.accent_soft } else { p.card })
                            .hover(|s| s.bg(p.card_hover))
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
                                    .rounded(px(999.))
                                    .flex_shrink_0()
                                    .bg(save_dot_color),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .font_family(crate::design::tokens::FONT_MONO)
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
            )
    }

    /// L4 全局状态与事务层（跨页持久化待提交草稿、校验状态与快捷动作）。
    fn render_global_transaction_bar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let et = crate::design::tokens::EditorialTokens::from_palette(p);
        let patch = &self.state.editor_patch;
        let total = patch.change_count();
        let has_save = self.state.active_snapshot.is_some();
        let writable = self
            .state
            .active_snapshot
            .as_ref()
            .is_some_and(|s| s.layout.writable());
        let locked = self.state.isaac_running || !writable;
        let layout_tag = self
            .state
            .active_snapshot
            .as_ref()
            .map(|s| {
                format!(
                    "{} · {}",
                    s.layout.game().display_zh(),
                    if writable { "可写" } else { "只读" }
                )
            })
            .unwrap_or_else(|| "公开资料库模式（未载入存档）".to_string());
        let status_dot = if self.state.isaac_running {
            p.warning
        } else if total > 0 {
            et.accent_primary
        } else if has_save {
            p.success
        } else {
            p.text_muted
        };
        let dirty = total > 0;
        let show_inspector_btn = matches!(
            self.state.active_tab,
            ActiveTab::Items | ActiveTab::Characters | ActiveTab::Achievements
        );
        let breakdown = if dirty {
            let mut parts = Vec::new();
            if !patch.marks.is_empty() {
                parts.push(format!("标记 {}", patch.marks.len()));
            }
            if !patch.achievements.is_empty() {
                parts.push(format!("成就 {}", patch.achievements.len()));
            }
            if !patch.collected_items.is_empty() {
                parts.push(format!("道具 {}", patch.collected_items.len()));
            }
            if !patch.completed_challenges.is_empty() {
                parts.push(format!("挑战 {}", patch.completed_challenges.len()));
            }
            let counter_edits = patch.counters.len()
                + usize::from(patch.shop_donation_coins.is_some())
                + usize::from(patch.greed_donation_coins.is_some())
                + usize::from(patch.eden_tokens.is_some())
                + usize::from(patch.win_streak.is_some())
                + usize::from(patch.best_streak.is_some());
            if counter_edits > 0 {
                parts.push(format!("计数 {counter_edits}"));
            }
            if parts.is_empty() {
                format!("待提交 {total} 项存档变更")
            } else {
                format!("待提交 {total} 项（{}）", parts.join(" · "))
            }
        } else if self.state.isaac_running {
            "检测到游戏运行中 · 写入已自动加锁保护".to_string()
        } else {
            self.state.status_message.clone()
        };

        div()
            .w_full()
            .h(px(38.))
            .flex_shrink_0()
            .bg(if dirty { et.modified_bg } else { p.topbar })
            .border_t_1()
            .border_color(if dirty { et.modified_bar } else { p.hairline })
            .px(px(16.))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .overflow_hidden()
                    .child(crate::design::foundation::status_dot(
                        if dirty { et.modified_bar } else { status_dot },
                        7.0,
                    ))
                    .child(crate::design::foundation::status_badge(
                        layout_tag,
                        if has_save { p.text } else { p.text_muted },
                        p.card,
                        p.border,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(if dirty {
                                crate::design::tokens::FONT_MONO
                            } else {
                                crate::design::tokens::FONT_LATIN
                            })
                            .font_features(crate::design::tabular_nums())
                            .text_xs()
                            .font_weight(if dirty {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if dirty { et.accent_deep } else { p.text_secondary })
                            .child(breakdown),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .when(show_inspector_btn, |el| {
                        let open = self.pages.inspector_open;
                        el.child(
                            div()
                                .id("tx-toggle-inspector")
                                .cursor_pointer()
                                .px(px(9.))
                                .py(px(4.))
                                .rounded(px(6.))
                                .bg(p.card)
                                .font_family(crate::design::tokens::FONT_MONO)
                                .text_size(px(11.))
                                .text_color(p.text_secondary)
                                .hover(|s| s.bg(p.accent_soft).text_color(p.accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.pages.inspector_open = !this.pages.inspector_open;
                                    cx.notify();
                                }))
                                .child(if open { "收起 Inspector ]" } else { "展开 Inspector [" }),
                        )
                    })
                    .when(dirty, |el| {
                        el.child(
                            div()
                                .id("tx-discard-draft")
                                .cursor_pointer()
                                .px(px(10.))
                                .py(px(4.))
                                .rounded(px(7.))
                                .bg(p.card)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.danger)
                                .hover(|s| s.bg(p.danger_soft))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.editor_patch.clear();
                                    this.state.pending_write = None;
                                    this.state.merge_draft = false;
                                    this.pages.review = false;
                                    this.show_toast(true, "已清空全部未提交草稿", cx);
                                    cx.notify();
                                }))
                                .child("清空草稿"),
                        )
                        .child(
                            div()
                                .id("tx-open-review")
                                .cursor_pointer()
                                .px(px(12.))
                                .py(px(4.))
                                .rounded(px(7.))
                                .bg(if locked { p.warning } else { p.accent })
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.on_accent)
                                .hover(|s| s.bg(p.accent_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.to_draft();
                                    cx.notify();
                                }))
                                .child("差异预览 / 提交 (Ctrl+S)"),
                        )
                    })
                    .when(!dirty && has_save, |el| {
                        el.child(
                            div()
                                .id("tx-quick-backup")
                                .cursor_pointer()
                                .px(px(10.))
                                .py(px(4.))
                                .rounded(px(7.))
                                .bg(p.card)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_secondary)
                                .hover(|s| s.bg(p.card_hover).text_color(p.text))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.create_manual_backup();
                                    let msg = this.state.status_message.clone();
                                    this.show_toast(true, msg, cx);
                                    cx.notify();
                                }))
                                .child("即时备份"),
                        )
                    }),
            )
    }

    /// 键盘快捷键全局分发（Ctrl+K / Ctrl+S / Alt+1..9 / Esc / [ ] / /）。
    fn handle_global_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;

        // 1. Ctrl+K / Cmd+K 始终切换命令中枢
        if key.eq_ignore_ascii_case("k") && (mods.control || mods.platform) && !mods.alt {
            if self.command_palette_open {
                self.close_command_palette(cx);
            } else {
                self.open_command_palette(window, cx);
            }
            cx.stop_propagation();
            return;
        }

        // 2. 命令中枢打开时的专属导航
        if self.command_palette_open {
            match key {
                "escape" => {
                    self.close_command_palette(cx);
                    cx.stop_propagation();
                }
                "down" => {
                    let query = self.command_input.read(cx).value().to_string();
                    let count = self.build_command_palette_items(&query).len();
                    if count > 0 {
                        self.command_palette_index = (self.command_palette_index + 1) % count;
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "up" => {
                    let query = self.command_input.read(cx).value().to_string();
                    let count = self.build_command_palette_items(&query).len();
                    if count > 0 {
                        self.command_palette_index = if self.command_palette_index == 0 {
                            count - 1
                        } else {
                            self.command_palette_index - 1
                        };
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "enter" => {
                    let query = self.command_input.read(cx).value().to_string();
                    let items = self.build_command_palette_items(&query);
                    if let Some(item) = items
                        .get(self.command_palette_index)
                        .or_else(|| items.first())
                    {
                        let action = item.action.clone();
                        self.execute_palette_action(action, window, cx);
                    }
                    cx.stop_propagation();
                }
                _ => {}
            }
            return;
        }

        // 3. Ctrl+S 打开差异预览/提交
        if key.eq_ignore_ascii_case("s") && (mods.control || mods.platform) && !mods.alt {
            if self.state.editor_patch.change_count() > 0 {
                self.to_draft();
                cx.notify();
                cx.stop_propagation();
            }
            return;
        }

        // 4. Alt+1..9 快捷切换 01–09 页面
        if mods.alt && !mods.control && !mods.platform {
            if let Some(idx) = match key {
                "1" => Some(0),
                "2" => Some(1),
                "3" => Some(2),
                "4" => Some(3),
                "5" => Some(4),
                "6" => Some(5),
                "7" => Some(6),
                "8" => Some(7),
                "9" => Some(8),
                _ => None,
            } {
                if let Some(&tab) = ActiveTab::ALL.get(idx) {
                    self.state.active_tab = tab;
                    self.pages.full_object_item = None;
                    self.state.selected_item_id = None;
                    self.state.show_save_popover = false;
                    self.state.bump_motion();
                    cx.notify();
                    cx.stop_propagation();
                }
                return;
            }
        }

        // 5. Escape 逐层退出
        if key == "escape" {
            if self.state.show_save_popover {
                self.state.show_save_popover = false;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if self.state.show_timeline_modal {
                self.state.show_timeline_modal = false;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if self.pages.full_object_item.is_some() {
                self.pages.full_object_item = None;
                self.state.selected_item_id = None;
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if self.state.selected_item_id.is_some() {
                self.state.selected_item_id = None;
                cx.notify();
                cx.stop_propagation();
                return;
            }
        }

        // 6. Ctrl+[ / Ctrl+] 或在未聚焦输入框时按 [ / ] 折叠或展开 Inspector
        let root_focused = self.focus_handle.is_focused(window);
        if (key == "[" || key == "]") && (mods.control || mods.platform || (root_focused && !mods.modified())) {
            self.pages.inspector_open = if key == "[" {
                true
            } else if key == "]" {
                false
            } else {
                !self.pages.inspector_open
            };
            cx.notify();
            cx.stop_propagation();
            return;
        }

        // 7. 未聚焦输入框时按 / 聚焦当前页搜索框
        if key == "/" && root_focused && !mods.modified() {
            match self.state.active_tab {
                ActiveTab::Items => self.search_input.update(cx, |s, cx| s.focus(window, cx)),
                ActiveTab::Achievements => {
                    self.ach_search_input.update(cx, |s, cx| s.focus(window, cx))
                }
                ActiveTab::Workshop => self.sheet_search.update(cx, |s, cx| s.focus(window, cx)),
                ActiveTab::RunHistory => {
                    self.run_search_input.update(cx, |s, cx| s.focus(window, cx))
                }
                ActiveTab::Planner => {
                    self.goal_search_input.update(cx, |s, cx| s.focus(window, cx))
                }
                _ => self.open_command_palette(window, cx),
            }
            cx.stop_propagation();
        }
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
                    .top(px(58.))
                    .right(px(16.))
                    .w(px(356.))
                    .max_h(px(520.))
                    .rounded(px(20.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.modal_shadows())
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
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
        let _border_col = if ok { p.success } else { p.danger };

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
                    .px(px(16.))
                    .py(px(10.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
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
                            .rounded(px(999.))
                            .flex_shrink_0()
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

        // 删除与顶部进度带重复的「已解锁成就/图鉴已收集」，聚焦高价值 Q4/Q3 缺失缺口（直接落于连续画布）
        let _ = (ach_unlocked, collected, total_items);
        let hero_card = div()
            .w_full()
            .h_full()
            .p(px(20.))
            .rounded(px(20.))
            .bg(p.card)
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .font_family(crate::design::tokens::FONT_MONO)
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child("PRIORITY GAPS // 优先补全缺口"),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child("高阶未解锁核心道具"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .id("ov-gap-q4")
                            .cursor_pointer()
                            .p(px(14.))
                            .rounded(px(14.))
                            .bg(p.card_alt)
                            .hover(|s| s.bg(p.card_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.quality_filter = QualityFilter::Exact(4);
                                this.state.state_filter = Some(ItemState::Locked);
                                this.state.page_index = 0;
                                this.state.active_tab = ActiveTab::Items;
                                cx.notify();
                            }))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child("品质 4 确定未解锁"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child("点击直达图鉴 Q4 未解锁筛选"),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family(crate::design::tokens::FONT_MONO)
                                    .font_features(crate::design::tabular_nums())
                                    .text_size(px(30.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.danger)
                                    .child(if report.is_some() {
                                        q4_locked.to_string()
                                    } else {
                                        "—".into()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("ov-gap-q3")
                            .cursor_pointer()
                            .p(px(14.))
                            .rounded(px(14.))
                            .bg(p.card_alt)
                            .hover(|s| s.bg(p.card_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.quality_filter = QualityFilter::Exact(3);
                                this.state.state_filter = Some(ItemState::Locked);
                                this.state.page_index = 0;
                                this.state.active_tab = ActiveTab::Items;
                                cx.notify();
                            }))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child("品质 3 确定未解锁"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child("点击直达图鉴 Q3 未解锁筛选"),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family(crate::design::tokens::FONT_MONO)
                                    .font_features(crate::design::tabular_nums())
                                    .text_size(px(30.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.warning)
                                    .child(if report.is_some() {
                                        q3_locked.to_string()
                                    } else {
                                        "—".into()
                                    }),
                            ),
                    ),
            );

        // 游戏化「下一局首推任务简报」视觉主焦点（非对称圆角 + 大型像素角色/首领穿插 + 曲线色域）
        let et = crate::design::tokens::EditorialTokens::from_palette(p);
        let spotlight_card = match spotlight_rec {
            Some(rec) => {
                let primary_mark = rec.targets.iter().find_map(|t| t.mark_kind);
                let char_id = rec.character_id;
                let reward_target = rec.targets.iter().find(|t| t.reward_item_id.is_some()).cloned()
                    .or_else(|| rec.targets.first().cloned());

                // 取消人物与首领头像的方框包裹，让原版像素素材直接浮于流式构图之上
                let char_portrait: Option<AnyElement> = char_id
                    .and_then(|cid| self.state.char_image(cid))
                    .map(|image| {
                        img(image)
                            .w(px(64.))
                            .h(px(64.))
                            .flex_shrink_0()
                            .object_fit(ObjectFit::Contain)
                            .into_any_element()
                    });

                let boss_portrait: Option<AnyElement> = primary_mark
                    .and_then(|mk| self.state.boss_image(mk))
                    .map(|image| {
                        img(image)
                            .w(px(62.))
                            .h(px(62.))
                            .flex_shrink_0()
                            .object_fit(ObjectFit::Contain)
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

                    div()
                        .id("ov-spotlight-reward")
                        .w_full()
                        .min_w_0()
                        .cursor(if item_id.is_some() {
                            CursorStyle::PointingHand
                        } else {
                            CursorStyle::Arrow
                        })
                        .px(px(14.))
                        .py(px(10.))
                        .rounded(px(14.))
                        .bg(p.card_alt)
                        .when_some(item_id, |el, iid| {
                            el.hover(|s| s.bg(p.card_hover))
                                .active(|s| s.bg(p.card_active))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    this.state.selected_item_id = Some(iid);
                                    cx.notify();
                                }))
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(12.))
                        .when_some(resolved_img, |el, image| {
                            el.child(
                                img(image)
                                    .w(px(40.))
                                    .h(px(40.))
                                    .flex_shrink_0()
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
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_base()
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
                                            "点击直达完整道具档案 →"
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
                    .relative()
                    .w_full()
                    .h_full()
                    .overflow_hidden()
                    .rounded_tl(px(24.))
                    .rounded_br(px(24.))
                    .rounded_tr(px(8.))
                    .rounded_bl(px(8.))
                    .bg(p.card)
                    .child(crate::design::editorial::fluid_hero_sweep(
                        et.curve_primary,
                        et.curve_secondary,
                    ))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h_full()
                            .p(px(20.))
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
                                            .gap(px(7.))
                                            .child(div().w(px(8.)).h(px(8.)).rounded(px(999.)).bg(p.accent))
                                            .child(
                                                div()
                                                    .font_family(crate::design::tokens::FONT_MONO)
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.accent)
                                                    .child("NEXT RUN MISSION // 下一局首推目标"),
                                            ),
                                    )
                                    .child(pill(&rec.route_label_zh, p.accent, p.accent_soft)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(14.))
                                    .when_some(char_portrait, |el, cp| el.child(cp))
                                    .when(has_both_portraits, |el| {
                                        el.child(
                                            div()
                                                .font_family(crate::design::tokens::FONT_MONO)
                                                .text_base()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.accent)
                                                .child("──▶"),
                                        )
                                    })
                                    .when_some(boss_portrait, |el, bp| el.child(bp))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.))
                                            .child(
                                                div()
                                                    .text_xl()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(rec.character_name_zh),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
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
                                    .py(px(9.))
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
                                        this.state.active_tab = ActiveTab::Planner;
                                        this.state.bump_motion();
                                        cx.notify();
                                    }))
                                    .child("进入下一局任务简报 →"),
                            ),
                    )
            }
            None => div()
                .w_full()
                .h_full()
                .p(px(22.))
                .rounded(px(20.))
                .bg(p.card)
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
            .rounded(px(20.))
            .bg(p.card)
            .flex()
            .flex_col()
            .gap(px(10.))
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
                    .py(px(8.))
                    .rounded(px(10.))
                    .hover(|s| s.bg(p.card_alt))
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
            .child(self.overview_progress(p,cx))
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
        let et = crate::design::tokens::EditorialTokens::from_palette(p);
        // 清理旧版 Cards 卡片视图：统一收口至 Browse（面向对象矩阵/索引/对比/关系）
        let mode = if self.state.items_view_mode == ItemsViewMode::Cards {
            ItemsViewMode::Browse
        } else {
            self.state.items_view_mode
        };
        let unl_count = self.state.catalog.unlockables.len();
        let mode_bar = div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .children([
                ("02.1", ItemsViewMode::Browse, format!("道具图鉴 ({})", self.state.catalog.items.len())),
                ("02.2", ItemsViewMode::Book, "分类百科 (1,112)".into()),
                ("02.3", ItemsViewMode::Unlockables, format!("掉落解锁 ({unl_count})")),
                ("02.4", ItemsViewMode::FarmingGuide, "同池速刷".to_string()),
                ("02.5", ItemsViewMode::Finder, "本地识图".into()),
                ("02.6", ItemsViewMode::Lab, "道具实验室".into()),
            ].into_iter().map(|(code, m, label)| {
                let active = m == mode;
                div()
                    .id(SharedString::from(format!("items-mode-{m:?}")))
                    .cursor_pointer()
                    .py(px(7.))
                    .px(px(12.))
                    .rounded(px(10.))
                    .bg(if active { p.card } else { rgba(0x00000000) })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .hover(|s| if active { s } else { s.bg(p.card_hover) })
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.studio_search.update(cx, |s, c| s.set_value("", w, c));
                        this.studio.page = 0;
                        this.pages.full_object_item = None;
                        this.state.items_view_mode = m;
                        this.state.bump_motion();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(6.))
                            .h(px(6.))
                            .rounded(px(999.))
                            .bg(if active { et.accent_primary } else { rgba(0x00000000) }),
                    )
                    .child(
                        div()
                            .font_family(crate::design::tokens::FONT_MONO)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if active { et.accent_primary } else { p.text_muted })
                            .child(code),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                            .text_color(if active { p.text } else { p.text_secondary })
                            .child(label),
                    )
            }));

        if mode==ItemsViewMode::Browse {
            let content=self.item_index(p,cx);
            return div().size_full().min_h_0().flex().flex_col().gap(px(9.)).child(mode_bar.flex_shrink_0()).child(content).into_any_element();
        }
        if mode == ItemsViewMode::Lab {
            let content = self.render_lab(p, cx);
            return div().size_full().min_h_0().flex().flex_col().gap(px(9.)).child(mode_bar.flex_shrink_0()).child(div().flex_1().min_h_0().w_full().child(content)).into_any_element();
        }
        if matches!(mode,ItemsViewMode::Book|ItemsViewMode::Finder){
            let page=if mode==ItemsViewMode::Book{self.render_book(p,cx)}else{self.render_finder(p,cx)};
            return div().flex().flex_col().gap(px(14.)).child(mode_bar).child(page).into_any_element();
        }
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
            .child(self.batch_bar(p,cx))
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
                            .child(self.item_research(item.id,p,cx))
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
        let ach_ids=filtered.iter().map(|a|a.id).collect::<Vec<_>>();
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
            .when(has_save && total>0, |el|{
                use crate::views::studio::{row,label,act};
                let mut actions=row().child(label(p,format!("筛选结果共 {total} 项，包含其他页")));
                for (value,title) in [(true,"加入解锁草稿"),(false,"加入取消草稿")]{
                    let ids=ach_ids.clone();
                    actions=actions.child(act(p,cx,format!("batch-ach{value}"),title,false,move|a,_,_|{
                        for &k in &ids{a.state.editor_patch.achievements.insert(k,value);}
                        a.to_draft();
                    }));
                }
                el.child(actions)
            })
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
        let et = crate::design::tokens::EditorialTokens::from_palette(p);
        let pmode = self.state.planner_view_mode;
        let pinned_n = self.state.prefs.pinned_goals.len();
        // 开放式无框双模式切换条
        let planner_mode_bar = div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .children([
                ("07.1", PlannerViewMode::Routes, "任务简报与路线决策".to_string()),
                (
                    "07.2",
                    PlannerViewMode::GoalWizard,
                    if pinned_n > 0 {
                        format!("目标反查与前置链 · 已钉选 {pinned_n}")
                    } else {
                        "目标反查与前置链".to_string()
                    },
                ),
            ].into_iter().map(|(code, m, label)| {
                let active = m == pmode;
                div()
                    .id(SharedString::from(format!("planner-mode-{m:?}")))
                    .cursor_pointer()
                    .py(px(7.))
                    .px(px(14.))
                    .rounded(px(10.))
                    .bg(if active { p.card } else { rgba(0x00000000) })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(7.))
                    .hover(|s| if active { s } else { s.bg(p.card_hover) })
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.state.planner_view_mode = m;
                        this.state.bump_motion();
                        cx.notify();
                    }))
                    .when(active, |el| {
                        el.child(div().size(px(6.)).rounded(px(999.)).bg(et.accent_primary))
                    })
                    .child(
                        div()
                            .font_family(crate::design::tokens::FONT_MONO)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if active { et.accent_primary } else { p.text_muted })
                            .child(code),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                            .text_color(if active { p.text } else { p.text_secondary })
                            .child(label),
                    )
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

        use crate::views::pages::{mono, pane_title, stack};
        let chosen = self.pages.plan.min(recs.len().saturating_sub(1));
        let mut list = div()
            .id("planning-route-list")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.));
        for (i, r) in recs.iter().enumerate() {
            let selected = i == chosen;
            let mut entry = div()
                .id(SharedString::from(format!("planning-route-{i}")))
                .flex()
                .gap(px(10.))
                .items_center()
                .px(px(12.))
                .py(px(10.))
                .rounded(px(12.))
                .cursor_pointer()
                .bg(if selected { p.card } else { rgba(0x00000000) })
                .hover(move |s| if selected { s } else { s.bg(p.card_hover) })
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.pages.plan = i;
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(6.))
                        .rounded(px(999.))
                        .flex_shrink_0()
                        .bg(if selected { et.accent_primary } else { rgba(0x00000000) }),
                )
                .child(mono(p, format!("{:02}", i + 1)));
            if let Some(im) = r.character_id.and_then(|id| self.state.char_image(id)) {
                entry = entry.child(img(im).size(px(34.)));
            }
            list = list.child(
                entry.child(
                    stack()
                        .flex_1()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(if selected { FontWeight::BOLD } else { FontWeight::SEMIBOLD })
                                .text_color(if selected { p.text } else { p.text_secondary })
                                .child(r.character_name_zh.clone()),
                        )
                        .child(crate::views::studio::label(
                            p,
                            format!("{} · {} 个目标", r.route_label_zh, r.targets.len()),
                        )),
                ),
            );
        }
        // 左侧候选方案直接排布在连续画布上（无封闭框体）
        let rail = stack()
            .w(relative(0.27))
            .flex_shrink_0()
            .gap(px(4.))
            .child(pane_title(p, format!("候选简报  {}", recs.len())))
            .child(list);

        stack().size_full().min_w_0().overflow_hidden().gap(px(10.))
            .child(planner_mode_bar)
            // 无框策略分段条 + inline 规则注释
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(6.))
                            .children(RouteStrategy::ALL.into_iter().map(|st| {
                                let is_act = st == active;
                                div()
                                    .id(SharedString::from(format!("strat-{st:?}")))
                                    .flex_1()
                                    .min_w(px(if self.pages.narrow { 84. } else { 120. }))
                                    .cursor_pointer()
                                    .px(px(if self.pages.narrow { 8. } else { 12. }))
                                    .py(px(if self.pages.narrow { 6. } else { 9. }))
                                    .rounded(px(12.))
                                    .bg(if is_act { p.card } else { p.card_alt })
                                    .hover(|s| if is_act { s } else { s.bg(p.card_hover) })
                                    .active(|s| s.bg(p.card_active))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.pages.plan = 0;
                                        this.state.set_strategy(st);
                                        cx.notify();
                                    }))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .when(is_act, |el| {
                                                el.child(
                                                    div()
                                                        .size(px(6.))
                                                        .rounded(px(999.))
                                                        .bg(et.accent_primary),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(if is_act { et.accent_primary } else { p.text })
                                                    .child(if self.pages.narrow {
                                                        match st {
                                                            RouteStrategy::Quality4First => "四级道具",
                                                            RouteStrategy::Quality3PlusFirst => "三级以上",
                                                            RouteStrategy::CharacterUnlockFirst => "解锁角色",
                                                            RouteStrategy::MultiTargetSingleRun => "多目标",
                                                            RouteStrategy::AllAchievementsFirst => "全成就",
                                                        }
                                                    } else {
                                                        st.display_zh()
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(match &self.state.report {
                                                Some(r) => format!(
                                                    "{} 条简报",
                                                    r.recommendations.get(&st).map(|v| v.len()).unwrap_or(0)
                                                ),
                                                None => "需加载存档".into(),
                                            }),
                                    )
                            })),
                    )
                    .child(
                        div()
                            .px(px(4.))
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!("策略说明：{desc}")),
                    ),
            )
            .when(self.state.report.is_none(), |el| {
                el.child(
                    div()
                        .p(px(32.))
                        .rounded(px(20.))
                        .bg(p.card)
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .text_sm()
                                .text_color(p.text_secondary)
                                .child("尚未加载存档，无法生成个性化下一局任务简报。"),
                        )
                        .child(
                            div()
                                .id("plan-import")
                                .cursor_pointer()
                                .px(px(16.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(p.accent)
                                .hover(|s| s.bg(p.accent_hover))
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
                        .rounded(px(20.))
                        .bg(p.card)
                        .text_sm()
                        .text_color(p.text_muted)
                        .child("当前策略与已加载资料库下暂无确定可推荐目标。"),
                )
            })
            .child(div().flex().flex_1().min_h_0().gap(px(16.)).when(!recs.is_empty(),|el|el.child(rail))
                .child(div().id(SharedString::from(format!("selected-plan-{chosen}"))).flex_1().min_w_0().min_h_0().overflow_y_scroll()
                    .children(recs.into_iter().enumerate().skip(chosen).take(1).map(|(idx, rec)| {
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
                        // 无框大型像素角色与首领立绘（76px / 72px，直接悬于流体曲线背景之上）
                        let char_avatar: Option<AnyElement> = char_id
                            .and_then(|cid| self.state.char_image(cid))
                            .map(|image| {
                                img(image)
                                    .w(px(76.))
                                    .h(px(76.))
                                    .flex_shrink_0()
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element()
                            });
                        let boss_avatar: Option<AnyElement> = primary_mark
                            .and_then(|mk| self.state.boss_image(mk))
                            .map(|image| {
                                img(image)
                                    .w(px(72.))
                                    .h(px(72.))
                                    .flex_shrink_0()
                                    .object_fit(ObjectFit::Contain)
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
                            targets.chunks(if self.pages.narrow { 1 } else { 2 }).map(|c| c.to_vec()).collect();

                        // 任务简报式构图：非对称圆角曲线横幅 + 无框大角色/Boss 视觉穿插 + 开放奖励陈列
                        let card = div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            .pb(px(12.))
                            // 顶部：非对称流体曲线任务简报头图
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .overflow_hidden()
                                    .rounded_tl(px(24.))
                                    .rounded_tr(px(10.))
                                    .rounded_br(px(24.))
                                    .rounded_bl(px(10.))
                                    .bg(p.card)
                                    .child(crate::design::editorial::fluid_hero_sweep(
                                        et.curve_primary,
                                        et.curve_secondary,
                                    ))
                                    .child(
                                        div()
                                            .relative()
                                            .w_full()
                                            .p(px(22.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(16.))
                                            // 简报编号 + 主标题 + 条件标记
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
                                                            .flex_col()
                                                            .gap(px(4.))
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(8.))
                                                                    .child(
                                                                        div()
                                                                            .font_family(crate::design::tokens::FONT_MONO)
                                                                            .text_size(px(11.))
                                                                            .font_weight(FontWeight::BOLD)
                                                                            .text_color(et.accent_primary)
                                                                            .child(format!("MISSION BRIEFING #{:02}", idx + 1)),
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
                                                                    .text_size(px(22.))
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
                                            // 视觉穿插行：出战角色 ━━▶ 目标路线与首领（无子盒描边）
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap(px(18.))
                                                    // 左侧：出战角色无框大图 + 简介
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(230.))
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(px(14.))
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
                                                                            .font_family(crate::design::tokens::FONT_MONO)
                                                                            .text_size(px(10.5))
                                                                            .text_color(p.text_muted)
                                                                            .child("出战角色 // CHARACTER"),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_base()
                                                                            .font_weight(FontWeight::BOLD)
                                                                            .text_color(p.text)
                                                                            .child(rec.character_name_zh),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .text_color(p.text_secondary)
                                                                            .line_height(relative(1.45))
                                                                            .child(char_intro),
                                                                    ),
                                                            ),
                                                    )
                                                    // 中央路线穿插箭头
                                                    .when(!self.pages.narrow, |el| {
                                                        el.child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .items_center()
                                                                .gap(px(3.))
                                                                .px(px(4.))
                                                                .child(
                                                                    div()
                                                                        .font_family(crate::design::tokens::FONT_MONO)
                                                                        .text_size(px(11.))
                                                                        .font_weight(FontWeight::BOLD)
                                                                        .text_color(et.accent_primary)
                                                                        .child("━━▶"),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .font_family(crate::design::tokens::FONT_MONO)
                                                                        .text_size(px(9.5))
                                                                        .text_color(p.text_muted)
                                                                        .child("ROUTE"),
                                                                ),
                                                        )
                                                    })
                                                    // 右侧：目标首领无框大图 + 路线说明
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(230.))
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(px(14.))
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
                                                                            .items_center()
                                                                            .gap(px(6.))
                                                                            .child(
                                                                                div()
                                                                                    .font_family(crate::design::tokens::FONT_MONO)
                                                                                    .text_size(px(10.5))
                                                                                    .text_color(p.text_muted)
                                                                                    .child("目标首领 // TARGET"),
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
                                                                            .text_base()
                                                                            .font_weight(FontWeight::BOLD)
                                                                            .text_color(p.text)
                                                                            .child(rec.route_label_zh),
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
                                    ),
                            )
                            // 下方开放奖励陈列区（直接落在连续背景上，无多余嵌套描边）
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
                                        .gap(px(10.))
                                        .child(crate::design::editorial::section_marker(
                                            p,
                                            "REWARD",
                                            if all_char_unlock {
                                                "预计解锁角色"
                                            } else {
                                                "预计产出奖励（点击查看完整档案）"
                                            },
                                            Some(format!("{total_targets} 项收益").into()),
                                        ))
                                        .children(target_rows.into_iter().enumerate().map(
                                            |(ridx, row)| {
                                                let single = row.len() == 1;
                                                div()
                                                    .w_full()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_row()
                                                    .gap(px(10.))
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
                                                                            img(image)
                                                                                .w(px(44.))
                                                                                .h(px(44.))
                                                                                .flex_shrink_0()
                                                                                .object_fit(
                                                                                    ObjectFit::Contain,
                                                                                )
                                                                                .into_any_element()
                                                                        });
                                                                let item_effect_raw = self
                                                                    .state
                                                                    .catalog
                                                                    .items
                                                                    .iter()
                                                                    .find(|d| d.id == item_id)
                                                                    .map(|d| d.effect_zh.clone())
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
                                                                    .p(px(14.))
                                                                    .rounded(px(16.))
                                                                    .bg(p.card)
                                                                    .hover(|s| s.bg(p.card_hover))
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
                                                                    .items_center()
                                                                    .gap(px(12.))
                                                                    .when_some(item_icon, |el, ic| el.child(ic))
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
                                                                            .child(crate::design::editorial::semantic_inline_effect_row(
                                                                                p,
                                                                                &item_effect_raw,
                                                                            )),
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
                                                                        img(image)
                                                                            .w(px(42.))
                                                                            .h(px(42.))
                                                                            .flex_shrink_0()
                                                                            .object_fit(
                                                                                ObjectFit::Contain,
                                                                            )
                                                                            .into_any_element()
                                                                    });

                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .p(px(14.))
                                                                    .rounded(px(16.))
                                                                    .bg(p.card)
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(12.))
                                                                    .when_some(char_reward_icon, |el, ic| el.child(ic))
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

        // 1. 导航与界面布局热切换卡（柔和分级圆角，无厚重描边）
        let nav_layout_card = div()
            .w_full()
            .p(px(18.))
            .rounded(px(18.))
            .bg(p.card)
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
                                NavLayout::TopCapsule,
                                "水平顶部导航栏（推荐）",
                                "开放式水平导航通栏，集成 01–09 编目页签、Ctrl+K 命令中枢、四主题切换与右侧存档浮层，释放 100% 横向视野。",
                            ),
                            (
                                NavLayout::Sidebar,
                                "左侧目录导航栏（兼容模式）",
                                "经典左侧目录树布局，同屏常驻展示 Steam 账号与 1–3 号存档槽位。",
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
                                .p(px(14.))
                                .rounded(px(12.))
                                .bg(if active { p.card_selected } else { p.card_alt })
                                .when(active, |el| el.border_1().border_color(p.accent))
                                .hover(|s| {
                                    if active {
                                        s
                                    } else {
                                        s.bg(p.card_hover)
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

        // 1.5 动态效果与减少动态（Reduced Motion）开关
        let rm_pref = self.state.prefs.reduce_motion;
        let rm_effective = crate::design::motion::is_reduced_motion(cx);
        let reduce_motion_card = div()
            .w_full()
            .p(px(18.))
            .rounded(px(18.))
            .bg(p.card)
            .flex()
            .flex_col()
            .gap(px(10.))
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
                                    .child("动态效果与减少动态（Reduced Motion）"),
                            )
                            .child(motion::vektor_status_pill(
                                if rm_effective { "当前：已减少动态 0ms" } else { "当前：克制动效" },
                                if rm_effective { p.info } else { p.success },
                                if rm_effective { p.info_soft } else { p.success_soft },
                                if rm_effective { p.info } else { p.success },
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("自动读取 Windows 辅助功能动画设置，支持手动覆盖"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .children([
                        (None, "跟随系统（推荐）", "读取 Windows 视觉效果动画设置"),
                        (Some(true), "强制减少动态", "全部界面过渡归零（0ms 瞬切）"),
                        (Some(false), "强制启用动效", "启用 120–220ms 单点锚点与浮层揭示"),
                    ].into_iter().map(|(val, title, desc)| {
                        let active = rm_pref == val;
                        div()
                            .id(SharedString::from(format!("set-rm-{val:?}")))
                            .flex_1()
                            .min_w(px(180.))
                            .cursor_pointer()
                            .p(px(12.))
                            .rounded(px(12.))
                            .bg(if active { p.card_selected } else { p.card_alt })
                            .when(active, |el| el.border_1().border_color(p.accent))
                            .hover(|s| if active { s } else { s.bg(p.card_hover) })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.set_reduce_motion(val);
                                crate::design::motion::sync_reduce_motion(val, cx);
                                cx.notify();
                            }))
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if active { p.accent } else { p.text })
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(desc),
                            )
                    })),
            );

        // 2. 四套主题视觉展廊（统一空间组织与柔性几何，保留全部四套色板）
        let theme_gallery_card = div()
            .w_full()
            .p(px(18.))
            .rounded(px(18.))
            .bg(p.card)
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
                            .child("四套游戏房间主题展廊"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("四套主题共享统一的开放空间与柔性几何语言，保留各自原版氛围纹理"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(AppTheme::ALL.chunks(2).map(|pair| {
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap(px(10.))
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
                                    .rounded(px(16.))
                                    .overflow_hidden()
                                    .bg(if active { p.card_selected } else { p.card_alt })
                                    .when(active, |el| el.border_2().border_color(p.accent))
                                    .hover(|s| s.bg(p.card_hover))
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
                                                    .py(px(3.))
                                                    .rounded(px(8.))
                                                    .bg(theme_pal.topbar)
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
                                                        .rounded(px(8.))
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
                                                    .rounded(px(10.))
                                                    .overflow_hidden()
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

        use crate::views::pages::{stack,surface};
        let mut nav=surface(p).w(px(if self.pages.narrow{126.}else{186.})).flex_shrink_0().p(px(7.)).gap(px(4.));
        let settings=["外观与导航","游戏与模组","版本与更新","本机环境","存档校验","备份与监听","隐私与来源"];
        for (i,name) in settings.iter().enumerate(){
            let active=self.pages.settings==i;
            nav=nav.child(div().id(SharedString::from(format!("settings-page{i}"))).cursor_pointer().rounded(px(7.)).px(px(11.)).py(px(11.))
                .text_sm().font_weight(if active{FontWeight::BOLD}else{FontWeight::MEDIUM}).bg(if active{p.accent_soft}else{p.card})
                .text_color(if active{p.accent}else{p.text_secondary}).hover(move|s|s.bg(p.card_hover))
                .on_click(cx.listener(move|a,_,_,cx|{a.pages.settings=i;cx.notify();})).child((*name).to_owned()));
        }
        let mut section=stack().gap(px(12.));
        if self.pages.settings==0 { section=section
            // 1. 导航与界面布局
            .child(nav_layout_card)
            // 1.5 减少动态（Reduced Motion）
            .child(reduce_motion_card)
            // 2. 四套硬边实色主题展廊
            .child(theme_gallery_card);
        }
        if self.pages.settings==1 { section=section
            // 3. 统一异步原生 HUD 模组管理中心
            .child(motion::with_bento_entrance(
                "set-hud-mod-card",
                self.state.motion_epoch,
                0,
                p.comet_accent,
                14.0,
                true,
                hud_mod_card,
            ));
        }
        if self.pages.settings==2 { section=section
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
            );
        }
        if self.pages.settings==3 { section=section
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
            });
        }
        if self.pages.settings==4 { section=section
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
            });
            if self.state.active_snapshot.is_none(){section=section.child(crate::views::studio::panel(p).child("请先导入存档查看文件布局和校验值。"));}
        }
        if self.pages.settings==5 { section=section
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
            });
        }
        if self.pages.settings==6 { section=section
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
                            .child("• 只读分析不会改写原档。提交草稿或在详情中直接解锁时，程序会先备份。存档和 Steam ID 留在本机。"),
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
            );
        }
        div().size_full().min_h_0().flex().gap(px(14.)).child(nav)
            .child(div().id(SharedString::from(format!("set-content{}",self.pages.settings))).flex_1().min_w_0().min_h_0().overflow_y_scroll().child(section))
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

impl Focusable for AtlasApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AtlasApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.gamepad.set_window_focused(window.is_window_active());
        self.pages.bind_source(
            self.state.active_save_path.as_deref(),
            self.state.active_snapshot.as_ref().map(|s| s.file_sha256.as_str()),
        );
        // 若旧路径设置了 selected_item_id，则统一收口至 Level 3 工作区内联完整档案（禁止普通浏览居中弹窗）
        if let Some(id) = self.state.selected_item_id.take() {
            self.pages.item = Some(id);
            self.pages.full_object_item = Some(id);
            self.state.active_tab = ActiveTab::Items;
            self.state.items_view_mode = ItemsViewMode::Browse;
        }
        let p = self.palette();
        let tab = self.state.active_tab;
        let viewport_w = f32::from(window.viewport_size().width);
        let prev_narrow = self.pages.narrow;
        self.pages.narrow = viewport_w < if self.state.nav_layout == NavLayout::Sidebar { 1180. } else { 1040. };
        if self.pages.narrow && !prev_narrow {
            self.pages.inspector_open = false;
        }
        let fixed = matches!(tab, ActiveTab::Workshop | ActiveTab::Settings | ActiveTab::RunHistory)
            || (tab == ActiveTab::Items && matches!(self.state.items_view_mode, ItemsViewMode::Browse | ItemsViewMode::Lab))
            || tab == ActiveTab::Characters
            || (tab == ActiveTab::Achievements && self.state.ach_view_mode == AchViewMode::Achievements)
            || (tab == ActiveTab::Planner && self.state.planner_view_mode == PlannerViewMode::Routes);
        let body: AnyElement = match tab {
            ActiveTab::Overview => self.render_overview(p, cx).into_any_element(),
            ActiveTab::Items => self.render_items(p, cx).into_any_element(),
            ActiveTab::Characters => self.character_matrix(p, cx),
            ActiveTab::Achievements if self.state.ach_view_mode == AchViewMode::Achievements => {
                self.achievement_index(p, cx)
            }
            ActiveTab::Achievements => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    crate::views::studio::row().child(crate::views::studio::act(
                        p,
                        cx,
                        "ach-index-return",
                        "← 返回成就解锁链",
                        false,
                        |a, _, _| {
                            a.pages.ach_cards = false;
                            a.state.ach_view_mode = AchViewMode::Achievements;
                        },
                    )),
                )
                .child(self.render_achievements(p, cx))
                .into_any_element(),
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
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_global_key_down(event, window, cx);
            }))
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
                             .when(!fixed,|el|el.overflow_y_scroll().track_scroll(&self.content_scroll))
                            .when(fixed,|el|el.overflow_hidden())
                            .p(px(if fixed{15.}else{22.}))
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(if fixed{8.}else{14.})).when(fixed,|el|el.h_full().min_h_0())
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
                    )
                    // L4 全局持久化状态与事务层（跨页保留待提交修改）
                    .child(self.render_global_transaction_bar(p, cx)),
            )
            // 水平顶栏模式：右侧硬边存档切换浮层
            .when(show_save_popover, |el| {
                el.child(self.render_save_popover_overlay(p, cx))
            })
            // 进度时间线居中弹窗（仅保留用于设置页备份时间线触发）
            .when(self.state.show_timeline_modal, |el| {
                el.child(self.render_timeline_modal(p, cx))
            })
            // 全局 Ctrl+K 命令中枢
            .when(self.command_palette_open, |el| {
                el.child(self.render_command_palette(p, cx))
            })
            // 全局顶部居中硬边浮层 Toast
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
        .py(px(2.5))
        .rounded(px(6.))
        .bg(bg)
        .font_family(crate::design::tokens::FONT_MONO)
        .font_features(crate::design::tabular_nums())
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(text.to_string())
}

fn pill_truncate(text: &str, fg: Rgba, bg: Rgba) -> impl IntoElement {
    div()
        .min_w_0()
        .max_w_full()
        .overflow_hidden()
        .px(px(7.))
        .py(px(2.5))
        .rounded(px(6.))
        .bg(bg)
        .font_family(crate::design::tokens::FONT_MONO)
        .font_features(crate::design::tabular_nums())
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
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
        .relative()
        .flex_1()
        .min_w(px(140.))
        .p(px(14.))
        .rounded(px(14.))
        .bg(p.card_alt)
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .w(px(24.))
                .h(px(3.))
                .rounded(px(999.))
                .bg(accent),
        )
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
