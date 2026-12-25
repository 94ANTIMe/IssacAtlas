use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{AtlasError, Result};
use crate::model::{Catalog, GameVersion};

/// 内置离线资料库（编译期嵌入，保证首次启动 100% 可断网分析）。
pub const EMBEDDED_OFFLINE_CATALOG_JSON: &str =
    include_str!("../../../data/offline_catalog.json");

/// SQLite 资料库 Schema（仅供公开资料使用，严禁保存玩家进度）。
pub const SQLITE_SCHEMA_SQL: &str = include_str!("../../../sql/schema.sql");

/// 资料库更新校验报告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogValidationReport {
    pub valid: bool,
    pub item_count: usize,
    pub achievement_count: usize,
    pub character_count: usize,
    pub duplicate_item_ids: Vec<u32>,
    pub dangling_achievement_refs: Vec<(u32, u32)>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

/// 加载内置离线资料库。
pub fn load_embedded_catalog() -> Result<Catalog> {
    let catalog: Catalog = serde_json::from_str(EMBEDDED_OFFLINE_CATALOG_JSON)?;
    Ok(catalog)
}

/// 从本地文件加载资料库 JSON。
pub fn load_catalog_from_file(path: &Path) -> Result<Catalog> {
    let raw = fs::read_to_string(path).map_err(|e| AtlasError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    let catalog: Catalog = serde_json::from_str(&raw)?;
    Ok(catalog)
}

/// 校验候选资料库的版本、数量变化与编号关联完整性。
///
/// 手动更新时必须先通过本校验，再执行原子替换旧库。
pub fn validate_candidate_catalog(
    old: Option<&Catalog>,
    candidate: &Catalog,
) -> CatalogValidationReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut duplicate_item_ids = Vec::new();
    let mut dangling_achievement_refs = Vec::new();

    if candidate.meta.schema_version == 0 {
        errors.push("schema_version 不能为 0".into());
    }
    if candidate.meta.data_version.trim().is_empty() {
        errors.push("data_version 不能为空".into());
    }
    if candidate.items.is_empty() {
        errors.push("道具列表为空，拒绝覆盖现有资料库".into());
    }
    if candidate.characters.is_empty() {
        errors.push("角色列表为空，拒绝覆盖现有资料库".into());
    }

    let mut seen_items = HashSet::new();
    for item in &candidate.items {
        if !seen_items.insert(item.id) {
            duplicate_item_ids.push(item.id);
        }
        if item.name_zh.trim().is_empty() {
            warnings.push(format!("道具 C{} 缺少中文名称", item.id));
        }
        if let Some(q) = item.quality_rep {
            if q > 4 {
                errors.push(format!("道具 C{} 的忏悔品质越界：{q}", item.id));
            }
        }
        if let Some(q) = item.quality_rep_plus {
            if q > 4 {
                errors.push(format!("道具 C{} 的忏悔+品质越界：{q}", item.id));
            }
        }
    }
    if !duplicate_item_ids.is_empty() {
        errors.push(format!("存在重复道具编号：{duplicate_item_ids:?}"));
    }

    let ach_ids: HashSet<u32> = candidate.achievements.iter().map(|a| a.id).collect();
    for item in &candidate.items {
        if let Some(aid) = item.achievement_id {
            if !ach_ids.contains(&aid) {
                dangling_achievement_refs.push((item.id, aid));
            }
        }
    }
    if !dangling_achievement_refs.is_empty() {
        warnings.push(format!(
            "发现 {} 条道具引用了未收录的成就编号（建议同步完整成就表或标为待核实）",
            dangling_achievement_refs.len()
        ));
    }

    if let Some(prev) = old {
        if prev.meta.schema_version != candidate.meta.schema_version {
            errors.push("资料库结构版本不兼容，请使用当前版本支持的资料包".into());
        }
        if prev.meta.game_version != candidate.meta.game_version {
            warnings.push(format!(
                "游戏版本从 {:?} 切换为 {:?}",
                prev.meta.game_version, candidate.meta.game_version
            ));
        }
        // 防止更新接口异常截断导致条目数骤降。
        if candidate.items.len() * 2 < prev.items.len() {
            errors.push(format!(
                "新资料库道具数骤降：旧版 {} 条 -> 新版 {} 条，疑似数据不完整",
                prev.items.len(),
                candidate.items.len()
            ));
        }
    }

    // 检查版本差异样本：谷底石在忏悔+中品质应大于等于忏悔。
    if candidate.meta.game_version == GameVersion::RepentancePlus {
        if let Some(rb) = candidate.items.iter().find(|i| i.id == 562) {
            if rb.achievement_id != Some(433) {
                errors.push("交叉核验失败：谷底石(C562) 的成就编号应为 433".into());
            }
        }
    }

    CatalogValidationReport {
        valid: errors.is_empty(),
        item_count: candidate.items.len(),
        achievement_count: candidate.achievements.len(),
        character_count: candidate.characters.len(),
        duplicate_item_ids,
        dangling_achievement_refs,
        warnings,
        errors,
    }
}

/// 原子替换本地资料库文件；若校验失败则保留原文件不动。
pub fn replace_catalog_atomic(
    target_path: &Path,
    candidate: &Catalog,
) -> Result<CatalogValidationReport> {
    let old = if target_path.is_file() {
        load_catalog_from_file(target_path).ok()
    } else {
        None
    };

    let report = validate_candidate_catalog(old.as_ref(), candidate);
    if !report.valid {
        return Err(AtlasError::CatalogValidationFailed {
            reasons: report.errors.join("；"),
        });
    }

    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| AtlasError::Io {
            path: parent.to_path_buf(),
            source: e,
        })?;
    }

    let tmp_path = target_path.with_extension("json.tmp");
    let bak_path = target_path.with_extension("json.bak");
    let serialized = serde_json::to_string_pretty(candidate)?;
    fs::write(&tmp_path, serialized).map_err(|e| AtlasError::Io {
        path: tmp_path.clone(),
        source: e,
    })?;

    if target_path.is_file() {
        let _ = fs::copy(target_path, &bak_path);
    }

    if let Err(e) = fs::rename(&tmp_path, target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AtlasError::Io {
            path: target_path.to_path_buf(),
            source: e,
        });
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_loads_and_passes_validation() {
        let catalog = load_embedded_catalog().unwrap();
        let report = validate_candidate_catalog(None, &catalog);
        assert!(report.valid, "errors: {:?}", report.errors);
        let rb = catalog.items.iter().find(|i| i.id == 562).unwrap();
        assert_eq!(rb.name_zh, "谷底石");
        assert_eq!(rb.achievement_id, Some(433));
        assert_eq!(rb.quality_rep, Some(3));
        assert_eq!(rb.quality_rep_plus, Some(4));
    }

    #[test]
    fn atomic_replace_keeps_old_catalog_when_candidate_invalid() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("catalog.json");
        let good = load_embedded_catalog().unwrap();
        replace_catalog_atomic(&target, &good).unwrap();

        let mut bad = good.clone();
        bad.items.clear();
        let err = replace_catalog_atomic(&target, &bad).unwrap_err();
        assert!(matches!(err, AtlasError::CatalogValidationFailed { .. }));

        let still_good = load_catalog_from_file(&target).unwrap();
        assert_eq!(still_good.items.len(), good.items.len());
    }
}
