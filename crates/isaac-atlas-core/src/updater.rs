use std::collections::BTreeMap;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::model::{GameVersion, ItemDef};

/// MediaWiki API `action=query` 响应子集（用于从灰机 Wiki 批量拉取页面内容）。
#[derive(Debug, Clone, Deserialize)]
pub struct MediaWikiQueryResponse {
    pub query: Option<MediaWikiQueryBody>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaWikiQueryBody {
    pub pages: Option<BTreeMap<String, MediaWikiPage>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaWikiPage {
    pub title: String,
    pub revisions: Option<Vec<MediaWikiRevision>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaWikiRevision {
    #[serde(rename = "*")]
    pub content_legacy: Option<String>,
    pub slots: Option<MediaWikiSlots>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaWikiSlots {
    pub main: Option<MediaWikiSlotMain>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaWikiSlotMain {
    #[serde(alias = "*")]
    pub content: Option<String>,
}

/// 从 REPENTOGON `enums/Achievement.html` 解析出的成就枚举项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepentogonAchievementEnum {
    pub id: u32,
    pub symbol: String,
}

/// 解析 REPENTOGON 成就枚举文本（纯函数，离线可测）。
pub fn parse_repentogon_achievements_html(html: &str) -> Vec<RepentogonAchievementEnum> {
    // 匹配类似 `DEAD_GOD = 637` 或 `<td>637</td><td>DEAD_GOD</td>`
    let re_assign = Regex::new(r"\b([A-Z][A-Z0-9_]{2,})\s*=\s*(\d{1,3})\b").unwrap();
    let re_td = Regex::new(
        r"(?s)<(?i:td)[^>]*>\s*(\d{1,3})\s*</(?i:td)>\s*<(?i:td)[^>]*>\s*(?:<[^>]+>\s*)*([A-Z][A-Z0-9_]{2,})(?:\s*</[^>]+>)*\s*</(?i:td)>",
    )
    .unwrap();
    let mut seen = BTreeMap::new();
    for cap in re_assign.captures_iter(html) {
        if let Ok(id) = cap[2].parse::<u32>() {
            if (1..=700).contains(&id) {
                seen.entry(id).or_insert_with(|| cap[1].to_string());
            }
        }
    }
    for cap in re_td.captures_iter(html) {
        if let Ok(id) = cap[1].parse::<u32>() {
            if (1..=700).contains(&id) {
                seen.entry(id).or_insert_with(|| cap[2].to_string());
            }
        }
    }
    seen.into_iter()
        .map(|(id, symbol)| RepentogonAchievementEnum { id, symbol })
        .collect()
}

/// 提取 MediaWiki API 返回的 wikitext。
pub fn extract_wikitext(resp: &MediaWikiQueryResponse) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(pages) = resp.query.as_ref().and_then(|q| q.pages.as_ref()) {
        for page in pages.values() {
            let text = page
                .revisions
                .as_ref()
                .and_then(|r| r.first())
                .and_then(|rev| {
                    rev.slots
                        .as_ref()
                        .and_then(|s| s.main.as_ref())
                        .and_then(|m| m.content.clone())
                        .or_else(|| rev.content_legacy.clone())
                });
            if let Some(content) = text {
                out.insert(page.title.clone(), content);
            }
        }
    }
    out
}

/// 将本地游戏 `items_metadata.xml` 的品质交叉核验并合并到道具列表中，发现冲突则记录说明。
pub fn cross_check_quality_with_local_xml(
    items: &mut [ItemDef],
    xml_qualities: &BTreeMap<u32, u8>,
    version: GameVersion,
) -> Vec<String> {
    let mut diffs = Vec::new();
    for item in items.iter_mut() {
        let Some(&local_q) = xml_qualities.get(&item.id) else {
            continue;
        };
        let current = item.quality_for(version);
        if current != Some(local_q) {
            diffs.push(format!(
                "道具 C{} {} 品质差异：资料库={:?}，本地XML={local_q}（版本 {:?}）",
                item.id, item.name_zh, current, version
            ));
        }
    }
    diffs
}

/// 灰机 Wiki 公开数据接口常量。
pub const HUIJI_API_ENDPOINT: &str = "https://isaac.huijiwiki.com/api.php";
pub const HUIJI_ITEMS_PAGE: &str = "https://isaac.huijiwiki.com/wiki/道具";
pub const HUIJI_MARKS_TABLE_PAGE: &str = "https://isaac.huijiwiki.com/wiki/人物/通关标记对应成就表";
pub const HUIJI_COPYRIGHT_PAGE: &str = "https://isaac.huijiwiki.com/wiki/Project:著作权声明和分享协议";
pub const REPENTOGON_ACHIEVEMENT_PAGE: &str = "https://repentogon.com/enums/Achievement.html";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_repentogon_achievement_enum_snippet() {
        let snippet = r#"
            DEAD_GOD = 637
            PLAYED_ONLINE = 638
            WON_ONLINE = 639
            WON_ONLINE_DAILY = 640
        "#;
        let parsed = parse_repentogon_achievements_html(snippet);
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0].id, 637);
        assert_eq!(parsed[0].symbol, "DEAD_GOD");
        assert_eq!(parsed[3].id, 640);
    }

    #[test]
    fn extracts_mediawiki_slots_wikitext() {
        let raw = r#"{
            "query": {
                "pages": {
                    "1": {
                        "title": "C562",
                        "revisions": [{
                            "slots": { "main": { "content": "{{道具|编号=562|成就=433}}" } }
                        }]
                    }
                }
            }
        }"#;
        let parsed: MediaWikiQueryResponse = serde_json::from_str(raw).unwrap();
        let texts = extract_wikitext(&parsed);
        assert!(texts["C562"].contains("562"));
    }

    #[test]
    fn extracts_mediawiki_slots_formatversion1_wikitext() {
        let raw = r#"{
            "query": {
                "pages": {
                    "2": {
                        "title": "C689",
                        "revisions": [{
                            "slots": { "main": { "*": "{{道具|编号=689|成就=463}}" } }
                        }]
                    }
                }
            }
        }"#;
        let parsed: MediaWikiQueryResponse = serde_json::from_str(raw).unwrap();
        let texts = extract_wikitext(&parsed);
        assert!(texts["C689"].contains("689"));
    }

    #[test]
    fn parses_repentogon_achievement_html_table_rows() {
        let html = r#"
            <table>
                <tr>
                    <td>637</td>
                    <td>DEAD_GOD</td>
                </tr>
                <tr><td> 638 </td>
                    <td><code>PLAYED_ONLINE</code></td></tr>
                <tr><td>999</td><td>OUT_OF_RANGE</td></tr>
                <tr><td>12</td><td>123_INVALID_LEADING_DIGIT</td></tr>
            </table>
        "#;
        let parsed = parse_repentogon_achievements_html(html);
        assert_eq!(
            parsed,
            vec![
                RepentogonAchievementEnum {
                    id: 637,
                    symbol: "DEAD_GOD".into(),
                },
                RepentogonAchievementEnum {
                    id: 638,
                    symbol: "PLAYED_ONLINE".into(),
                },
            ]
        );
    }
}
