pub mod library;
pub mod mechanics;
pub mod workbench;
pub mod analyzer;
pub mod app_update;
pub mod catalog_store;
pub mod challenges;
pub mod checksum;
pub mod effect_tags;
pub mod error;
pub mod farming;
pub mod goal_wizard;
pub mod local_assets;
pub mod log_radar;
pub mod mod_bridge;
pub mod model;
pub mod preferences;
pub mod run_history;
pub mod save_diff;
pub mod save_editor;
pub mod save_parser;
pub mod steam_locator;
pub mod updater;

pub use analyzer::{
    analyze_save, AnalysisReport, AnalyzedItem, AnalyzedUnlockable, CharacterProgress,
    DeadGodProgress, RunRecommendation, UnlockableCategoryStats,
};
pub use app_update::{
    compare_semver, evaluate_update_check, has_catalog_hot_rollback, hot_apply_catalog_file,
    hot_rollback_catalog, list_cold_rollbacks, load_last_cold_update_status,
    parse_update_manifest_json, verify_file_sha256, ColdRollbackEntry, LastColdUpdateStatus,
    UpdateCheckResult, UpdateManifest, APP_VERSION, DEFAULT_GITHUB_MANIFEST_FALLBACK_URL,
    DEFAULT_GITHUB_RELEASES_PAGE_URL, DEFAULT_GITHUB_RELEASE_API_URL, DEFAULT_GITHUB_REPO,
};
pub use catalog_store::{
    load_catalog_from_file, load_embedded_catalog, replace_catalog_atomic,
    validate_candidate_catalog, CatalogValidationReport, SQLITE_SCHEMA_SQL,
};
pub use challenges::{analyze_challenges, ChallengeDef, ChallengeProgress, CHALLENGES, TOTAL_CHALLENGES};
pub use effect_tags::{
    extract_item_tags, extract_item_tags_from_parts, normalize_search_aliases, parse_effect_query,
    EffectTag, ParsedEffectQuery,
};
pub use error::{AtlasError, Result};
pub use farming::{
    build_uncollected_farming_plan, build_uncollected_farming_plan_filtered, FarmingGuideReport,
    FarmingItemEntry, PoolFarmingGroup,
};
pub use goal_wizard::{
    resolve_goal_chain, search_goals, DependencyStep, DependencyStepKind, GoalDependencyPlan,
    GoalRef, GoalSearchHit,
};
pub use log_radar::{
    default_isaac_log_path, extract_lua_run_records_from_log, floor_name_zh,
    map_player_subtype_to_character_id, parse_isaac_log_text, room_type_name_zh, LiveRadarTracker,
    LiveRunState, LOG_TAIL_MAX_BYTES,
};
pub use mod_bridge::{
    collect_mod_saved_runs, collect_mod_saved_runs_from_dirs, detect_isaac_game_dir,
    detect_isaac_game_dir_uncached, escape_lua_string, find_isaac_game_dir_in_libraries,
    inspect_mod_environment, inspect_mod_environment_for_game_dir, install_or_update_hud_mod,
    parse_library_folders_vdf, sync_save_snapshot_to_mod, uninstall_hud_mod, ModEnvironmentStatus,
    HUD_MOD_FOLDER_NAME, HUD_SYNC_LUA_FILENAME,
};
pub use model::{
    Catalog, GameVersion, ItemState, MarkKind, RouteStrategy, SaveSource, UnlockableCategory,
    UnlockableDef, VerificationStatus,
};
pub use preferences::AppPreferences;
pub use run_history::{
    boss_mark_kind_from_entity, boss_name_zh, curse_mask_to_zh, difficulty_name_zh,
    format_unix_yyyy_mm_dd_hh_mm, is_major_mark_boss, load_run_history, merge_run_records,
    parse_lua_mod_save_payload, parse_lua_run_json, save_run_history, summarize_run_history,
    RunBossKill, RunFloorVisit, RunHistoryStore, RunHistorySummary, RunItemEntry, RunOutcome,
    RunPlayerSnapshot, RunRecord, RunStatsSnapshot, RunTrinketEntry, MAX_RUN_HISTORY_RECORDS,
};
pub use save_diff::{
    append_timeline_entry, compare_reports, diff_snapshots, load_timeline, CharacterCompareRow,
    CompareItemBrief, ProgressTimelineEntry, RunRecapDiff, SaveComparisonReport,
};
pub use save_editor::{
    apply_save_patch_bytes, backup_and_write_save_atomic, build_preset_patch, clone_save_to_path,
    create_backup, delete_backup, list_backups, restore_backup, BackupRecord, EditorPreset,
    PatchApplySummary, SavePatch,
};
pub use save_parser::{
    build_synthetic_save, parse_save_bytes, parse_save_file, ChecklistLayout, MarkCompletion,
    SaveFormatVersion, SaveSnapshot, SaveStats, SyntheticSaveSpec,
};
pub use steam_locator::{
    discover_in_roots, discover_local_machine, read_windows_reg_string, validate_last_selection,
    DiscoveredAccount, DiscoveryResult, SaveSlotEntry, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
};
