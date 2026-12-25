//! IsaacAtlas 桌面端完整状态机（复用 isaac-atlas-core 全部解析、资料库与分析逻辑）。

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::Image;
use isaac_atlas_core::{
    analyze_save, append_timeline_entry, apply_save_patch_bytes,
    boss_mark_kind_from_entity, build_preset_patch, build_uncollected_farming_plan_filtered,
    clone_save_to_path, collect_mod_saved_runs, compare_reports, create_backup, delete_backup,
    diff_snapshots, discover_local_machine, extract_item_tags, extract_lua_run_records_from_log,
    has_catalog_hot_rollback, hot_apply_catalog_file, hot_rollback_catalog,
    inspect_mod_environment, install_or_update_hud_mod, list_backups, list_cold_rollbacks,
    load_catalog_from_file, load_embedded_catalog, load_last_cold_update_status, load_run_history,
    load_timeline, merge_run_records, normalize_search_aliases, parse_effect_query,
    parse_save_file, restore_backup, save_run_history, summarize_run_history,
    sync_save_snapshot_to_mod, uninstall_hud_mod, validate_candidate_catalog,
    validate_last_selection, AnalysisReport, AnalyzedItem, AppPreferences, BackupRecord, Catalog,
    ChecklistLayout, ColdRollbackEntry, DiscoveryResult, EditorPreset, EffectTag,
    FarmingGuideReport, GameVersion, GoalRef, ItemState, LastColdUpdateStatus, LiveRadarTracker,
    LiveRunState, MarkCompletion, MarkKind, ModEnvironmentStatus, ParsedEffectQuery,
    ProgressTimelineEntry, RouteStrategy, RunHistorySummary, RunOutcome, RunRecapDiff, RunRecord,
    SaveComparisonReport, SavePatch, SaveSnapshot, SaveSource, SaveStats, UnlockableCategory,
    UpdateCheckResult, CHALLENGES,
};

use crate::gamepad::GamepadKind;
use crate::platform::{
    backups_dir, build_icon_cache as scan_all_icons_once, bundled_mod_source_dir,
    cli_dropped_dat_path, external_catalog_candidate_paths, history_file_path,
    synced_catalog_path, updates_dir, DecodedIconBank, IconCache, UpdateScriptOutcome,
};
use crate::run_summary_card::{
    format_run_duration, render_run_summary_card_png, RunStatsSnapshot as CardStatsSnapshot,
    RunSummaryBossKill, RunSummaryCardInput, RunSummaryFloorVisit, RunSummaryItem,
    RunSummaryOutcome, RunSummarySecondaryPlayer, RunSummaryTrinket,
};
use crate::style::AppTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavLayout {
    Sidebar,
    #[default]
    TopCapsule,
}

impl NavLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            NavLayout::Sidebar => "sidebar",
            NavLayout::TopCapsule => "top_bar",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "sidebar" | "left" => NavLayout::Sidebar,
            _ => NavLayout::TopCapsule,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            NavLayout::Sidebar => "左侧硬边导航栏",
            NavLayout::TopCapsule => "水平顶部导航栏（v2 默认）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Overview,
    Items,
    Characters,
    Achievements,
    Planner,
    RunHistory,
    Workshop,
    Settings,
}

impl ActiveTab {
    pub const ALL: [ActiveTab; 8] = [
        ActiveTab::Overview,
        ActiveTab::Items,
        ActiveTab::Workshop,
        ActiveTab::Characters,
        ActiveTab::Achievements,
        ActiveTab::Planner,
        ActiveTab::RunHistory,
        ActiveTab::Settings,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            ActiveTab::Overview => "总览",
            ActiveTab::Items => "百科全书",
            ActiveTab::Characters => "角色标记",
            ActiveTab::Achievements => "成就与挑战",
            ActiveTab::Planner => "下一局推荐",
            ActiveTab::RunHistory => "对局战史",
            ActiveTab::Workshop => "存档工坊",
            ActiveTab::Settings => "数据与设置",
        }
    }

    pub fn badge_code(self) -> &'static str {
        match self {
            ActiveTab::Overview => "01",
            ActiveTab::Items => "02",
            ActiveTab::Workshop => "03",
            ActiveTab::Characters => "04",
            ActiveTab::Achievements => "05",
            ActiveTab::Planner => "06",
            ActiveTab::RunHistory => "07",
            ActiveTab::Settings => "08",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcomeFilter {
    All,
    Victory,
    Defeat,
    Reset,
}

impl RunOutcomeFilter {
    pub fn label_zh(self) -> &'static str {
        match self {
            RunOutcomeFilter::All => "全部结局",
            RunOutcomeFilter::Victory => "通关胜利",
            RunOutcomeFilter::Defeat => "阵亡",
            RunOutcomeFilter::Reset => "重开",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemsViewMode {
    Cards,
    Book,
    Finder,
    Browse,
    Unlockables,
    FarmingGuide,
    Lab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerViewMode {
    Routes,
    GoalWizard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AchViewMode {
    Achievements,
    Challenges,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeFilter {
    All,
    Incomplete,
    Completed,
    HighPriority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkshopSubTab {
    Advanced,
    Health,
    Extras,
    Archive,
    Editor,
    Backups,
    Compare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorCategory {
    Marks,
    Counters,
    Achievements,
    Items,
    Challenges,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityFilter {
    All,
    Exact(u8),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectedFilter {
    All,
    Collected,
    Uncollected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterFilter {
    All,
    Regular,
    Tainted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AchievementFilter {
    All,
    Unlocked,
    Locked,
}

/// 统一用于渲染道具列表的视图条目（在未加载存档时也可浏览全量公开图鉴）。
#[derive(Debug, Clone)]
pub struct DisplayItem {
    pub id: u32,
    pub name_zh: String,
    pub name_en: String,
    pub item_type: String,
    pub quality: Option<u8>,
    pub effect_zh: String,
    pub effect_tags: Vec<EffectTag>,
    pub pools: Vec<String>,
    pub achievement_id: Option<u32>,
    pub state: Option<ItemState>,
    pub unlocked: Option<bool>,
    pub collected: Option<bool>,
    pub default_unlocked: bool,
    pub unlock_method_zh: String,
    pub verification_note: String,
    pub huiji_page: Option<String>,
    pub sources: Vec<(String, String)>,
}

impl DisplayItem {
    fn from_analyzed(a: &AnalyzedItem, huiji_page: Option<String>, default_unlocked: bool) -> Self {
        Self {
            id: a.id,
            name_zh: a.name_zh.clone(),
            name_en: a.name_en.clone(),
            item_type: a.item_type.clone(),
            quality: a.quality,
            effect_zh: a.effect_zh.clone(),
            effect_tags: a.effect_tags.clone(),
            pools: a.pools.clone(),
            achievement_id: a.achievement_id,
            state: Some(a.state),
            unlocked: a.unlocked,
            collected: Some(a.collected),
            default_unlocked,
            unlock_method_zh: a.unlock_method_zh.clone(),
            verification_note: a.verification_note.clone(),
            huiji_page,
            sources: a
                .sources
                .iter()
                .map(|s| (s.label.clone(), s.url.clone()))
                .collect(),
        }
    }

    fn from_catalog_only(item: &isaac_atlas_core::model::ItemDef, version: GameVersion) -> Self {
        Self {
            id: item.id,
            name_zh: item.name_zh.clone(),
            name_en: item.name_en.clone(),
            item_type: item.item_type.clone(),
            quality: item.quality_for(version),
            effect_zh: item.effect_zh.clone(),
            effect_tags: extract_item_tags(item),
            pools: item.pools.clone(),
            achievement_id: item.achievement_id,
            state: None,
            unlocked: None,
            collected: None,
            default_unlocked: item.default_unlocked,
            unlock_method_zh: item.unlock_method_zh.clone(),
            verification_note: item.verification_note.clone(),
            huiji_page: item.huiji_page.clone(),
            sources: item
                .sources
                .iter()
                .map(|s| (s.label.clone(), s.url.clone()))
                .collect(),
        }
    }
}

pub struct AtlasDesktopState {
    pub active_tab: ActiveTab,
    pub theme: AppTheme,
    pub nav_layout: NavLayout,
    pub show_save_popover: bool,
    pub global_toast: Option<(bool, String, u64)>,
    pub toast_seq: u64,
    pub motion_epoch: u64,

    // 道具筛选与分页
    pub items_view_mode: ItemsViewMode,
    pub quality_filter: QualityFilter,
    pub state_filter: Option<ItemState>,
    pub collected_filter: CollectedFilter,
    pub pool_filter: Option<String>,
    pub effect_tag_filter: Option<EffectTag>,
    pub farming_effect_tag: Option<EffectTag>,
    pub search_query: String,
    pub page_index: usize,
    pub page_size: usize,
    pub selected_item_id: Option<u32>,

    // 非道具掉落物（饰品/胶囊/卡牌/符文/特殊掉落物）筛选
    pub unlockable_category_filter: Option<UnlockableCategory>,
    pub unlockable_status_filter: AchievementFilter,
    pub unlockable_search_query: String,
    pub unlockable_page_index: usize,

    // 目标反查与解锁依赖向导
    pub planner_view_mode: PlannerViewMode,
    pub goal_search_query: String,
    pub selected_goal: Option<GoalRef>,

    // 战绩卡本地导出状态
    pub recap_export_status: Option<(bool, String, Option<PathBuf>)>,

    // 角色、成就与挑战筛选
    pub char_filter: CharacterFilter,
    pub selected_character_id: Option<u32>,
    pub ach_view_mode: AchViewMode,
    pub challenge_filter: ChallengeFilter,
    pub ach_search_query: String,
    pub ach_filter: AchievementFilter,
    pub ach_page_index: usize,

    // 存档工坊（快捷修改器 / 备份管家 / 双档对比）
    pub workshop_tab: WorkshopSubTab,
    pub editor_category: EditorCategory,
    pub editor_patch: SavePatch,
    pub pending_write: Option<(PathBuf,bool,String,SavePatch,String)>,
    pub merge_draft: bool,
    pub stable_probe: Option<(Option<SystemTime>,Option<u64>)>,
    pub editor_link_mark_achievements: bool,
    pub editor_selected_char_id: u32,
    pub editor_item_page: usize,
    pub editor_ach_page: usize,
    pub editor_search_query: String,
    pub isaac_running: bool,
    pub editor_feedback: Option<(bool, String)>,
    pub backups: Vec<BackupRecord>,
    pub compare_save_path: Option<PathBuf>,
    pub compare_save_label: Option<String>,
    pub compare_snapshot: Option<SaveSnapshot>,
    pub compare_report: Option<AnalysisReport>,
    pub comparison: Option<SaveComparisonReport>,

    // 自动监听与本局战报/进度时间线
    pub watched_mtime: Option<SystemTime>,
    pub watched_len: Option<u64>,
    pub latest_run_recap: Option<RunRecapDiff>,
    pub timeline: Vec<ProgressTimelineEntry>,
    pub show_timeline_modal: bool,

    // 游戏内原生 Lua Mod HUD 桥接与对局战史状态
    pub mod_env: ModEnvironmentStatus,
    pub mod_busy_action: Option<String>,
    pub mod_action_feedback: Option<(bool, String)>,
    pub run_history: Vec<RunRecord>,
    pub runs_history_path: PathBuf,
    pub selected_run_id: Option<String>,
    pub run_filter_outcome: RunOutcomeFilter,
    pub run_filter_char: Option<u8>,
    pub run_search_query: String,
    pub run_hide_short_resets: bool,
    pub run_export_privacy_mask: bool,
    pub run_export_busy: bool,
    pub run_export_status: Option<(bool, String, Option<PathBuf>)>,

    // 实时只读状态与手柄状态（无 Win32 悬浮窗，游戏内由原生 Lua Mod 接管）
    pub radar_tracker: LiveRadarTracker,
    #[allow(dead_code)]
    pub live_run: LiveRunState,
    pub gamepad_kind: Option<GamepadKind>,

    // 性能缓存（O(1) 道具查找 + Arc 零深拷贝过滤缓存 + 后台轮询 mtime 门控）
    pub data_epoch: u64,
    pub catalog_item_index: HashMap<u32, usize>,
    pub filtered_items_cache: RefCell<Option<(u64, Arc<Vec<DisplayItem>>)>>,
    pub watched_log_mtime: Option<(SystemTime, u64)>,
    pub watched_mod_runs_sig: u64,

    // 热 / 冷更新中心状态
    pub watched_catalog_mtime: Option<SystemTime>,
    pub checking_app_update: bool,
    pub update_check_result: Option<UpdateCheckResult>,
    pub last_cold_update: Option<LastColdUpdateStatus>,
    pub cold_rollbacks: Vec<ColdRollbackEntry>,
    pub has_hot_catalog_rollback: bool,

    // 账号/存档发现与当前状态
    pub discovery: DiscoveryResult,
    pub expanded_account_id: Option<String>,
    pub catalog: Catalog,
    pub catalog_origin: String,
    pub prefs: AppPreferences,
    pub prefs_path: PathBuf,
    pub active_save_path: Option<PathBuf>,
    pub active_save_source: Option<SaveSource>,
    pub active_snapshot: Option<SaveSnapshot>,
    pub report: Option<AnalysisReport>,
    pub all_pools: Vec<String>,

    // 图标与外部脚本状态（预加载全量内存 Arc<Image> 彻底消除异步闪烁与重绘风暴）
    pub icon_cache_raw: IconCache,
    pub icon_bank: DecodedIconBank,
    pub icon_paths: HashMap<u32, PathBuf>,
    pub icon_count_present: usize,
    pub char_icon_paths: HashMap<u32, PathBuf>,
    pub boss_icon_paths: HashMap<MarkKind, PathBuf>,
    pub trinket_icon_paths: HashMap<u32, PathBuf>,
    pub unlockable_icon_paths: HashMap<String, PathBuf>,
    pub running_update: Option<String>,
    pub update_log: String,
    pub last_update_ok: Option<bool>,
    pub status_message: String,
    pub last_error: Option<String>,
}

impl AtlasDesktopState {
    pub fn bootstrap() -> Self {
        let base_dir = crate::platform::app_data_root()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("IsaacAtlas");
        let prefs_path = base_dir.join("preferences.json");
        let mut prefs = AppPreferences::load(&prefs_path);
        // 桌面端仅面向《以撒的结合：忏悔+》，启动时强制锁定版本。
        prefs.preferred_game_version = GameVersion::RepentancePlus;
        let theme = prefs
            .preferred_theme
            .as_deref()
            .map(AppTheme::from_str)
            .unwrap_or_default();
        let nav_layout = if prefs.ui_edition.as_deref() != Some("v2") {
            prefs.ui_edition = Some("v2".to_string());
            prefs.nav_layout = NavLayout::TopCapsule.as_str().to_string();
            NavLayout::TopCapsule
        } else {
            NavLayout::from_str(&prefs.nav_layout)
        };

        let (catalog, catalog_origin) = load_best_catalog();
        let all_pools = collect_all_pools(&catalog);
        let catalog_item_index = build_catalog_item_index(&catalog);
        let item_ids: Vec<u32> = catalog.items.iter().map(|i| i.id).collect();
        let icon_cache_raw = scan_all_icons_once();
        let icon_bank = DecodedIconBank::load_from_icon_cache(&icon_cache_raw);
        let icon_count_present = icon_cache_raw.count_existing_items(&item_ids);
        let icon_paths = icon_cache_raw.items.clone();
        let char_icon_paths = icon_cache_raw.chars.clone();
        let boss_icon_paths = icon_cache_raw.bosses.clone();
        let trinket_icon_paths = icon_cache_raw.trinkets.clone();
        let unlockable_icon_paths = icon_cache_raw.unlockables.clone();

        let discovery = discover_local_machine();
        let expanded_account_id = prefs
            .last_account_id
            .clone()
            .or_else(|| discovery.accounts.first().map(|a| a.id.clone()));
        let backups = list_backups(&backups_dir());
        let timeline = load_timeline(&history_file_path());
        let runs_history_path = base_dir.join("runs_history.json");
        let mut run_history = load_run_history(&runs_history_path);
        let mod_env = inspect_mod_environment(bundled_mod_source_dir().as_deref());
        let upd_dir = updates_dir();
        let last_cold_update = load_last_cold_update_status(&upd_dir);
        let cold_rollbacks = list_cold_rollbacks(&upd_dir);
        let has_hot_catalog_rollback = has_catalog_hot_rollback(&upd_dir);
        let watched_catalog_mtime = fs::metadata(synced_catalog_path())
            .ok()
            .and_then(|m| m.modified().ok());
        let radar_tracker = LiveRadarTracker::new();
        let live_run = radar_tracker.state.clone();

        if let Some(game_dir) = mod_env.game_dir.as_ref() {
            let from_mod = collect_mod_saved_runs(game_dir, &catalog, None);
            if merge_run_records(&mut run_history, from_mod) > 0 {
                let _ = save_run_history(&runs_history_path, &run_history);
            }
        }
        let selected_run_id = run_history.first().map(|r| r.run_id.clone());
        let run_hide_short_resets = !prefs.record_short_resets;

        let mut state = Self {
            active_tab: ActiveTab::Overview,
            theme,
            nav_layout,
            show_save_popover: false,
            global_toast: None,
            toast_seq: 0,
            motion_epoch: 1,
            items_view_mode: ItemsViewMode::Browse,
            quality_filter: QualityFilter::All,
            state_filter: None,
            collected_filter: CollectedFilter::All,
            pool_filter: None,
            effect_tag_filter: None,
            farming_effect_tag: None,
            search_query: String::new(),
            page_index: 0,
            page_size: 24,
            selected_item_id: None,
            unlockable_category_filter: None,
            unlockable_status_filter: AchievementFilter::All,
            unlockable_search_query: String::new(),
            unlockable_page_index: 0,
            planner_view_mode: PlannerViewMode::Routes,
            goal_search_query: String::new(),
            selected_goal: Some(GoalRef::Item(331)),
            recap_export_status: None,
            char_filter: CharacterFilter::All,
            selected_character_id: Some(0),
            ach_view_mode: AchViewMode::Achievements,
            challenge_filter: ChallengeFilter::All,
            ach_search_query: String::new(),
            ach_filter: AchievementFilter::All,
            ach_page_index: 0,
            workshop_tab: WorkshopSubTab::Advanced,
            editor_category: EditorCategory::Marks,
            editor_patch: SavePatch::default(),pending_write:None,merge_draft:false,stable_probe:None,
            editor_link_mark_achievements: true,
            editor_selected_char_id: 0,
            editor_item_page: 0,
            editor_ach_page: 0,
            editor_search_query: String::new(),
            isaac_running: false,
            editor_feedback: None,
            backups,
            compare_save_path: None,
            compare_save_label: None,
            compare_snapshot: None,
            compare_report: None,
            comparison: None,
            watched_mtime: None,
            watched_len: None,
            latest_run_recap: None,
            timeline,
            show_timeline_modal: false,
            mod_env,
            mod_busy_action: None,
            mod_action_feedback: None,
            run_history,
            runs_history_path,
            selected_run_id,
            run_filter_outcome: RunOutcomeFilter::All,
            run_filter_char: None,
            run_search_query: String::new(),
            run_hide_short_resets,
            run_export_privacy_mask: true,
            run_export_busy: false,
            run_export_status: None,
            radar_tracker,
            live_run,
            gamepad_kind: None,
            data_epoch: 1,
            catalog_item_index,
            filtered_items_cache: RefCell::new(None),
            watched_log_mtime: None,
            watched_mod_runs_sig: 0,
            watched_catalog_mtime,
            checking_app_update: false,
            update_check_result: None,
            last_cold_update,
            cold_rollbacks,
            has_hot_catalog_rollback,
            discovery,
            expanded_account_id,
            catalog,
            catalog_origin,
            prefs,
            prefs_path,
            active_save_path: None,
            active_save_source: None,
            active_snapshot: None,
            report: None,
            all_pools,
            icon_cache_raw,
            icon_bank,
            icon_paths,
            icon_count_present,
            char_icon_paths,
            boss_icon_paths,
            trinket_icon_paths,
            unlockable_icon_paths,
            running_update: None,
            update_log: "便携包已内置全量 离线图标与原生 HUD Lua Mod，无需在线补图；可在本页检查程序升级或热重载公开资料库。"
                .into(),
            last_update_ok: None,
            status_message: "已加载离线公开资料库，可直接断网浏览图鉴或选择/拖入 DAT 存档分析。".into(),
            last_error: None,
        };

        // 支持将 .dat 拖到 exe 图标上直接启动并独立分析
        if let Some(dropped) = cli_dropped_dat_path() {
            state.load_save_file(&dropped, SaveSource::ExternalImported, None, None);
            state.active_tab = ActiveTab::Overview;
            return state;
        }

        // 严格验证上次选中存档：失效时报错提示，绝不自动切换至其他账号！
        match validate_last_selection(state.prefs.last_save_path.as_deref()) {
            Ok(Some(path)) => {
                let source = state
                    .find_slot_source_for_path(&path)
                    .unwrap_or(SaveSource::SteamCloudLocalCopy);
                let acc_id = state.prefs.last_account_id.clone();
                let slot = state.prefs.last_slot;
                state.load_save_file(&path, source, acc_id, slot);
            }
            Ok(None) => {}
            Err(e) => {
                state.last_error = Some(e.to_string());
                state.status_message =
                    "上次选中的存档文件已失效，请重新选择账号槽位或导入 DAT 文件。".into();
            }
        }

        state
    }

    fn find_slot_source_for_path(&self, target: &Path) -> Option<SaveSource> {
        for acc in &self.discovery.accounts {
            if acc.slots.iter().any(|s| s.path == target) {
                return Some(acc.source);
            }
        }
        None
    }

    /// 重新扫描本机账号与 3 槽位。
    pub fn rescan_local_accounts(&mut self) {
        self.discovery = discover_local_machine();
        if self.expanded_account_id.is_none() {
            self.expanded_account_id = self.discovery.accounts.first().map(|a| a.id.clone());
        }
        self.status_message = format!(
            "已重新扫描本机环境，共发现 {} 个账号/目录来源。",
            self.discovery.accounts.len()
        );
    }

    pub fn bump_data_epoch(&mut self) {
        self.data_epoch = self.data_epoch.wrapping_add(1);
        *self.filtered_items_cache.borrow_mut() = None;
    }

    fn rebuild_catalog_indexes(&mut self) {
        self.all_pools = collect_all_pools(&self.catalog);
        self.catalog_item_index = build_catalog_item_index(&self.catalog);
        self.bump_data_epoch();
    }

    /// 递增动效纪元，在导航/主题/策略/存档/翻页切换时触发 Bento 入场动画重播。
    pub fn bump_motion(&mut self) {
        self.motion_epoch = self.motion_epoch.wrapping_add(1);
    }

    /// 只读分析指定存档文件；外部导入不会覆盖本机记忆的账号与槽位。
    pub fn load_save_file(
        &mut self,
        path: &Path,
        source: SaveSource,
        account_id: Option<String>,
        slot: Option<u8>,
    ) {
        match parse_save_file(path, source) {
            Ok(snapshot) => {
                self.prefs.preferred_game_version = snapshot.layout.game();
                self.merge_draft=false;self.pending_write=None;self.stable_probe=None;
                let report =
                    analyze_save(&snapshot, &self.catalog, self.prefs.preferred_game_version);
                let meta_info = fs::metadata(path).ok();
                self.watched_mtime = meta_info.as_ref().and_then(|m| m.modified().ok());
                self.watched_len = meta_info.as_ref().map(|m| m.len());

                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("存档.dat")
                    .to_string();
                let save_label = match slot {
                    Some(s) => format!("槽位 {s} · {name}"),
                    None => name.clone(),
                };
                if self.prefs.record_timeline {
                    self.timeline = append_timeline_entry(
                        &history_file_path(),
                        &save_label,
                        &report,
                        None,
                    );
                }

                self.active_save_path = Some(path.to_path_buf());
                self.active_save_source = Some(source);
                self.active_snapshot = Some(snapshot);
                self.report = Some(report);
                self.last_error = None;
                self.page_index = 0;
                self.editor_patch.clear();
                self.editor_feedback = None;
                self.recompute_comparison();
                self.bump_data_epoch();
                if self.prefs.auto_sync_mod_data && self.mod_env.mod_installed {
                    self.sync_snapshot_to_hud_mod_silent();
                }
                self.bump_motion();

                self.status_message = match slot {
                    Some(s) => format!("已分析：{name}（槽位 {s} · {}）", source.display_zh()),
                    None => format!("已独立分析：{name}（{}）", source.display_zh()),
                };

                // 仅本机账号槽位才更新记忆，外部导入朋友的 DAT 不覆盖本机偏好。
                if source != SaveSource::ExternalImported {
                    if self.prefs.auto_watch_save && self.active_snapshot.as_ref().is_some_and(|s|s.layout.writable()) {
                        match isaac_atlas_core::save_editor::snapshot_file(path,&backups_dir(),"选中槽位 · 初始快照",true){
                            Ok(_)=>self.refresh_backups(),
                            Err(e)=>self.editor_feedback=Some((false,format!("初始快照未保存 · {e}"))),
                        }
                    }
                    self.prefs.last_save_path = Some(path.to_path_buf());
                    self.prefs.last_account_id = account_id.clone();
                    self.prefs.last_slot = slot;
                    if let Some(id) = account_id {
                        self.expanded_account_id = Some(id);
                    }
                    let _ = self.prefs.save(&self.prefs_path);
                }
            }
            Err(e) => {
                self.last_error = Some(e.to_string());
                self.status_message = "存档读取或校验失败，请重新选择有效 DAT 文件。".into();
            }
        }
    }

    /// 切换游戏环境主题（羊皮纸 / 天使房 / 恶魔房 / 曜石暗夜）并持久化偏好。
    pub fn set_theme(&mut self, theme: AppTheme) {
        if self.theme == theme {
            return;
        }
        self.theme = theme;
        self.prefs.preferred_theme = Some(theme.as_str().to_string());
        let _ = self.prefs.save(&self.prefs_path);
        let msg = format!("已切换主题：{}", theme.label_zh());
        self.status_message = msg.clone();
        self.push_toast(true, msg);
        self.bump_motion();
    }

    pub fn set_nav_layout(&mut self, layout: NavLayout) {
        if self.nav_layout == layout {
            return;
        }
        self.nav_layout = layout;
        self.show_save_popover = false;
        self.prefs.ui_edition = Some("v2".to_string());
        self.prefs.nav_layout = layout.as_str().to_string();
        let _ = self.prefs.save(&self.prefs_path);
        self.push_toast(true, format!("导航布局已切换为：{}", layout.label_zh()));
    }

    pub fn set_reduce_motion(&mut self, pref: Option<bool>) {
        self.prefs.reduce_motion = pref;
        self.prefs.ui_edition = Some("v2".to_string());
        let _ = self.prefs.save(&self.prefs_path);
        let label = match pref {
            None => "跟随 Windows 系统",
            Some(true) => "强制减少动态（0ms）",
            Some(false) => "启用克制动效",
        };
        self.push_toast(true, format!("动态效果已切换为：{label}"));
    }

    pub fn push_toast(&mut self, ok: bool, msg: impl Into<String>) {
        self.toast_seq = self.toast_seq.wrapping_add(1);
        self.global_toast = Some((ok, msg.into(), self.toast_seq));
    }

    pub fn dismiss_toast(&mut self) {
        self.global_toast = None;
    }

    /// 退出外部导入存档并尝试恢复记忆的本机存档。
    pub fn return_to_local_save(&mut self) {
        if let Ok(Some(path)) = validate_last_selection(self.prefs.last_save_path.as_deref()) {
            let source = self
                .find_slot_source_for_path(&path)
                .unwrap_or(SaveSource::SteamCloudLocalCopy);
            let acc_id = self.prefs.last_account_id.clone();
            let slot = self.prefs.last_slot;
            self.load_save_file(&path, source, acc_id, slot);
            return;
        }
        self.merge_draft=false;self.pending_write=None;self.editor_patch.clear();self.stable_probe=None;
        self.active_save_path = None;
        self.active_save_source = None;
        self.active_snapshot = None;
        self.report = None;
        self.last_error = None;
        self.page_index = 0;
        self.status_message = "已退出外部导入存档，请在左侧选择本机存档槽位。".into();
        self.bump_motion();
    }

    /// 切换五种下一局推荐策略之一。
    pub fn set_strategy(&mut self, strategy: RouteStrategy) {
        if self.prefs.preferred_strategy != strategy {
            self.prefs.preferred_strategy = strategy;
            let _ = self.prefs.save(&self.prefs_path);
            self.bump_motion();
        }
    }

    pub fn reanalyze_current(&mut self) {
        if let Some(snap) = self.active_snapshot.as_ref() {
            self.report = Some(analyze_save(
                snap,
                &self.catalog,
                self.prefs.preferred_game_version,
            ));
        }
        self.bump_data_epoch();
    }

    /// 应用 `update.ps1` 运行结果：更新资料成功则重载并校验资料库；补图则刷新图标计数。
    pub fn apply_update_outcome(&mut self, outcome: UpdateScriptOutcome) {
        self.running_update = None;
        self.last_update_ok = Some(outcome.success);
        self.update_log = format!(
            "[{}] {}\n退出码：{:?}\n\n{}",
            outcome.action, outcome.summary, outcome.exit_code, outcome.log
        );
        self.status_message = outcome.summary.clone();

        if outcome.action == "catalog" && outcome.success {
            let (new_catalog, origin) = load_best_catalog();
            let validation = validate_candidate_catalog(Some(&self.catalog), &new_catalog);
            if validation.valid {
                // 留存上一版热回滚快照
                let upd_dir = updates_dir();
                let _ = fs::create_dir_all(&upd_dir);
                if let Ok(prev_json) = serde_json::to_string_pretty(&self.catalog) {
                    let _ = fs::write(upd_dir.join("catalog_prev.json"), prev_json);
                }
                self.catalog = new_catalog;
                self.catalog_origin = origin;
                self.rebuild_catalog_indexes();
                self.reanalyze_current();
                self.refresh_icon_count();
                self.watched_catalog_mtime = fs::metadata(synced_catalog_path())
                    .ok()
                    .and_then(|m| m.modified().ok());
                self.has_hot_catalog_rollback = has_catalog_hot_rollback(&upd_dir);
                self.last_error = None;
                self.status_message = format!(
                    "资料库已热重载：{}（{} 件道具）。",
                    self.catalog.meta.data_version,
                    self.catalog.items.len()
                );
            } else {
                self.last_error = Some(format!(
                    "新资料库校验未通过，继续使用上一版：{}",
                    validation.errors.join("；")
                ));
            }
        } else if outcome.action == "icons" {
            self.refresh_icon_count();
        }
    }

    // ------------------------------------------------------------------
    // 软件热更新（资料自动热重载 / 本地导入 / 热回滚）与冷更新配置
    // ------------------------------------------------------------------

    pub fn toggle_auto_hot_reload(&mut self) {
        self.prefs.auto_hot_reload_catalog = !self.prefs.auto_hot_reload_catalog;
        let _ = self.prefs.save(&self.prefs_path);
    }

    pub fn refresh_update_metadata(&mut self) {
        let upd_dir = updates_dir();
        self.last_cold_update = load_last_cold_update_status(&upd_dir);
        self.cold_rollbacks = list_cold_rollbacks(&upd_dir);
        self.has_hot_catalog_rollback = has_catalog_hot_rollback(&upd_dir);
    }

    /// 后台 2s 轮询检查 `data/synced_catalog.json` 是否被外部更新，若是则自动校验并热重载（零重启）。
    pub fn poll_hot_catalog_change(&mut self) -> bool {
        if !self.prefs.auto_hot_reload_catalog {
            return false;
        }
        let path = synced_catalog_path();
        let Ok(meta) = fs::metadata(&path) else {
            return false;
        };
        let mtime = meta.modified().ok();
        if mtime == self.watched_catalog_mtime {
            return false;
        }
        self.watched_catalog_mtime = mtime;

        let Ok(candidate) = load_catalog_from_file(&path) else {
            return false;
        };
        let report = validate_candidate_catalog(Some(&self.catalog), &candidate);
        if !report.valid {
            return false;
        }
        let upd_dir = updates_dir();
        let _ = fs::create_dir_all(&upd_dir);
        if let Ok(prev_json) = serde_json::to_string_pretty(&self.catalog) {
            let _ = fs::write(upd_dir.join("catalog_prev.json"), prev_json);
        }
        self.catalog = candidate;
        self.catalog_origin = format!("热重载：{}", path.display());
        self.rebuild_catalog_indexes();
        self.reanalyze_current();
        self.refresh_icon_count();
        self.has_hot_catalog_rollback = has_catalog_hot_rollback(&upd_dir);
        self.status_message = format!(
            "检测到新资料库并已完成热重载：{}（{} 件道具）。",
            self.catalog.meta.data_version,
            self.catalog.items.len()
        );
        true
    }

    /// 从本地选择的 `.json` 文件热更新资料库（零重启、失败不破坏原库、保留热回滚点）。
    pub fn hot_import_catalog_file(&mut self, candidate_path: &Path) {
        let target = synced_catalog_path();
        let upd_dir = updates_dir();
        match hot_apply_catalog_file(candidate_path, &target, &upd_dir, Some(&self.catalog)) {
            Ok(new_cat) => {
                self.catalog = new_cat;
                self.catalog_origin = format!("热更新导入：{}", target.display());
                self.rebuild_catalog_indexes();
                self.reanalyze_current();
                self.refresh_icon_count();
                self.watched_catalog_mtime = fs::metadata(&target)
                    .ok()
                    .and_then(|m| m.modified().ok());
                self.has_hot_catalog_rollback = has_catalog_hot_rollback(&upd_dir);
                self.last_update_ok = Some(true);
                self.update_log = format!(
                    "[hot-import] 已热更新资料库至 {}（{} 件道具），上一版已保存供一键热回滚。",
                    self.catalog.meta.data_version,
                    self.catalog.items.len()
                );
                self.status_message = self.update_log.clone();
                self.last_error = None;
            }
            Err(e) => {
                self.last_update_ok = Some(false);
                self.update_log = format!("[hot-import] 热更新导入失败（原资料库未改动）：{e}");
                self.last_error = Some(self.update_log.clone());
            }
        }
    }

    /// 一键热回滚至上一版资料库（零重启）。
    pub fn hot_rollback_catalog_now(&mut self) {
        let target = synced_catalog_path();
        let upd_dir = updates_dir();
        match hot_rollback_catalog(&target, &upd_dir) {
            Ok(prev_cat) => {
                self.catalog = prev_cat;
                self.catalog_origin = format!("已热回滚：{}", target.display());
                self.rebuild_catalog_indexes();
                self.reanalyze_current();
                self.refresh_icon_count();
                self.watched_catalog_mtime = fs::metadata(&target)
                    .ok()
                    .and_then(|m| m.modified().ok());
                self.last_update_ok = Some(true);
                self.update_log = format!(
                    "[hot-rollback] 已无重启热回滚至资料库版本 {}。",
                    self.catalog.meta.data_version
                );
                self.status_message = self.update_log.clone();
                self.last_error = None;
            }
            Err(e) => {
                self.last_update_ok = Some(false);
                self.update_log = format!("[hot-rollback] 热回滚失败：{e}");
                self.last_error = Some(self.update_log.clone());
            }
        }
    }

    pub fn refresh_icon_count(&mut self) {
        let item_ids: Vec<u32> = self.catalog.items.iter().map(|i| i.id).collect();
        let cache = scan_all_icons_once();
        self.icon_bank = DecodedIconBank::load_from_icon_cache(&cache);
        self.icon_count_present = cache.count_existing_items(&item_ids);
        self.icon_paths = cache.items.clone();
        self.char_icon_paths = cache.chars.clone();
        self.boss_icon_paths = cache.bosses.clone();
        self.trinket_icon_paths = cache.trinkets.clone();
        self.unlockable_icon_paths = cache.unlockables.clone();
        self.icon_cache_raw = cache;
    }

    pub fn item_image(&self, id: u32) -> Option<Arc<Image>> {
        self.icon_bank.item(id)
    }

    pub fn char_image(&self, char_id: u32) -> Option<Arc<Image>> {
        self.icon_bank.char_icon(char_id)
    }

    pub fn boss_image(&self, mark: MarkKind) -> Option<Arc<Image>> {
        let key = if mark == MarkKind::AllHard {
            MarkKind::Delirium
        } else {
            mark
        };
        self.icon_bank.boss(key)
    }

    pub fn boss_image_from_entity(&self, boss_id: u32, variant: u32) -> Option<Arc<Image>> {
        boss_mark_kind_from_entity(boss_id, variant).and_then(|mk| self.boss_image(mk))
    }

    pub fn trinket_image(&self, trinket_id: u32) -> Option<Arc<Image>> {
        self.icon_bank.trinket(trinket_id)
    }

    pub fn unlockable_by_key(&self, key: &str) -> Option<Arc<Image>> {
        self.icon_bank.unlockable(&key.to_ascii_lowercase())
    }

    pub fn unlockable_image(&self, unlockable_id: &str, category: UnlockableCategory, numeric_id: u32) -> Option<Arc<Image>> {
        if category == UnlockableCategory::Trinket {
            if let Some(im) = self.icon_bank.trinket(numeric_id) {
                return Some(im);
            }
        }
        let key = unlockable_id.to_ascii_lowercase();
        if let Some(im) = self.icon_bank.unlockable(&key) {
            return Some(im);
        }
        let fallback_key = match category {
            UnlockableCategory::Pill => "cat_pill",
            UnlockableCategory::CardTarot => "cat_card",
            UnlockableCategory::RuneSoul => "cat_rune",
            UnlockableCategory::PickupOther => "cat_pickup",
            UnlockableCategory::Trinket => "cat_pickup",
        };
        self.icon_bank.unlockable(fallback_key)
    }

    pub fn trinket_icon_path_for(&self, trinket_id: u32) -> Option<&PathBuf> {
        self.trinket_icon_paths.get(&trinket_id)
    }

    pub fn is_goal_pinned(&self, goal: &GoalRef) -> bool {
        self.prefs.pinned_goals.contains(goal)
    }

    pub fn toggle_pin_goal(&mut self, goal: GoalRef) {
        if let Some(idx) = self.prefs.pinned_goals.iter().position(|g| g == &goal) {
            self.prefs.pinned_goals.remove(idx);
        } else {
            self.prefs.pinned_goals.push(goal);
        }
        let _ = self.prefs.save(&self.prefs_path);
        if self.prefs.auto_sync_mod_data && self.mod_env.mod_installed {
            self.sync_snapshot_to_hud_mod_silent();
        }
    }

    pub fn unpin_goal(&mut self, goal: &GoalRef) {
        self.prefs.pinned_goals.retain(|g| g != goal);
        let _ = self.prefs.save(&self.prefs_path);
        if self.prefs.auto_sync_mod_data && self.mod_env.mod_installed {
            self.sync_snapshot_to_hud_mod_silent();
        }
    }

    pub fn clear_pinned_goals(&mut self) {
        self.prefs.pinned_goals.clear();
        let _ = self.prefs.save(&self.prefs_path);
        if self.prefs.auto_sync_mod_data && self.mod_env.mod_installed {
            self.sync_snapshot_to_hud_mod_silent();
        }
    }

    pub fn open_goal_wizard_for(&mut self, goal: GoalRef) {
        self.selected_goal = Some(goal);
        self.selected_item_id = None;
        self.active_tab = ActiveTab::Planner;
        self.planner_view_mode = PlannerViewMode::GoalWizard;
        self.bump_motion();
    }

    pub fn toggle_recap_privacy_mask(&mut self) {
        self.prefs.recap_export_privacy_mask = !self.prefs.recap_export_privacy_mask;
        let _ = self.prefs.save(&self.prefs_path);
    }

    pub fn toggle_gamepad_enabled(&mut self) {
        self.prefs.gamepad_enabled = !self.prefs.gamepad_enabled;
        let _ = self.prefs.save(&self.prefs_path);
    }

    pub fn toggle_auto_sync_mod(&mut self) {
        self.prefs.auto_sync_mod_data = !self.prefs.auto_sync_mod_data;
        let _ = self.prefs.save(&self.prefs_path);
    }

    pub fn toggle_record_short_resets(&mut self) {
        self.prefs.record_short_resets = !self.prefs.record_short_resets;
        self.run_hide_short_resets = !self.prefs.record_short_resets;
        let _ = self.prefs.save(&self.prefs_path);
    }

    pub fn refresh_mod_environment(&mut self) {
        self.mod_env = inspect_mod_environment(bundled_mod_source_dir().as_deref());
    }

    pub fn pinned_goal_labels_for_mod(&self) -> Vec<String> {
        self.prefs
            .pinned_goals
            .iter()
            .map(|g| match g {
                GoalRef::Item(id) => self
                    .catalog_item_index
                    .get(id)
                    .and_then(|&idx| self.catalog.items.get(idx))
                    .map(|it| format!("道具 {}", it.name_zh))
                    .unwrap_or_else(|| format!("道具 C{id}")),
                GoalRef::Unlockable(uid) => self
                    .catalog
                    .unlockables
                    .iter()
                    .find(|u| u.id == *uid)
                    .map(|u| format!("掉落 {}", u.name_zh))
                    .unwrap_or_else(|| uid.clone()),
                GoalRef::Character(cid) => self
                    .catalog
                    .characters
                    .iter()
                    .find(|c| c.id == *cid)
                    .map(|c| format!("角色 {}", c.name_zh))
                    .unwrap_or_else(|| format!("角色 #{cid}")),
                GoalRef::Challenge(cid) => CHALLENGES
                    .iter()
                    .find(|c| c.id == *cid)
                    .map(|c| format!("挑战 {}", c.name_zh))
                    .unwrap_or_else(|| format!("挑战 #{cid}")),
                GoalRef::Achievement(aid) => self
                    .catalog
                    .achievements
                    .iter()
                    .find(|a| a.id == *aid)
                    .map(|a| format!("成就 {}", a.name_zh))
                    .unwrap_or_else(|| format!("成就 #{aid}")),
            })
            .collect()
    }

    pub fn sync_snapshot_to_hud_mod_silent(&mut self) {
        let (Some(game_dir), Some(report)) = (self.mod_env.game_dir.clone(), self.report.as_ref())
        else {
            return;
        };
        if !self.mod_env.mod_installed {
            return;
        }
        let pinned = self.pinned_goal_labels_for_mod();
        let _ = sync_save_snapshot_to_mod(&game_dir, report, &self.catalog, &pinned);
    }

    pub fn install_or_update_hud_mod_action(&mut self) {
        let Some(src) = bundled_mod_source_dir() else {
            self.mod_action_feedback = Some((
                false,
                "未找到随包内置的 mods/isaac_atlas_hud 模组源码目录。".into(),
            ));
            return;
        };
        self.refresh_mod_environment();
        let Some(game_dir) = self.mod_env.game_dir.clone() else {
            self.mod_action_feedback = Some((
                false,
                "未自动探测到 Steam《以撒的结合》安装目录，请先启动一次游戏后再试。".into(),
            ));
            return;
        };
        match install_or_update_hud_mod(&src, &game_dir) {
            Ok(dst) => {
                self.refresh_mod_environment();
                if let Some(report) = self.report.as_ref() {
                    let pinned = self.pinned_goal_labels_for_mod();
                    let _ = sync_save_snapshot_to_mod(&game_dir, report, &self.catalog, &pinned);
                    self.refresh_mod_environment();
                }
                let mcm_tip = if self.mod_env.mcm_installed {
                    "已检测到前置 MCM (2494192799)，进游戏后按 L 键即可在菜单中自由调整 HUD。"
                } else {
                    "提示：尚未检测到前置 Mod Config Menu (2494192799)，推荐订阅以随时调整 HUD 坐标与开关。"
                };
                let msg = format!(
                    "已安装/更新原生 HUD 模组至 {}。{}",
                    dst.display(),
                    mcm_tip
                );
                self.status_message = msg.clone();
                self.mod_action_feedback = Some((true, msg));
            }
            Err(e) => {
                self.mod_action_feedback = Some((false, format!("安装原生 HUD 模组失败：{e}")));
            }
        }
    }

    pub fn sync_snapshot_to_hud_mod_action(&mut self) {
        self.refresh_mod_environment();
        let Some(game_dir) = self.mod_env.game_dir.clone() else {
            self.mod_action_feedback = Some((false, "未探测到游戏安装目录。".into()));
            return;
        };
        if !self.mod_env.mod_installed {
            self.mod_action_feedback = Some((false, "请先点击「一键安装原生 HUD 模组」。".into()));
            return;
        }
        let Some(report) = self.report.as_ref() else {
            self.mod_action_feedback = Some((false, "请先在左侧加载一份本机存档再同步缺口。".into()));
            return;
        };
        let pinned = self.pinned_goal_labels_for_mod();
        match sync_save_snapshot_to_mod(&game_dir, report, &self.catalog, &pinned) {
            Ok(_) => {
                self.refresh_mod_environment();
                let msg = format!(
                    "已将当前存档缺失红标、已收集图鉴与 {} 个置顶目标同步至游戏内原生 HUD。",
                    pinned.len()
                );
                self.status_message = msg.clone();
                self.mod_action_feedback = Some((true, msg));
            }
            Err(e) => {
                self.mod_action_feedback = Some((false, format!("同步存档缺口失败：{e}")));
            }
        }
    }

    pub fn uninstall_hud_mod_action(&mut self) {
        self.refresh_mod_environment();
        let Some(game_dir) = self.mod_env.game_dir.clone() else {
            self.mod_action_feedback = Some((false, "未探测到游戏安装目录。".into()));
            return;
        };
        match uninstall_hud_mod(&game_dir) {
            Ok(()) => {
                self.refresh_mod_environment();
                let msg = "已卸载 IsaacAtlas 原生 HUD 模组（不会影响你的其他 Mod 与历史战史数据）。".into();
                self.status_message = msg;
                self.mod_action_feedback = Some((true, self.status_message.clone()));
            }
            Err(e) => {
                self.mod_action_feedback = Some((false, format!("卸载失败：{e}")));
            }
        }
    }

    pub fn import_mod_runs_now(&mut self) -> usize {
        let mut incoming: Vec<RunRecord> = Vec::new();
        if let Some(game_dir) = self.mod_env.game_dir.as_ref() {
            incoming.extend(collect_mod_saved_runs(
                game_dir,
                &self.catalog,
                self.report.as_ref(),
            ));
        }
        if let Some(log_path) = self.radar_tracker.log_path.as_ref() {
            if let Ok(bytes) = fs::read(log_path) {
                let tail = if bytes.len() > 512 * 1024 {
                    &bytes[bytes.len() - 512 * 1024..]
                } else {
                    &bytes
                };
                let text = String::from_utf8_lossy(tail);
                incoming.extend(extract_lua_run_records_from_log(
                    &text,
                    &self.catalog,
                    self.report.as_ref(),
                ));
            }
        }
        let added = merge_run_records(&mut self.run_history, incoming);
        if added > 0 {
            let _ = save_run_history(&self.runs_history_path, &self.run_history);
            if self.selected_run_id.is_none() {
                self.selected_run_id = self.run_history.first().map(|r| r.run_id.clone());
            }
            self.status_message = format!("已自动导入 {added} 条新完成的对局战史记录。");
        }
        added
    }

    pub fn apply_incoming_run_records(&mut self, incoming: Vec<RunRecord>) -> usize {
        if incoming.is_empty() {
            return 0;
        }
        let added = merge_run_records(&mut self.run_history, incoming);
        if added > 0 {
            let _ = save_run_history(&self.runs_history_path, &self.run_history);
            if self.selected_run_id.is_none() {
                self.selected_run_id = self.run_history.first().map(|r| r.run_id.clone());
            }
            self.status_message = format!("对局结束：已自动收录 {added} 条完整战史总结。");
        }
        added
    }

    pub fn run_history_summary(&self) -> RunHistorySummary {
        let filtered: Vec<RunRecord> = self
            .filtered_run_history()
            .into_iter()
            .cloned()
            .collect();
        summarize_run_history(&filtered)
    }

    pub fn filtered_run_history(&self) -> Vec<&RunRecord> {
        let kw = normalize_search_aliases(&self.run_search_query);
        self.run_history
            .iter()
            .filter(|run| {
                if self.run_hide_short_resets && run.is_short_reset {
                    return false;
                }
                let out_ok = match self.run_filter_outcome {
                    RunOutcomeFilter::All => true,
                    RunOutcomeFilter::Victory => run.outcome.is_victory(),
                    RunOutcomeFilter::Defeat => run.outcome.is_defeat(),
                    RunOutcomeFilter::Reset => run.outcome.is_reset(),
                };
                let char_ok = self
                    .run_filter_char
                    .map(|cid| run.character_id == cid)
                    .unwrap_or(true);
                let kw_ok = if kw.is_empty() {
                    true
                } else {
                    run.seed.to_ascii_lowercase().contains(&kw)
                        || run.character_name_zh.to_ascii_lowercase().contains(&kw)
                        || run.outcome.display_zh().to_ascii_lowercase().contains(&kw)
                        || run.items.iter().any(|it| {
                            it.name_zh.to_ascii_lowercase().contains(&kw)
                                || it.name_en.to_ascii_lowercase().contains(&kw)
                        })
                        || run.floors.iter().any(|fl| {
                            fl.floor_name_zh.to_ascii_lowercase().contains(&kw)
                                || fl
                                    .bosses
                                    .iter()
                                    .any(|b| b.name_zh.to_ascii_lowercase().contains(&kw))
                        })
                };
                out_ok && char_ok && kw_ok
            })
            .collect()
    }

    pub fn selected_run_record(&self) -> Option<&RunRecord> {
        let list = self.filtered_run_history();
        if let Some(id) = self.selected_run_id.as_deref() {
            if let Some(found) = list.iter().find(|r| r.run_id == id) {
                return Some(*found);
            }
        }
        list.first().copied()
    }

    pub fn build_selected_run_summary_card_input(&self) -> Option<(RunSummaryCardInput, PathBuf)> {
        let run = self.selected_run_record()?;
        let export_dir = crate::platform::app_data_root()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("IsaacAtlas")
            .join("exports");
        let _ = fs::create_dir_all(&export_dir);
        let safe_seed = run
            .seed
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>();
        let filename = format!(
            "IsaacAtlas_Run_{}_{}.png",
            if safe_seed.is_empty() { "RUN" } else { &safe_seed },
            run.recorded_at_unix
        );
        let out_path = export_dir.join(filename);

        let fmt_hearts = |st: &isaac_atlas_core::RunStatsSnapshot| -> String {
            let fmt_half = |h: u8| {
                if h % 2 == 0 {
                    format!("{}", h / 2)
                } else {
                    format!("{}.5", h / 2)
                }
            };
            let mut parts = Vec::new();
            if st.max_red_hearts > 0 {
                parts.push(format!(
                    "{}/{}红",
                    fmt_half(st.red_hearts),
                    fmt_half(st.max_red_hearts)
                ));
            }
            if st.soul_hearts > 0 {
                parts.push(format!("{}魂", fmt_half(st.soul_hearts)));
            }
            if st.black_hearts > 0 {
                parts.push(format!("{}黑", fmt_half(st.black_hearts)));
            }
            if st.bone_hearts > 0 {
                parts.push(format!("{}骨", st.bone_hearts));
            }
            if st.rotten_hearts > 0 {
                parts.push(format!("{}腐", st.rotten_hearts));
            }
            if parts.is_empty() {
                "—".to_string()
            } else {
                parts.join(" + ")
            }
        };
        let hearts_label = fmt_hearts(&run.stats);

        let outcome = match &run.outcome {
            RunOutcome::Victory { .. } => RunSummaryOutcome::Victory,
            RunOutcome::Defeat { .. } => RunSummaryOutcome::Defeat,
            RunOutcome::Reset => RunSummaryOutcome::Restart,
        };
        let final_dest = match &run.outcome {
            RunOutcome::Victory { ending } if !ending.is_empty() => Some(format!("击败 {ending}")),
            RunOutcome::Defeat { killed_by } if !killed_by.is_empty() => {
                Some(format!("阵亡于 {killed_by}"))
            }
            _ => run.floors.last().map(|f| f.floor_name_zh.clone()),
        };

        let is_dual_character = run.character_id == 16 || !run.secondary_players.is_empty();
        let secondary_players = run
            .secondary_players
            .iter()
            .map(|sp| RunSummarySecondaryPlayer {
                player_index: sp.player_index,
                name_zh: sp.name_zh.clone(),
                stats: CardStatsSnapshot {
                    speed: sp.stats.speed,
                    tears: sp.stats.tears,
                    damage: sp.stats.damage,
                    range: sp.stats.range,
                    shot_speed: sp.stats.shot_speed,
                    luck: sp.stats.luck,
                    devil_chance: sp.stats.devil_chance,
                    angel_chance: sp.stats.angel_chance,
                    planetarium_chance: sp.stats.planetarium_chance,
                    hearts_label: fmt_hearts(&sp.stats),
                    coins: sp.stats.coins as u32,
                    bombs: sp.stats.bombs as u32,
                    keys: sp.stats.keys as u32,
                },
            })
            .collect();

        let input = RunSummaryCardInput {
            outcome,
            character_name: run.character_name_zh.clone(),
            character_icon_path: self.char_icon_path_for(run.character_id as u32).cloned(),
            is_dual_character,
            seed: run.seed.clone(),
            difficulty: run.difficulty_zh.clone(),
            duration_secs: run.duration_secs as u64,
            recorded_at: run.recorded_at_text.clone(),
            final_destination_zh: final_dest,
            stats: CardStatsSnapshot {
                speed: run.stats.speed,
                tears: run.stats.tears,
                damage: run.stats.damage,
                range: run.stats.range,
                shot_speed: run.stats.shot_speed,
                luck: run.stats.luck,
                devil_chance: run.stats.devil_chance,
                angel_chance: run.stats.angel_chance,
                planetarium_chance: run.stats.planetarium_chance,
                hearts_label,
                coins: run.stats.coins as u32,
                bombs: run.stats.bombs as u32,
                keys: run.stats.keys as u32,
            },
            secondary_players,
            items: run
                .items
                .iter()
                .map(|it| RunSummaryItem {
                    id: it.id,
                    name_zh: it.name_zh.clone(),
                    quality: it.quality,
                    icon_path: self.icon_path_for(it.id).cloned(),
                    first_time_collected: it.first_time_collected,
                    owner_name_zh: it.owner_name_zh.clone(),
                    owner_is_secondary: it.owner_index > 0,
                    room_type: it.room_type,
                    room_name_zh: if !it.room_name_zh.trim().is_empty() {
                        it.room_name_zh.clone()
                    } else if it.room_type > 1 {
                        isaac_atlas_core::room_type_name_zh(u32::from(it.room_type)).to_string()
                    } else {
                        String::new()
                    },
                })
                .collect(),
            trinkets: run
                .trinkets
                .iter()
                .map(|t| RunSummaryTrinket {
                    id: t.id,
                    name_zh: t.name_zh.clone(),
                    icon_path: self.trinket_icon_path_for(t.id).cloned(),
                    owner_name_zh: t.owner_name_zh.clone(),
                    owner_is_secondary: t.owner_index > 0,
                    golden: t.golden,
                })
                .collect(),
            pockets: run.pockets.clone(),
            floors: run
                .floors
                .iter()
                .map(|fl| RunSummaryFloorVisit {
                    stage: fl.stage,
                    stage_type: fl.stage_type,
                    floor_name_zh: fl.floor_name_zh.clone(),
                    entered_at_label: format_run_duration(fl.entered_secs as u64),
                    curse_zh: if fl.curse_zh.is_empty() {
                        None
                    } else {
                        Some(fl.curse_zh.clone())
                    },
                    visited_rooms: fl
                        .visited_rooms
                        .iter()
                        .filter(|&&rt| rt > 1)
                        .map(|&rt| {
                            let label = match rt {
                                29 => "究极隐藏房".to_string(),
                                5 => "首领房".to_string(),
                                _ => isaac_atlas_core::room_type_name_zh(u32::from(rt)).to_string(),
                            };
                            (rt, label)
                        })
                        .collect(),
                    devil_spawned: fl.devil_spawned,
                    devil_visited: fl.devil_visited,
                    angel_spawned: fl.angel_spawned,
                    angel_visited: fl.angel_visited,
                    bosses: fl
                        .bosses
                        .iter()
                        .map(|b| RunSummaryBossKill {
                            name_zh: b.name_zh.clone(),
                            timestamp_label: format_run_duration(b.killed_secs as u64),
                            icon_path: boss_mark_kind_from_entity(b.boss_id, b.variant)
                                .and_then(|mk| self.boss_icon_path_for(mk).cloned()),
                            is_major_mark: b.is_major_mark,
                        })
                        .collect(),
                })
                .collect(),
            theme: self.theme,
            privacy_mask: self.run_export_privacy_mask,
            save_label: self
                .active_save_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .map(str::to_string),
        };
        Some((input, out_path))
    }

    #[allow(dead_code)]
    pub fn export_selected_run_summary_png(&mut self) {
        let Some((input, out_path)) = self.build_selected_run_summary_card_input() else {
            self.run_export_status = Some((false, "暂无可导出的对局战史记录。".into(), None));
            self.push_toast(false, "暂无可导出的对局战史记录。");
            return;
        };
        match render_run_summary_card_png(&input, &out_path) {
            Ok(saved) => {
                let msg = format!("已导出对局总结长图 PNG：{}", saved.display());
                self.status_message = msg.clone();
                self.run_export_status = Some((true, msg.clone(), Some(saved)));
                self.push_toast(true, msg);
            }
            Err(e) => {
                let msg = format!("导出对局总结图失败：{e}");
                self.run_export_status = Some((false, msg.clone(), None));
                self.push_toast(false, msg);
            }
        }
    }

    pub fn parsed_item_query(&self) -> ParsedEffectQuery {
        parse_effect_query(&self.search_query)
    }

    pub fn icon_path_for(&self, item_id: u32) -> Option<&PathBuf> {
        self.icon_paths.get(&item_id)
    }

    pub fn char_icon_path_for(&self, char_id: u32) -> Option<&PathBuf> {
        self.char_icon_paths.get(&char_id)
    }

    pub fn boss_icon_path_for(&self, mark: MarkKind) -> Option<&PathBuf> {
        let key = if mark == MarkKind::AllHard {
            MarkKind::Delirium
        } else {
            mark
        };
        self.boss_icon_paths.get(&key)
    }

    pub fn reset_item_filters(&mut self) {
        self.quality_filter = QualityFilter::All;
        self.state_filter = None;
        self.collected_filter = CollectedFilter::All;
        self.pool_filter = None;
        self.effect_tag_filter = None;
        self.search_query.clear();
        self.page_index = 0;
    }

    fn compute_item_filter_key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.data_epoch.hash(&mut h);
        self.search_query.hash(&mut h);
        match self.quality_filter {
            QualityFilter::All => 0u8.hash(&mut h),
            QualityFilter::Exact(q) => {
                1u8.hash(&mut h);
                q.hash(&mut h);
            }
            QualityFilter::Unknown => 2u8.hash(&mut h),
        }
        self.state_filter.map(|s| format!("{s:?}")).hash(&mut h);
        match self.collected_filter {
            CollectedFilter::All => 0u8.hash(&mut h),
            CollectedFilter::Collected => 1u8.hash(&mut h),
            CollectedFilter::Uncollected => 2u8.hash(&mut h),
        }
        self.pool_filter.hash(&mut h);
        self.effect_tag_filter.map(|t| format!("{t:?}")).hash(&mut h);
        h.finish()
    }

    /// 构造并过滤全部待展示道具列表（返回 Arc 零深拷贝，重复渲染 0ms 开销）。
    pub fn filtered_items_arc(&self) -> Arc<Vec<DisplayItem>> {
        let key = self.compute_item_filter_key();
        if let Some((cached_key, cached_arc)) = self.filtered_items_cache.borrow().as_ref() {
            if *cached_key == key {
                return Arc::clone(cached_arc);
            }
        }

        let kw = normalize_search_aliases(&self.search_query);
        let kw_digits = kw.strip_prefix('c').unwrap_or(&kw);
        let parsed = parse_effect_query(&self.search_query);

        let all: Vec<DisplayItem> = if let Some(report) = &self.report {
            report
                .items
                .iter()
                .map(|a| {
                    let meta = self
                        .catalog_item_index
                        .get(&a.id)
                        .and_then(|&idx| self.catalog.items.get(idx));
                    DisplayItem::from_analyzed(
                        a,
                        meta.and_then(|d| d.huiji_page.clone()),
                        meta.map(|d| d.default_unlocked).unwrap_or(false),
                    )
                })
                .collect()
        } else {
            self.catalog
                .items
                .iter()
                .map(|d| DisplayItem::from_catalog_only(d, self.prefs.preferred_game_version))
                .collect()
        };

        let mut filtered: Vec<DisplayItem> = all
            .into_iter()
            .filter(|item| {
                let q_ok = match self.quality_filter {
                    QualityFilter::All => true,
                    QualityFilter::Exact(q) => item.quality == Some(q),
                    QualityFilter::Unknown => item.quality.is_none(),
                };
                let st_ok = match self.state_filter {
                    None => true,
                    Some(st) => item.state == Some(st),
                };
                let col_ok = match self.collected_filter {
                    CollectedFilter::All => true,
                    CollectedFilter::Collected => item.collected == Some(true),
                    CollectedFilter::Uncollected => item.collected == Some(false),
                };
                let pool_ok = match &self.pool_filter {
                    None => true,
                    Some(p) => item.pools.iter().any(|ip| ip == p),
                };
                let tag_ok = match self.effect_tag_filter {
                    None => true,
                    Some(t) => item.effect_tags.contains(&t),
                };

                let text_match = |needle: &str| {
                    let n_digits = needle.strip_prefix('c').unwrap_or(needle);
                    item.name_zh.to_ascii_lowercase().contains(needle)
                        || item.name_en.to_ascii_lowercase().contains(needle)
                        || item.effect_zh.to_ascii_lowercase().contains(needle)
                        || item.unlock_method_zh.to_ascii_lowercase().contains(needle)
                        || item.pools.iter().any(|p| p.to_ascii_lowercase().contains(needle))
                        || format!("c{}", item.id).contains(needle)
                        || (!n_digits.is_empty()
                            && n_digits.chars().all(|c| c.is_ascii_digit())
                            && item.id.to_string().contains(n_digits))
                };

                let kw_ok = if kw.is_empty() {
                    true
                } else if parsed.has_structured_intent() {
                    let tags_match = parsed
                        .tags
                        .iter()
                        .all(|t| item.effect_tags.contains(t));
                    let type_match = parsed
                        .item_type
                        .map(|ty| item.item_type.eq_ignore_ascii_case(ty))
                        .unwrap_or(true);
                    let lock_match = if parsed.prefer_locked && item.state.is_some() {
                        item.state == Some(ItemState::Locked)
                    } else {
                        true
                    };
                    let uncol_match = if parsed.prefer_uncollected && item.collected.is_some() {
                        item.collected == Some(false)
                    } else {
                        true
                    };
                    let residual_match = parsed
                        .residual_keywords
                        .iter()
                        .all(|rk| text_match(rk));
                    (tags_match && type_match && lock_match && uncol_match && residual_match)
                        || text_match(&kw)
                } else {
                    text_match(&kw)
                        || (!kw_digits.is_empty()
                            && kw_digits.chars().all(|c| c.is_ascii_digit())
                            && item.id.to_string().contains(kw_digits))
                };
                q_ok && st_ok && col_ok && pool_ok && tag_ok && kw_ok
            })
            .collect();

        // 默认按品质降序、编号升序排列，便于玩家第一时间看到 Q4/Q3 缺项
        filtered.sort_by(|a, b| {
            let qa = a.quality.map(|v| v as i8).unwrap_or(-1);
            let qb = b.quality.map(|v| v as i8).unwrap_or(-1);
            qb.cmp(&qa).then_with(|| a.id.cmp(&b.id))
        });
        let arc = Arc::new(filtered);
        *self.filtered_items_cache.borrow_mut() = Some((key, Arc::clone(&arc)));
        arc
    }

    #[allow(dead_code)]
    pub fn filtered_items(&self) -> Vec<DisplayItem> {
        (*self.filtered_items_arc()).clone()
    }

    pub fn display_item_by_id(&self, id: u32) -> Option<DisplayItem> {
        let meta = self
            .catalog_item_index
            .get(&id)
            .and_then(|&idx| self.catalog.items.get(idx));
        if let Some(report) = &self.report {
            if let Some(a) = report.items.iter().find(|i| i.id == id) {
                return Some(DisplayItem::from_analyzed(
                    a,
                    meta.and_then(|d| d.huiji_page.clone()),
                    meta.map(|d| d.default_unlocked).unwrap_or(false),
                ));
            }
        }
        meta.map(|d| DisplayItem::from_catalog_only(d, self.prefs.preferred_game_version))
    }

    pub fn clamp_page(&mut self, total: usize) -> (usize, usize) {
        let total_pages = total.div_ceil(self.page_size).max(1);
        if self.page_index >= total_pages {
            self.page_index = total_pages - 1;
        }
        (self.page_index, total_pages)
    }

    pub fn quality_total_in_catalog(&self, quality: Option<u8>) -> usize {
        self.catalog
            .items
            .iter()
            .filter(|i| i.quality_for(self.prefs.preferred_game_version) == quality)
            .count()
    }

    // ------------------------------------------------------------------
    // 自动监听存档变化 & 本局战报 / 时间线
    // ------------------------------------------------------------------

    pub fn toggle_auto_watch(&mut self) {
        self.prefs.auto_watch_save = !self.prefs.auto_watch_save;
        let _ = self.prefs.save(&self.prefs_path);
    }

    pub fn toggle_record_timeline(&mut self) {
        self.prefs.record_timeline = !self.prefs.record_timeline;
        let _ = self.prefs.save(&self.prefs_path);
    }

    /// 轻量轮询当前打开存档的修改时间/体积；仅当文件变动且内容 SHA-256 改变时自动刷新并产出本局战报。
    pub fn poll_watched_save_change(&mut self) -> bool {
        if !self.prefs.auto_watch_save {
            return false;
        }
        let Some(path) = self.active_save_path.clone() else {
            return false;
        };
        let Ok(meta) = fs::metadata(&path) else {
            return false;
        };
        let mtime = meta.modified().ok();
        let len = Some(meta.len());
        if mtime == self.watched_mtime && len == self.watched_len {
            return false;
        }
        if self.stable_probe!=Some((mtime,len)){self.stable_probe=Some((mtime,len));return false;}
        let source = self
            .active_save_source
            .unwrap_or(SaveSource::ExternalImported);
        let Ok(new_snap) = parse_save_file(&path, source) else {
            // 游戏可能正在写入中途，下个周期重试
            return false;
        };
        self.stable_probe=None;self.watched_mtime=mtime;self.watched_len=len;
        if self.active_snapshot.as_ref().is_some_and(|old| old.file_sha256 == new_snap.file_sha256)
        {
            return false;
        }

        let regressed=self.active_snapshot.as_ref().is_some_and(|old|!old.unlocked_achievements.is_subset(&new_snap.unlocked_achievements)||!old.collected_items.is_subset(&new_snap.collected_items));
        if source!=SaveSource::ExternalImported{
            match isaac_atlas_core::save_editor::snapshot_file(&path,&backups_dir(),"进度变化 · 自动快照",true){
                Ok(_)=>self.refresh_backups(),Err(e)=>self.editor_feedback=Some((false,format!("自动快照未保存 · {e}")))
            }
        }
        let had_patch=!self.editor_patch.is_empty();
        self.pending_write=None;self.editor_patch.clear();self.merge_draft=false;
        self.prefs.preferred_game_version=new_snap.layout.game();
        let recap = self
            .active_snapshot
            .as_ref()
            .map(|old| diff_snapshots(old, &new_snap, &self.catalog));
        let new_report = analyze_save(&new_snap, &self.catalog, self.prefs.preferred_game_version);

        let save_label = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("存档.dat")
            .to_string();
        if self.prefs.record_timeline {
            self.timeline = append_timeline_entry(
                &history_file_path(),
                &save_label,
                &new_report,
                recap.as_ref(),
            );
        }

        if let Some(diff) = recap {
            if !diff.is_empty() {
                self.status_message = format!("检测到存档更新：{}", diff.headline_zh());
                self.latest_run_recap = Some(diff);
            }
        }
        if regressed||had_patch{
            let msg=format!("检测到外部存档变化。{}{}",if regressed{"部分进度回退，请检查时间机器。"}else{""},if had_patch{"旧草稿已失效，请重新预览。"}else{""});
            self.status_message=msg.clone();self.editor_feedback=Some((false,msg.clone()));self.push_toast(false,msg);
        }
        self.active_snapshot = Some(new_snap);
        self.report = Some(new_report);
        self.recompute_comparison();
        self.bump_data_epoch();
        if self.prefs.auto_sync_mod_data && self.mod_env.mod_installed {
            self.sync_snapshot_to_hud_mod_silent();
        }
        true
    }

    /// 构造“差最后几件拿死神”按道具池聚合的速刷方案。
    pub fn farming_guide(&self) -> Option<FarmingGuideReport> {
        self.report
            .as_ref()
            .map(|r| build_uncollected_farming_plan_filtered(r, self.farming_effect_tag))
    }

    // ------------------------------------------------------------------
    // 快捷存档编辑器（草稿状态 + 原地补丁提交）
    // ------------------------------------------------------------------

    pub fn effective_mark(&self, char_id: u32, mark: MarkKind) -> MarkCompletion {
        if let Some(&patched) = self.editor_patch.marks.get(&(char_id, mark)) {
            return patched;
        }
        self.active_snapshot
            .as_ref()
            .map(|s| s.mark_for(char_id, mark))
            .unwrap_or(MarkCompletion::NotBeaten)
    }

    pub fn effective_achievement(&self, aid: u32) -> bool {
        if let Some(&v) = self.editor_patch.achievements.get(&aid) {
            return v;
        }
        self.active_snapshot
            .as_ref()
            .map(|s| s.is_achievement_unlocked(aid))
            .unwrap_or(false)
    }

    pub fn effective_item_collected(&self, iid: u32) -> bool {
        if let Some(&v) = self.editor_patch.collected_items.get(&iid) {
            return v;
        }
        self.active_snapshot
            .as_ref()
            .map(|s| s.is_item_collected(iid))
            .unwrap_or(false)
    }

    pub fn effective_challenge_completed(&self, cid: u32) -> bool {
        if let Some(&v) = self.editor_patch.completed_challenges.get(&cid) {
            return v;
        }
        self.active_snapshot
            .as_ref()
            .map(|s| s.completed_challenges.contains(&cid))
            .unwrap_or(false)
    }

    pub fn effective_stats(&self) -> SaveStats {
        let mut st = self
            .active_snapshot
            .as_ref()
            .map(|s| s.stats.clone())
            .unwrap_or_default();
        if let Some(v) = self.editor_patch.shop_donation_coins {
            st.shop_donation_coins = v.min(999);
        }
        if let Some(v) = self.editor_patch.greed_donation_coins {
            st.greed_donation_coins = v.min(1000);
        }
        if let Some(v) = self.editor_patch.eden_tokens {
            st.eden_tokens = v;
        }
        if let Some(v) = self.editor_patch.win_streak {
            st.win_streak = v;
        }
        if let Some(v) = self.editor_patch.best_streak {
            st.best_streak = v;
        }
        st
    }

    pub fn set_draft_mark(&mut self, char_id: u32, mark: MarkKind, status: MarkCompletion) {
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.mark_for(char_id, mark))
            .unwrap_or(MarkCompletion::NotBeaten);
        if status == orig {
            self.editor_patch.marks.remove(&(char_id, mark));
        } else {
            self.editor_patch.marks.insert((char_id, mark), status);
        }

        if self.editor_link_mark_achievements {
            let linked_aids = self.catalog.mark_rewards.iter()
                .filter(|r| r.character_id==char_id && (r.mark_kind==mark||r.mark_kind==MarkKind::AllHard))
                .filter_map(|r|r.achievement_id).collect::<BTreeSet<_>>();
            for aid in linked_aids {
                use isaac_atlas_core::workbench::mark_reward_earned;
                let after=mark_reward_earned(&self.catalog,aid,|c,m|self.effective_mark(c,m));
                let before=self.active_snapshot.as_ref().and_then(|s|mark_reward_earned(&self.catalog,aid,|c,m|s.mark_for(c,m)));
                if let Some(value)=after {
                    if value || before==Some(true) || self.editor_patch.achievements.get(&aid)==Some(&true) {
                        self.set_draft_achievement(aid,value);
                    }
                }
            }
        }
    }

    pub fn cycle_draft_mark(&mut self, char_id: u32, mark: MarkKind) {
        let next = match self.effective_mark(char_id, mark) {
            MarkCompletion::NotBeaten => MarkCompletion::Hard,
            MarkCompletion::Hard => MarkCompletion::Normal,
            MarkCompletion::Normal => MarkCompletion::NotBeaten,
        };
        self.set_draft_mark(char_id, mark, next);
    }

    pub fn set_char_all_marks(&mut self, char_id: u32, status: MarkCompletion) {
        for mark in MarkKind::ALL_POST_IT {
            self.set_draft_mark(char_id, mark, status);
        }
    }

    pub fn set_draft_achievement(&mut self, aid: u32, unlock: bool) {
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.is_achievement_unlocked(aid))
            .unwrap_or(false);
        if unlock == orig {
            self.editor_patch.achievements.remove(&aid);
        } else {
            self.editor_patch.achievements.insert(aid, unlock);
        }
    }

    pub fn toggle_draft_achievement(&mut self, aid: u32) {
        let next = !self.effective_achievement(aid);
        self.set_draft_achievement(aid, next);
    }

    pub fn toggle_draft_item_collected(&mut self, iid: u32) {
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.is_item_collected(iid))
            .unwrap_or(false);
        let next = !self.effective_item_collected(iid);
        if next == orig {
            self.editor_patch.collected_items.remove(&iid);
        } else {
            self.editor_patch.collected_items.insert(iid, next);
        }
    }

    pub fn toggle_draft_challenge(&mut self, cid: u32) {
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.completed_challenges.contains(&cid))
            .unwrap_or(false);
        let next = !self.effective_challenge_completed(cid);
        if next == orig {
            self.editor_patch.completed_challenges.remove(&cid);
        } else {
            self.editor_patch.completed_challenges.insert(cid, next);
        }
        if self.editor_link_mark_achievements {
            if let Some(ch) = CHALLENGES.iter().find(|c| c.id == cid) {
                if let Some(aid) = ch.achievement_id {
                    self.set_draft_achievement(aid, next);
                }
            }
        }
    }

    pub fn set_draft_shop_donation(&mut self, val: u32) {
        let clamped = val.min(999);
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.stats.shop_donation_coins)
            .unwrap_or(0);
        if clamped == orig {
            self.editor_patch.shop_donation_coins = None;
        } else {
            self.editor_patch.shop_donation_coins = Some(clamped);
        }
    }

    pub fn set_draft_greed_donation(&mut self, val: u32) {
        let clamped = val.min(1000);
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.stats.greed_donation_coins)
            .unwrap_or(0);
        if clamped == orig {
            self.editor_patch.greed_donation_coins = None;
        } else {
            self.editor_patch.greed_donation_coins = Some(clamped);
        }
    }

    pub fn set_draft_eden_tokens(&mut self, val: u32) {
        let clamped = val.min(99_999);
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.stats.eden_tokens)
            .unwrap_or(0);
        if clamped == orig {
            self.editor_patch.eden_tokens = None;
        } else {
            self.editor_patch.eden_tokens = Some(clamped);
        }
    }

    pub fn set_draft_win_streak(&mut self, val: i32) {
        let clamped = val.clamp(-999, 9999);
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.stats.win_streak)
            .unwrap_or(0);
        if clamped == orig {
            self.editor_patch.win_streak = None;
        } else {
            self.editor_patch.win_streak = Some(clamped);
        }
    }

    pub fn set_draft_best_streak(&mut self, val: u32) {
        let clamped = val.min(9999);
        let orig = self
            .active_snapshot
            .as_ref()
            .map(|s| s.stats.best_streak)
            .unwrap_or(0);
        if clamped == orig {
            self.editor_patch.best_streak = None;
        } else {
            self.editor_patch.best_streak = Some(clamped);
        }
    }

    pub fn apply_editor_preset(&mut self, preset: EditorPreset) {
        let Some(snap) = self.active_snapshot.as_ref() else {
            self.editor_feedback = Some((false, "请先载入一份存档后再应用预设。".into()));
            return;
        };
        let preset_patch = build_preset_patch(preset, &self.catalog, snap);
        for (k, v) in preset_patch.achievements {
            self.editor_patch.achievements.insert(k, v);
        }
        for (k, v) in preset_patch.collected_items {
            self.editor_patch.collected_items.insert(k, v);
        }
        for (k, v) in preset_patch.completed_challenges {
            self.editor_patch.completed_challenges.insert(k, v);
        }
        for (k, v) in preset_patch.marks {
            self.editor_patch.marks.insert(k, v);
        }
        if preset_patch.shop_donation_coins.is_some() {
            self.editor_patch.shop_donation_coins = preset_patch.shop_donation_coins;
        }
        if preset_patch.greed_donation_coins.is_some() {
            self.editor_patch.greed_donation_coins = preset_patch.greed_donation_coins;
        }
        if preset_patch.eden_tokens.is_some() {
            self.editor_patch.eden_tokens = preset_patch.eden_tokens;
        }
        self.editor_feedback = Some((
            true,
            format!(
                "已载入预设「{}」至待提交草稿（共 {} 项改动，尚未写入磁盘）。",
                preset.label_zh(),
                self.editor_patch.change_count()
            ),
        ));
    }

    /// 推算当前存档所在目录的指定槽位（1/2/3）目标路径（用于“另存到空槽位”与“槽位克隆”）。
    pub fn sibling_slot_path(&self, slot: u8) -> Option<PathBuf> {
        if !(1..=3).contains(&slot) {
            return None;
        }
        if let Some(cur) = self.active_save_path.as_ref() {
            let parent = cur.parent()?;
            return Some(parent.join(format!("rep+persistentgamedata{slot}.dat")));
        }
        self.discovery
            .accounts
            .first()
            .map(|a| a.root_dir.join(format!("rep+persistentgamedata{slot}.dat")))
    }

    /// 提交当前编辑器草稿到指定目标路径（自动备份 + CRC32 回读验签 + 原子替换）。
    pub fn commit_editor_patch_to_path(
        &mut self,
        target_path: &Path,
        is_overwrite_current: bool,
        note: &str,
    ) {
        self.pending_write=None;
        self.finish_editor_patch(target_path,is_overwrite_current,note,false);
    }

    pub fn confirm_editor_patch(&mut self){
        if let Some((path,same,note,_,_))=self.pending_write.clone(){
            self.finish_editor_patch(&path,same,&note,true);
        }
    }

    fn finish_editor_patch(&mut self,target_path:&Path,is_overwrite_current:bool,note:&str,confirmed:bool){
        let Some(source_path) = self.active_save_path.clone() else {
            self.editor_feedback = Some((false, "当前未加载任何存档，无法写入。".into()));
            return;
        };
        if self.editor_patch.is_empty() {
            self.editor_feedback = Some((false, "当前草稿暂无任何改动。".into()));
            return;
        }
        if self.merge_draft && (is_overwrite_current || target_path.exists()) {
            self.editor_feedback=Some((false,"合并草稿请另存为新的 .dat 文件，以保留两份来源存档。".into()));return;
        }
        if !is_overwrite_current && target_path==source_path { self.editor_feedback=Some((false,"副本必须使用不同路径".into()));return; }
        if self.isaac_running || crate::platform::is_isaac_process_running() {
            self.editor_feedback = Some((
                false,
                "检测到《以撒的结合》(isaac-ng.exe) 正在运行！为防止游戏退出时覆盖修改，已阻止覆写当前存档——请先关闭游戏。"
                    .into(),
            ));
            return;
        }

        let orig_bytes = match fs::read(&source_path) {
            Ok(b) => b,
            Err(e) => {
                self.editor_feedback = Some((false, format!("读取原存档失败：{e}")));
                return;
            }
        };

        let hash=isaac_atlas_core::checksum::sha256_hex(&orig_bytes);
        if !self.active_snapshot.as_ref().is_some_and(|s|s.file_sha256==hash){self.pending_write=None;self.editor_feedback=Some((false,"源文件已变化，需重新载入后再编辑".into()));return;}
        let expected=match isaac_atlas_core::workbench::disk_hash(target_path){Ok(v)=>v,Err(e)=>{self.editor_feedback=Some((false,e.to_string()));return;}};
        if is_overwrite_current && (expected!=hash||target_path!=source_path){self.pending_write=None;self.editor_feedback=Some((false,"目标文件已变化".into()));return;}
        let layout = ChecklistLayout::default();
        let (patched_bytes, summary) =
            match apply_save_patch_bytes(&orig_bytes, &self.editor_patch, &layout) {
                Ok(res) => res,
                Err(e) => {
                    self.editor_feedback = Some((false, format!("原地补丁校验失败：{e}")));
                    return;
                }
            };

        let preview=(target_path.to_owned(),is_overwrite_current,note.to_owned(),self.editor_patch.clone(),expected.clone());
        if confirmed && self.pending_write.as_ref()!=Some(&preview){
            self.pending_write=None; self.editor_feedback=Some((false,"草稿或写入目标已变化，请重新预览".into()));return;
        }
        if !confirmed{
            self.pending_write=Some(preview);self.editor_feedback=Some((true,"请在写入预览中确认目标和逐项差异。".into()));return;
        }
        self.pending_write=None;
        match isaac_atlas_core::save_editor::write_checked(target_path,&patched_bytes,&backups_dir(),note,&expected) {
            Ok(backup_opt) => {
                self.backups = list_backups(&backups_dir());
                self.rescan_local_accounts();
                let backup_hint = backup_opt
                    .map(|b| format!("（原档已自动备份：{}）", b.created_label))
                    .unwrap_or_else(|| "（已作为新文件写出）".into());
                let msg = format!(
                    "写入成功！CRC32 0x{:08X} 校验通过 · 应用 标记{} / 成就{} / 图鉴{} / 挑战{} / 计数{} {backup_hint}",
                    summary.new_checksum,
                    summary.applied_marks,
                    summary.applied_achievements,
                    summary.applied_items,
                    summary.applied_challenges,
                    summary.applied_counters,
                );
                if is_overwrite_current {
                    let src = self
                        .active_save_source
                        .unwrap_or(SaveSource::LocalNoCloud);
                    let acc = self.prefs.last_account_id.clone();
                    let slot = self.prefs.last_slot;
                    self.load_save_file(target_path, src, acc, slot);
                } else {
                    self.editor_patch.clear();self.merge_draft=false;
                }
                self.editor_feedback = Some((true, msg));
            }
            Err(e) => {
                self.editor_feedback = Some((false, format!("写入失败：{e}")));
            }
        }
    }

    // ------------------------------------------------------------------
    // 备份管家 & 槽位克隆
    // ------------------------------------------------------------------

    pub fn refresh_backups(&mut self) {
        self.backups = list_backups(&backups_dir());
    }

    pub fn create_manual_backup(&mut self) {
        let Some(path) = self.active_save_path.clone() else {
            self.editor_feedback = Some((false, "请先选择一份存档再创建备份。".into()));
            return;
        };
        match create_backup(&path, &backups_dir(), "手动快照备份") {
            Ok(rec) => {
                self.backups = list_backups(&backups_dir());
                self.editor_feedback = Some((
                    true,
                    format!("已创建备份：{}（{}）", rec.source_filename, rec.created_label),
                ));
            }
            Err(e) => {
                self.editor_feedback = Some((false, format!("创建备份失败：{e}")));
            }
        }
    }

    pub fn restore_backup_by_id(&mut self, backup_id: &str) {
        if self.isaac_running || crate::platform::is_isaac_process_running() {
            self.editor_feedback = Some((
                false,
                "检测到游戏正在运行，请先关闭《以撒的结合》后再恢复备份。".into(),
            ));
            return;
        }
        let Some(rec) = self.backups.iter().find(|b| b.id == backup_id).cloned() else {
            return;
        };
        let target = rec.source_path.clone();
        match restore_backup(&rec, &target, &backups_dir()) {
            Ok(_) => {
                self.backups = list_backups(&backups_dir());
                if self.active_save_path.as_deref() == Some(target.as_path()) {
                    let src = self
                        .active_save_source
                        .unwrap_or(SaveSource::LocalNoCloud);
                    let acc = self.prefs.last_account_id.clone();
                    let slot = self.prefs.last_slot;
                    self.load_save_file(&target, src, acc, slot);
                }
                self.editor_feedback = Some((
                    true,
                    format!("已将 {} 恢复到 {} 的备份状态。", rec.source_filename, rec.created_label),
                ));
            }
            Err(e) => {
                self.editor_feedback = Some((false, format!("恢复备份失败：{e}")));
            }
        }
    }

    pub fn delete_backup_by_id(&mut self, backup_id: &str) {
        if let Err(e) = delete_backup(backup_id, &backups_dir()) {
            self.editor_feedback = Some((false, format!("删除备份失败：{e}")));
        } else {
            self.backups = list_backups(&backups_dir());
            self.editor_feedback = Some((true, "已删除选定备份文件。".into()));
        }
    }

    /// 一键解锁当前存档中的指定道具（自动备份 + 解锁对应成就 + CRC32 校验 + 实时重载并刷新全站视图）。
    pub fn quick_unlock_item(&mut self, item_id: u32) -> Result<String, String> {
        let Some(save_path) = self.active_save_path.clone() else {
            return Err("请先加载一份本机存档后再一键解锁道具。".into());
        };
        if self.isaac_running || crate::platform::is_isaac_process_running() {
            return Err("检测到《以撒的结合》正在运行！请先关闭游戏再解锁，避免退出时覆盖存档。".into());
        }
        let item = self
            .display_item_by_id(item_id)
            .ok_or_else(|| format!("未在资料库中找到道具 C{item_id}。"))?;
        if !self.catalog.items.iter().any(|x|x.id==item_id && x.verification_status==isaac_atlas_core::VerificationStatus::Verified && !x.default_unlocked) {
            return Err("未找到已核实的解锁映射".into());
        }
        let Some(aid) = item.achievement_id else {
            return Err(format!("道具「{}」为初始可用或暂无对应解锁成就 ID。", item.name_zh));
        };
        if item.unlocked == Some(true) {
            return Ok(format!("道具「{}」当前已是已解锁状态。", item.name_zh));
        }

        let orig_bytes = fs::read(&save_path).map_err(|e| format!("读取当前存档失败：{e}"))?;
        let expected=isaac_atlas_core::checksum::sha256_hex(&orig_bytes);
        if !self.active_snapshot.as_ref().is_some_and(|s|s.file_sha256==expected){return Err("存档已变化，请先刷新".into());}
        if !self.editor_patch.is_empty(){return Err("当前有未提交的修改，请先处理草稿或将本件加入草稿。".into());}
        let mut patch = SavePatch::default();
        patch.achievements.insert(aid, true);
        let layout = ChecklistLayout::default();
        let (patched_bytes, summary) = apply_save_patch_bytes(&orig_bytes, &patch, &layout)
            .map_err(|e| format!("生成解锁补丁失败：{e}"))?;

        let note = format!("一键解锁道具「{}」(成就 #{aid}) 前的自动备份", item.name_zh);
        let backup_opt = isaac_atlas_core::save_editor::write_checked(&save_path,&patched_bytes,&backups_dir(),&note,&expected)
            .map_err(|e| format!("写入存档失败：{e}"))?;
        self.backups = list_backups(&backups_dir());

        let src = self.active_save_source.unwrap_or(SaveSource::LocalNoCloud);
        let acc = self.prefs.last_account_id.clone();
        let slot = self.prefs.last_slot;
        self.load_save_file(&save_path, src, acc, slot);

        let bk_hint = backup_opt
            .map(|b| format!("（原档已备份：{}）", b.created_label))
            .unwrap_or_default();
        let msg = format!(
            "已解锁「{}」（成就 #{aid}，CRC32 0x{:08X}）{bk_hint}",
            item.name_zh, summary.new_checksum
        );
        self.status_message = msg.clone();
        Ok(msg)
    }

    pub fn clone_current_save_to_slot(&mut self, slot: u8) {
        if self.isaac_running || crate::platform::is_isaac_process_running() {
            self.editor_feedback = Some((
                false,
                "检测到游戏正在运行，请先关闭《以撒的结合》后再克隆槽位。".into(),
            ));
            return;
        }
        let Some(src) = self.active_save_path.clone() else {
            self.editor_feedback = Some((false, "请先加载一份源存档。".into()));
            return;
        };
        let Some(target) = self.sibling_slot_path(slot) else {
            self.editor_feedback = Some((false, "无法确定目标槽位路径。".into()));
            return;
        };
        if target == src {
            self.editor_feedback = Some((false, format!("当前存档本身就是槽位 {slot}，无需克隆。")));
            return;
        }
        if !self.active_snapshot.as_ref().is_some_and(|s|isaac_atlas_core::workbench::disk_hash(&src).ok().as_ref()==Some(&s.file_sha256)) {
            self.editor_feedback=Some((false,"源文件已变化，请先刷新后再克隆".into()));return;
        }
        let note = format!("克隆当前存档覆盖槽位 {slot} 前的自动备份");
        match clone_save_to_path(&src, &target, &backups_dir(), &note) {
            Ok(bk) => {
                self.backups = list_backups(&backups_dir());
                self.rescan_local_accounts();
                let suffix = if bk.is_some() {
                    "（原槽位存档已自动备份）"
                } else {
                    ""
                };
                self.editor_feedback = Some((
                    true,
                    format!("已将当前存档克隆至槽位 {slot}：{}{}。", target.display(), suffix),
                ));
            }
            Err(e) => {
                self.editor_feedback = Some((false, format!("槽位克隆失败：{e}")));
            }
        }
    }

    // ------------------------------------------------------------------
    // 双存档对比（好友 PK）
    // ------------------------------------------------------------------

    pub fn load_compare_save(&mut self, path: &Path, label: String) {
        self.compare_save_path=None;self.compare_save_label=None;self.compare_snapshot=None;self.compare_report=None;self.recompute_comparison();
        match parse_save_file(path, SaveSource::ExternalImported) {
            Ok(snap) => {
                let rep = analyze_save(&snap, &self.catalog, snap.layout.game());
                self.compare_save_path = Some(path.to_path_buf());
                self.compare_save_label = Some(label);
                self.compare_snapshot = Some(snap);
                self.compare_report = Some(rep);
                self.recompute_comparison();
                self.editor_feedback = Some((true, "已加载对比存档并生成双档 PK 报告。".into()));
            }
            Err(e) => {
                self.editor_feedback = Some((false, format!("加载对比存档失败：{e}")));
            }
        }
    }

    pub fn clear_compare_save(&mut self) {
        self.compare_save_path = None;
        self.compare_save_label = None;
        self.compare_snapshot = None;
        self.compare_report = None;
        self.comparison = None;
    }

    pub fn recompute_comparison(&mut self) {
        if let (Some(left), Some(right)) = (self.report.as_ref(), self.compare_report.as_ref()) {
            let left_label = self
                .active_save_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("当前存档")
                .to_string();
            let right_label = self
                .compare_save_label
                .clone()
                .unwrap_or_else(|| "对比存档".into());
            self.comparison = Some(compare_reports(&left_label, left, &right_label, right));
        } else {
            self.comparison = None;
        }
    }
}

fn load_best_catalog() -> (Catalog, String) {
    for candidate in external_catalog_candidate_paths() {
        if candidate.is_file() {
            if let Ok(cat) = load_catalog_from_file(&candidate) {
                let report = validate_candidate_catalog(None, &cat);
                if report.valid && cat.meta.schema_version==2 {
                    return (
                        cat,
                        format!("外部资料库：{}", candidate.display()),
                    );
                }
            }
        }
    }
    let embedded = load_embedded_catalog().expect("内置离线资料库必须合法");
    (embedded, "内置离线资料库（编译期嵌入）".into())
}

fn collect_all_pools(catalog: &Catalog) -> Vec<String> {
    let mut set = BTreeSet::new();
    for item in &catalog.items {
        for p in &item.pools {
            if !p.trim().is_empty() {
                set.insert(p.clone());
            }
        }
    }
    set.into_iter().collect()
}

fn build_catalog_item_index(catalog: &Catalog) -> HashMap<u32, usize> {
    catalog
        .items
        .iter()
        .enumerate()
        .map(|(idx, item)| (item.id, idx))
        .collect()
}

#[cfg(test)]
mod v1_tests {
    use super::*;
    use isaac_atlas_core::{build_synthetic_save,SyntheticSaveSpec};
    #[test]
    fn preview_requires_confirm_and_rechecks_both_files(){
        // Skip isolation-dependent desktop checks unless the runner supplies a sandbox.
        let Some(base)=std::env::var_os("ISAAC_ATLAS_TEST_HOME").map(PathBuf::from) else{return};
        let dir=base.join(format!("synthetic-{}",std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let f=dir.join("synthetic.dat");let copy=dir.join("merged.dat");
        let original=build_synthetic_save(&Default::default());
        let external=build_synthetic_save(&SyntheticSaveSpec{unlocked_achievements:vec![7],..Default::default()});
        fs::write(&f,&original).unwrap();
        let mut state=AtlasDesktopState::bootstrap();
        assert!(state.discovery.accounts.is_empty());
        assert!(state.run_history.is_empty());
        assert!(state.mod_env.game_dir.is_none());
        assert!(state.prefs_path.starts_with(&base));
        state.load_save_file(&f,SaveSource::LocalNoCloud,None,None);
        state.editor_patch.counters.insert(3,99);
        state.isaac_running=true;
        state.commit_editor_patch_to_path(&f,true,"blocked");
        assert!(state.pending_write.is_none());state.isaac_running=false;
        for _ in 0..2 {state.commit_editor_patch_to_path(&f,true,"preview");}
        assert!(state.pending_write.is_some(),"{:?}",state.editor_feedback);
        assert_eq!(fs::read(&f).unwrap(),original);
        state.editor_patch.counters.insert(3,50);
        state.confirm_editor_patch();
        assert_eq!(fs::read(&f).unwrap(),original);
        state.commit_editor_patch_to_path(&f,true,"preview");
        fs::write(&f,&external).unwrap();state.confirm_editor_patch();
        assert_eq!(fs::read(&f).unwrap(),external);
        assert!(!state.poll_watched_save_change());assert!(state.poll_watched_save_change());
        assert!(state.backups.iter().any(|r|r.automatic&&r.source_path==f));
        state.merge_draft=true;state.editor_patch.counters.insert(3,100);
        state.commit_editor_patch_to_path(&f,true,"merge");assert!(state.pending_write.is_none());
        state.commit_editor_patch_to_path(&copy,false,"merge");assert!(!copy.exists());
        fs::write(&copy,&original).unwrap();
        state.confirm_editor_patch();assert_eq!(fs::read(&copy).unwrap(),original);
        let new_file=dir.join("result.dat");state.commit_editor_patch_to_path(&new_file,false,"merge");
        state.confirm_editor_patch();
        assert_eq!(parse_save_file(&new_file,SaveSource::ExternalImported).unwrap().event_counters[3],100);
        assert_eq!(fs::read(&f).unwrap(),external);
        state.editor_patch.counters.insert(3,18);
        state.commit_editor_patch_to_path(&f,true,"backup");state.confirm_editor_patch();
        assert_eq!(state.active_snapshot.as_ref().unwrap().event_counters[3],18);
        let record=state.backups.iter().find(|r|!r.automatic&&r.source_path==f).unwrap().clone();
        state.restore_backup_by_id(&record.id);
        assert_eq!(fs::read(f).unwrap(),external);
    }
}
