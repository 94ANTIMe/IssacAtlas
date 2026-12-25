//! IsaacAtlas 热更新（资料库原子替换/回滚）与冷更新（清单解析、版本比较、校验与回滚元信息）核心引擎。

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog_store::{load_catalog_from_file, replace_catalog_atomic, validate_candidate_catalog};
use crate::checksum::sha256_hex;
use crate::error::{AtlasError, Result};
use crate::model::Catalog;

/// 当前编译的 IsaacAtlas 应用版本号（与 Cargo.toml 同步）。
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 官方 GitHub 仓库与内置免填链接的 Releases 冷更新检查地址。
pub const DEFAULT_GITHUB_REPO: &str = "94ANTIMe/IssacAtlas";
pub const DEFAULT_GITHUB_RELEASE_API_URL: &str =
    "https://api.github.com/repos/94ANTIMe/IssacAtlas/releases/latest";
pub const DEFAULT_GITHUB_MANIFEST_FALLBACK_URL: &str =
    "https://raw.githubusercontent.com/94ANTIMe/IssacAtlas/main/dist/update_manifest.json";
pub const DEFAULT_GITHUB_RELEASES_PAGE_URL: &str =
    "https://github.com/94ANTIMe/IssacAtlas/releases";

/// 国内 GitCode 镜像源地址（用于双源并发测速自动择优下载）。
pub const DEFAULT_GITCODE_REPO: &str = "ANTIMelody/IssacAtlas";
pub const DEFAULT_GITCODE_MANIFEST_URL: &str =
    "https://gitcode.com/ANTIMelody/IssacAtlas/raw/main/update_manifest.json";
pub const DEFAULT_GITCODE_RELEASES_PAGE_URL: &str =
    "https://gitcode.com/ANTIMelody/IssacAtlas/releases";

/// 标准软件/资料更新清单（兼容自定义静态 `update_manifest.json` 与 GitHub Releases API）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub app_version: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub release_notes: Vec<String>,
    #[serde(default)]
    pub portable_zip_url: Option<String>,
    #[serde(default)]
    pub portable_zip_sha256: Option<String>,
    #[serde(default)]
    pub catalog_url: Option<String>,
    #[serde(default)]
    pub catalog_sha256: Option<String>,
    #[serde(default)]
    pub min_compatible_version: Option<String>,
    #[serde(default)]
    pub mirror_name: Option<String>,
    #[serde(default)]
    pub mirror_latency_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub remote_version: String,
    pub has_app_update: bool,
    pub manifest: UpdateManifest,
}

/// 冷更新回滚快照条目（位于 `%LOCALAPPDATA%\IsaacAtlas\updates\rollback_*`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColdRollbackEntry {
    pub id: String,
    pub dir_path: PathBuf,
    pub from_version: String,
    pub created_at: String,
    pub exe_exists: bool,
}

/// 最近一次冷更新完成后的状态记录（由 `update.ps1 app-apply` 写入，新版重启后读取）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LastColdUpdateStatus {
    pub success: bool,
    pub action: String,
    pub from_version: String,
    pub to_version: String,
    pub timestamp: String,
    pub message: String,
    #[serde(default)]
    pub rollback_dir: Option<String>,
}

/// 比较两个语义化版本字符串（支持 `v0.1.0` / `0.2.1` / `1.0.0-beta.1`）。
pub fn compare_semver(a: &str, b: &str) -> Ordering {
    let parse_nums = |s: &str| -> (Vec<u64>, bool) {
        let trimmed = s.trim().trim_start_matches(['v', 'V']);
        let (core, has_pre) = match trimmed.split_once('-') {
            Some((c, _)) => (c, true),
            None => (trimmed, false),
        };
        let nums: Vec<u64> = core
            .split('.')
            .map(|p| {
                let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
                digits.parse::<u64>().unwrap_or(0)
            })
            .collect();
        (nums, has_pre)
    };

    let (na, pre_a) = parse_nums(a);
    let (nb, pre_b) = parse_nums(b);
    let len = na.len().max(nb.len()).max(3);
    for i in 0..len {
        let va = na.get(i).copied().unwrap_or(0);
        let vb = nb.get(i).copied().unwrap_or(0);
        match va.cmp(&vb) {
            Ordering::Equal => {}
            ord => return ord,
        }
    }
    // 同数字版本下，正式版 > 预发布版
    match (pre_a, pre_b) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

#[derive(Deserialize)]
struct GitHubReleaseAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Deserialize)]
struct GitHubReleasePayload {
    tag_name: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GitHubReleaseAsset>,
}

/// 解析远端更新清单 JSON：同时兼容标准 `UpdateManifest` 与 GitHub Releases API 响应。
pub fn parse_update_manifest_json(raw: &str) -> Result<UpdateManifest> {
    let cleaned = raw.trim().trim_start_matches('\u{feff}');
    if let Ok(m) = serde_json::from_str::<UpdateManifest>(cleaned) {
        if !m.app_version.trim().is_empty() {
            return Ok(m);
        }
    }

    if let Ok(gh) = serde_json::from_str::<GitHubReleasePayload>(cleaned) {
        let mut zip_url = None;
        let mut zip_sha = None;
        let mut cat_url = None;
        let mut cat_sha = None;
        for asset in gh.assets {
            let lower = asset.name.to_ascii_lowercase();
            let digest_hex = asset
                .digest
                .as_deref()
                .map(|d| d.trim_start_matches("sha256:").to_string());
            if lower.ends_with(".zip") && (lower.contains("portable") || lower.contains("win64")) {
                zip_url = Some(asset.browser_download_url);
                zip_sha = digest_hex;
            } else if lower.ends_with(".json") && lower.contains("catalog") {
                cat_url = Some(asset.browser_download_url);
                cat_sha = digest_hex;
            }
        }
        let notes: Vec<String> = gh
            .body
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(12)
            .map(str::to_string)
            .collect();
        return Ok(UpdateManifest {
            app_version: gh.tag_name.trim_start_matches(['v', 'V']).to_string(),
            published_at: gh.published_at,
            release_notes: notes,
            portable_zip_url: zip_url,
            portable_zip_sha256: zip_sha,
            catalog_url: cat_url,
            catalog_sha256: cat_sha,
            min_compatible_version: None,
            mirror_name: Some("GitHub 官方源".into()),
            mirror_latency_ms: None,
        });
    }

    Err(AtlasError::Other(
        "无法解析更新清单：JSON 不符合 IsaacAtlas update_manifest.json 或 GitHub Release 格式".into(),
    ))
}

/// 对比当前版本与远端清单，产出检查结果。
pub fn evaluate_update_check(current_version: &str, manifest: UpdateManifest) -> UpdateCheckResult {
    let has_app_update =
        compare_semver(current_version, &manifest.app_version) == Ordering::Less;
    UpdateCheckResult {
        current_version: current_version.to_string(),
        remote_version: manifest.app_version.clone(),
        has_app_update,
        manifest,
    }
}

/// 校验文件 SHA-256（若提供期望值则严格比对）。
pub fn verify_file_sha256(path: &Path, expected_hex: Option<&str>) -> Result<String> {
    let bytes = fs::read(path).map_err(|e| AtlasError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    let actual = sha256_hex(&bytes);
    if let Some(exp) = expected_hex.map(str::trim).filter(|s| !s.is_empty()) {
        let exp_clean = exp.trim_start_matches("sha256:");
        if !actual.eq_ignore_ascii_case(exp_clean) {
            return Err(AtlasError::Other(format!(
                "文件 SHA-256 校验失败：期望 {exp_clean}，实际 {actual}"
            )));
        }
    }
    Ok(actual)
}

/// 热更新资料库备份文件路径：`updates_dir/catalog_prev.json`。
pub fn catalog_hot_backup_path(updates_dir: &Path) -> PathBuf {
    updates_dir.join("catalog_prev.json")
}

/// 是否存在可热回滚的上一版资料库快照。
pub fn has_catalog_hot_rollback(updates_dir: &Path) -> bool {
    catalog_hot_backup_path(updates_dir).is_file()
}

/// 从本地/下载的候选 JSON 热更新资料库：先校验，再备份旧版，最后原子替换（无需重启）。
pub fn hot_apply_catalog_file(
    candidate_json_path: &Path,
    target_synced_path: &Path,
    updates_dir: &Path,
    current_catalog: Option<&Catalog>,
) -> Result<Catalog> {
    let candidate = load_catalog_from_file(candidate_json_path)?;
    let report = validate_candidate_catalog(current_catalog, &candidate);
    if !report.valid {
        return Err(AtlasError::CatalogValidationFailed {
            reasons: report.errors.join("；"),
        });
    }

    fs::create_dir_all(updates_dir).map_err(|e| AtlasError::Io {
        path: updates_dir.to_path_buf(),
        source: e,
    })?;

    // 备份上一版已同步资料库（若存在），供一键热回滚
    if target_synced_path.is_file() {
        let prev_path = catalog_hot_backup_path(updates_dir);
        let _ = fs::copy(target_synced_path, &prev_path);
    } else if let Some(cur) = current_catalog {
        if let Ok(body) = serde_json::to_string_pretty(cur) {
            let _ = fs::write(catalog_hot_backup_path(updates_dir), body);
        }
    }

    replace_catalog_atomic(target_synced_path, &candidate)?;
    Ok(candidate)
}

/// 一键热回滚至上一版资料库（无需重启）。
pub fn hot_rollback_catalog(
    target_synced_path: &Path,
    updates_dir: &Path,
) -> Result<Catalog> {
    let prev_path = catalog_hot_backup_path(updates_dir);
    if !prev_path.is_file() {
        return Err(AtlasError::Other("未找到可热回滚的上一版资料库快照".into()));
    }
    let prev = load_catalog_from_file(&prev_path)?;
    let report = validate_candidate_catalog(None, &prev);
    if !report.valid {
        return Err(AtlasError::CatalogValidationFailed {
            reasons: report.errors.join("；"),
        });
    }
    replace_catalog_atomic(target_synced_path, &prev)?;
    Ok(prev)
}

/// 读取最近一次冷更新结果状态（若存在）。
pub fn load_last_cold_update_status(updates_dir: &Path) -> Option<LastColdUpdateStatus> {
    let p = updates_dir.join("last_cold_update.json");
    let text = fs::read_to_string(p).ok()?;
    let clean = text.trim_start_matches('\u{feff}');
    serde_json::from_str(clean).ok()
}

/// 扫描冷更新回滚快照目录（按时间倒序）。
pub fn list_cold_rollbacks(updates_dir: &Path) -> Vec<ColdRollbackEntry> {
    let Ok(entries) = fs::read_dir(updates_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let path = e.path();
        if !path.is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("rollback_") {
            continue;
        }
        let meta_path = path.join("rollback_meta.json");
        let (from_version, created_at) = fs::read_to_string(&meta_path)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s.trim_start_matches('\u{feff}')).ok())
            .map(|v| {
                (
                    v.get("from_version")
                        .and_then(|x| x.as_str())
                        .unwrap_or("未知版本")
                        .to_string(),
                    v.get("created_at")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                )
            })
            .unwrap_or_else(|| ("旧版本".into(), name.clone()));
        let exe_exists = path.join("isaac-atlas-desktop.exe").is_file();
        out.push(ColdRollbackEntry {
            id: name,
            dir_path: path,
            from_version,
            created_at,
            exe_exists,
        });
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_store::load_embedded_catalog;

    #[test]
    fn semver_comparison_handles_prefixes_and_prerelease() {
        assert_eq!(compare_semver("0.1.0", "0.2.0"), Ordering::Less);
        assert_eq!(compare_semver("v0.2.0", "0.2.0"), Ordering::Equal);
        assert_eq!(compare_semver("0.10.0", "0.2.9"), Ordering::Greater);
        assert_eq!(compare_semver("1.0.0-beta.1", "1.0.0"), Ordering::Less);
    }

    #[test]
    fn parses_native_and_github_release_manifests() {
        let native = r#"{
            "app_version": "0.2.0",
            "published_at": "2026-12-25",
            "release_notes": ["新增热冷更新机制", "优化图标"],
            "portable_zip_url": "https://example.com/IsaacAtlas-win64-portable.zip",
            "portable_zip_sha256": "abcd1234"
        }"#;
        let m1 = parse_update_manifest_json(native).unwrap();
        assert_eq!(m1.app_version, "0.2.0");
        assert!(evaluate_update_check("0.1.0", m1).has_app_update);

        let gh = r#"{
            "tag_name": "v0.3.1",
            "published_at": "2026-12-26T10:00:00Z",
            "body": "- 改进一\n- 改进二",
            "assets": [
                {
                    "name": "IsaacAtlas-win64-portable.zip",
                    "browser_download_url": "https://github.com/org/repo/releases/download/v0.3.1/IsaacAtlas-win64-portable.zip",
                    "digest": "sha256:deadbeef"
                }
            ]
        }"#;
        let m2 = parse_update_manifest_json(gh).unwrap();
        assert_eq!(m2.app_version, "0.3.1");
        assert_eq!(m2.portable_zip_sha256.as_deref(), Some("deadbeef"));
        assert_eq!(m2.release_notes.len(), 2);
    }

    #[test]
    fn hot_apply_and_hot_rollback_catalog_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let updates_dir = tmp.path().join("updates");
        let synced = tmp.path().join("synced_catalog.json");
        let candidate_file = tmp.path().join("cand.json");

        let old_cat = load_embedded_catalog().unwrap();
        let mut new_cat = old_cat.clone();
        new_cat.meta.data_version = "Rep+ 2027.01 Hotfix".into();
        fs::write(&candidate_file, serde_json::to_string(&new_cat).unwrap()).unwrap();

        let applied =
            hot_apply_catalog_file(&candidate_file, &synced, &updates_dir, Some(&old_cat)).unwrap();
        assert_eq!(applied.meta.data_version, "Rep+ 2027.01 Hotfix");
        assert!(has_catalog_hot_rollback(&updates_dir));

        let rolled = hot_rollback_catalog(&synced, &updates_dir).unwrap();
        assert_eq!(rolled.meta.data_version, old_cat.meta.data_version);
    }
}
