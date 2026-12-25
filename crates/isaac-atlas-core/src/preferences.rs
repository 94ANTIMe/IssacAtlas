use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AtlasError, Result};
use crate::goal_wizard::GoalRef;
use crate::model::{GameVersion, RouteStrategy};

fn default_true() -> bool {
    true
}

fn default_nav_layout() -> String {
    "sidebar".to_string()
}

/// 本机用户偏好（不随分享包分发，不写入公开资料库 SQLite）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPreferences {
    pub last_save_path: Option<PathBuf>,
    pub last_account_id: Option<String>,
    pub last_slot: Option<u8>,
    pub preferred_game_version: GameVersion,
    pub preferred_strategy: RouteStrategy,
    pub custom_game_dir: Option<PathBuf>,
    #[serde(default)]
    pub preferred_theme: Option<String>,
    #[serde(default = "default_true")]
    pub auto_watch_save: bool,
    #[serde(default = "default_true")]
    pub record_timeline: bool,
    #[serde(default)]
    pub update_manifest_url: Option<String>,
    #[serde(default = "default_true")]
    pub auto_hot_reload_catalog: bool,
    #[serde(default)]
    pub pinned_goals: Vec<GoalRef>,
    #[serde(default = "default_true")]
    pub recap_export_privacy_mask: bool,
    #[serde(default = "default_true")]
    pub overlay_auto_attach: bool,
    #[serde(default = "default_true")]
    pub overlay_click_through: bool,
    #[serde(default = "default_true")]
    pub gamepad_enabled: bool,
    #[serde(default)]
    pub record_short_resets: bool,
    #[serde(default = "default_true")]
    pub auto_sync_mod_data: bool,
    #[serde(default = "default_nav_layout")]
    pub nav_layout: String,
    #[serde(default)]
    pub reduce_motion: Option<bool>,
    #[serde(default)]
    pub ui_edition: Option<String>,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            last_save_path: None,
            last_account_id: None,
            last_slot: None,
            preferred_game_version: GameVersion::RepentancePlus,
            preferred_strategy: RouteStrategy::Quality4First,
            custom_game_dir: None,
            preferred_theme: None,
            auto_watch_save: true,
            record_timeline: true,
            update_manifest_url: None,
            auto_hot_reload_catalog: true,
            pinned_goals: Vec::new(),
            recap_export_privacy_mask: true,
            overlay_auto_attach: true,
            overlay_click_through: true,
            gamepad_enabled: true,
            record_short_resets: false,
            auto_sync_mod_data: true,
            nav_layout: default_nav_layout(),
            reduce_motion: None,
            ui_edition: None,
        }
    }
}

impl AppPreferences {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| AtlasError::Io {
                path: parent.to_path_buf(),
                source: e,
            })?;
        }
        let body = serde_json::to_string_pretty(self)?;
        fs::write(path, body).map_err(|e| AtlasError::Io {
            path: path.to_path_buf(),
            source: e,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_legacy_preferences_with_new_v040_defaults() {
        let legacy_json = r#"{
            "last_save_path": null,
            "last_account_id": null,
            "last_slot": null,
            "preferred_game_version": "repentance_plus",
            "preferred_strategy": "quality4_first",
            "custom_game_dir": null
        }"#;
        let prefs: AppPreferences = serde_json::from_str(legacy_json).unwrap();
        assert!(!prefs.record_short_resets);
        assert!(prefs.auto_sync_mod_data);
        assert!(prefs.auto_watch_save);
        assert_eq!(prefs.nav_layout, "sidebar");

        let mut updated = prefs;
        updated.nav_layout = "top_capsule".to_string();
        let serialized = serde_json::to_string(&updated).unwrap();
        let reloaded: AppPreferences = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reloaded.nav_layout, "top_capsule");
    }
}
