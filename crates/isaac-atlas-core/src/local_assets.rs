use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AtlasError, Result};
use crate::model::Catalog;

/// 从本地游戏 `items.xml` / `items_metadata.xml` 读取出的交叉核验记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalItemXmlEntry {
    pub id: u32,
    pub name: String,
    pub quality: Option<u8>,
    pub gfx: Option<String>,
}

/// 缺失图标补全清单项。
///
/// 隐私约束：严格按“全库资源缺口”生成，与任何玩家存档进度完全无关！
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissingIconEntry {
    pub item_id: u32,
    pub name_zh: String,
    pub icon_filename: Option<String>,
    pub huiji_page: Option<String>,
}

/// 缺失图占位显示信息（本机缺图时展示名称与编号）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IconPlaceholder {
    pub item_id: u32,
    pub label: String,
    pub short_code: String,
}

impl IconPlaceholder {
    pub fn for_item(item_id: u32, name_zh: &str) -> Self {
        Self {
            item_id,
            label: format!("{name_zh} (C{item_id})"),
            short_code: format!("C{item_id}"),
        }
    }
}

/// 解析本机游戏目录中的 `items_metadata.xml`（读取道具 `id` 与 `quality`）用于交叉验证。
pub fn parse_items_metadata_xml(path: &Path) -> Result<BTreeMap<u32, LocalItemXmlEntry>> {
    let text = fs::read_to_string(path).map_err(|e| AtlasError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    parse_items_metadata_xml_str(&text, path)
}

pub fn parse_items_metadata_xml_str(
    xml: &str,
    path_for_error: &Path,
) -> Result<BTreeMap<u32, LocalItemXmlEntry>> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| AtlasError::XmlParse {
        path: path_for_error.to_path_buf(),
        message: e.to_string(),
    })?;
    let mut out = BTreeMap::new();
    for node in doc.descendants().filter(|n| n.has_tag_name("item")) {
        let Some(id_str) = node.attribute("id") else {
            continue;
        };
        let Ok(id) = id_str.parse::<u32>() else {
            continue;
        };
        let name = node.attribute("name").unwrap_or("").to_string();
        let quality = node.attribute("quality").and_then(|q| q.parse::<u8>().ok());
        let gfx = node.attribute("gfx").map(|g| g.to_string());
        out.insert(
            id,
            LocalItemXmlEntry {
                id,
                name,
                quality,
                gfx,
            },
        );
    }
    Ok(out)
}

/// 解析本机游戏图标路径（优先本机游戏目录 `resources-dlc3/gfx/items` 与 `resources/gfx/items`，再查本地缓存目录）。
pub fn resolve_local_icon(
    icon_filename: &str,
    game_dir: Option<&Path>,
    cache_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(g) = game_dir {
        let candidates = [
            g.join("resources-dlc3")
                .join("gfx")
                .join("items")
                .join(icon_filename),
            g.join("resources")
                .join("gfx")
                .join("items")
                .join(icon_filename),
        ];
        if let Some(p) = candidates.into_iter().find(|p| p.is_file()) {
            return Some(p);
        }
    }
    if let Some(c) = cache_dir {
        let stem = Path::new(icon_filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(icon_filename);
        let candidates = [
            c.join(icon_filename),
            c.join(format!("{stem}.png")),
            c.join(format!("{stem}.webp")),
        ];
        if let Some(p) = candidates.into_iter().find(|p| p.is_file()) {
            return Some(p);
        }
    }
    None
}

/// 解析指定道具的本机或缓存图标路径（在 `resolve_local_icon` 基础上额外支持缓存目录 `<item_id>.png` / `<item_id>.webp`）。
pub fn resolve_local_icon_for_item(
    item_id: u32,
    icon_filename: Option<&str>,
    game_dir: Option<&Path>,
    cache_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(fname) = icon_filename {
        if let Some(p) = resolve_local_icon(fname, game_dir, cache_dir) {
            return Some(p);
        }
    }
    if let Some(c) = cache_dir {
        let candidates = [
            c.join(format!("{item_id}.png")),
            c.join(format!("{item_id}.webp")),
        ];
        if let Some(p) = candidates.into_iter().find(|p| p.is_file()) {
            return Some(p);
        }
    }
    None
}

/// 生成全库缺失图标清单（严禁接收存档对象作为参数，确保请求与存档进度完全无关）。
pub fn compute_full_catalog_icon_gap(
    catalog: &Catalog,
    game_dir: Option<&Path>,
    cache_dir: Option<&Path>,
) -> Vec<MissingIconEntry> {
    let mut missing = Vec::new();
    for item in &catalog.items {
        let found = resolve_local_icon_for_item(
            item.id,
            item.icon_filename.as_deref(),
            game_dir,
            cache_dir,
        )
        .is_some();
        if !found {
            missing.push(MissingIconEntry {
                item_id: item.id,
                name_zh: item.name_zh.clone(),
                icon_filename: item.icon_filename.clone(),
                huiji_page: item.huiji_page.clone(),
            });
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_store::load_embedded_catalog;

    #[test]
    fn parses_items_metadata_xml_correctly() {
        let xml = r#"<items>
            <item id="562" quality="4" name="Rock Bottom" />
            <item id="689" quality="4" name="Glitched Crown" />
        </items>"#;
        let parsed = parse_items_metadata_xml_str(xml, Path::new("items_metadata.xml")).unwrap();
        assert_eq!(parsed.get(&562).and_then(|e| e.quality), Some(4));
        assert_eq!(parsed.get(&689).and_then(|e| e.quality), Some(4));
    }

    #[test]
    fn icon_gap_resolves_local_first_then_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("game");
        let cache = tmp.path().join("cache");
        fs::create_dir_all(game.join("resources-dlc3/gfx/items")).unwrap();
        fs::create_dir_all(&cache).unwrap();
        fs::write(
            game.join("resources-dlc3/gfx/items/collectibles_562_rockbottom.png"),
            b"png",
        )
        .unwrap();
        fs::write(cache.join("collectibles_689_glitchedcrown.webp"), b"webp").unwrap();

        let catalog = load_embedded_catalog().unwrap();
        let gap = compute_full_catalog_icon_gap(&catalog, Some(&game), Some(&cache));
        assert!(!gap.iter().any(|m| m.item_id == 562));
        assert!(!gap.iter().any(|m| m.item_id == 689));
        assert!(gap.iter().any(|m| m.item_id == 105));
    }

    #[test]
    fn icon_gap_recognizes_item_id_png_in_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("cache");
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("105.png"), b"png").unwrap();

        let catalog = load_embedded_catalog().unwrap();
        let gap = compute_full_catalog_icon_gap(&catalog, None, Some(&cache));
        assert!(!gap.iter().any(|m| m.item_id == 105));
    }
}
