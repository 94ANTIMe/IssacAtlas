//! 《以撒的结合：忏悔+》只读 `log.txt` 局内实时雷达解析器（零 Mod、零注入、100% 联机与成就安全）。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::analyzer::AnalysisReport;
use crate::model::{Catalog, MarkKind};
use crate::run_history::{merge_run_records, parse_lua_run_json, RunRecord};
use crate::save_parser::MarkCompletion;

/// 日志尾部读取上限（256 KB），避免长时间游戏后整文件读取产生卡顿。
pub const LOG_TAIL_MAX_BYTES: u64 = 262_144;

/// 高效读取文件尾部最多 `max_bytes` 字节：文件较大时直接 `SeekFrom::End`，不读取前半段。
fn read_tail_bytes(path: &Path, max_bytes: u64) -> io::Result<Vec<u8>> {
    let mut file = fs::File::open(path)?;
    let len = file.metadata()?.len();
    let to_read = len.min(max_bytes) as usize;
    if len > max_bytes {
        file.seek(SeekFrom::End(-(max_bytes as i64)))?;
    }
    let mut buf = Vec::with_capacity(to_read);
    file.read_to_end(&mut buf)?;
    Ok(buf)
}

/// 局内实时雷达快照状态（由 `log.txt` 只读解析 + 当前存档分析交叉计算得到）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiveRunState {
    pub log_path: Option<PathBuf>,
    pub log_found: bool,
    pub in_run: bool,
    pub game_shut_down: bool,
    pub seed: Option<String>,
    pub player_subtype: Option<u32>,
    pub character_id: Option<u32>,
    pub character_name_zh: Option<String>,
    pub stage_id: Option<u32>,
    pub stage_type: Option<u32>,
    pub floor_name_zh: String,
    pub room_type_id: Option<u32>,
    pub room_type_zh: String,
    pub picked_collectibles: Vec<u32>,
    pub newly_collected_in_run: Vec<u32>,
    pub character_missing_hard_marks: Vec<MarkKind>,
    pub needs_boss_rush: bool,
    pub needs_hush: bool,
    pub run_elapsed_secs: u64,
}

impl LiveRunState {
    /// 距离头目车轮战（20:00）的剩余秒数；超时返回 0。
    pub fn boss_rush_remaining_secs(&self) -> u64 {
        1200u64.saturating_sub(self.run_elapsed_secs)
    }

    /// 距离死寂（30:00）的剩余秒数；超时返回 0。
    pub fn hush_remaining_secs(&self) -> u64 {
        1800u64.saturating_sub(self.run_elapsed_secs)
    }

    pub fn format_mm_ss(secs: u64) -> String {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}

/// 定位本机《忏悔+》`log.txt` 路径（若不存在则回退查找《忏悔》日志）。
pub fn default_isaac_log_path() -> Option<PathBuf> {
    if std::env::var_os("ISAAC_ATLAS_TEST_HOME").is_some(){return None;}
    let docs = dirs::document_dir()?;
    let my_games = docs.join("My Games");
    let rep_plus = my_games
        .join("Binding of Isaac Repentance+")
        .join("log.txt");
    if rep_plus.is_file() {
        return Some(rep_plus);
    }
    let rep = my_games.join("Binding of Isaac Repentance").join("log.txt");
    if rep.is_file() {
        return Some(rep);
    }
    Some(rep_plus)
}

/// 将游戏内部 `PlayerType`（`Subtype` 0..=40）映射至 IsaacAtlas 的 34 名角色 ID（0..=33）。
pub fn map_player_subtype_to_character_id(subtype: u32) -> Option<u32> {
    match subtype {
        0 => Some(0),   // 以撒
        1 => Some(1),   // 抹大拉
        2 => Some(2),   // 该隐
        3 => Some(3),   // 犹大
        4 => Some(4),   // ???
        5 => Some(5),   // 夏娃
        6 => Some(6),   // 参孙
        7 => Some(7),   // 阿撒泻勒
        8 => Some(8),   // 拉撒路
        9 => Some(9),   // 伊甸
        10 => Some(10), // 游魂
        11 => Some(8),  // 拉撒路复活态
        12 => Some(3),  // 黑暗犹大
        13 => Some(11), // 莉莉丝
        14 => Some(12), // 店主
        15 => Some(13), // 亚玻伦
        16 | 17 => Some(14), // 遗骸 / 灵魂
        18 => Some(15), // 伯大尼
        19 | 20 => Some(16), // 雅各和以扫
        21 => Some(17), // 堕化以撒
        22 => Some(18), // 堕化抹大拉
        23 => Some(19), // 堕化该隐
        24 => Some(20), // 堕化犹大
        25 => Some(21), // 堕化???
        26 => Some(22), // 堕化夏娃
        27 => Some(23), // 堕化参孙
        28 => Some(24), // 堕化阿撒泻勒
        29 | 38 => Some(25), // 堕化拉撒路（生/死）
        30 => Some(26), // 堕化伊甸
        31 => Some(27), // 堕化游魂
        32 => Some(28), // 堕化莉莉丝
        33 => Some(29), // 堕化店主
        34 => Some(30), // 堕化亚玻伦
        35 | 40 => Some(31), // 堕化遗骸（骸骨/灵魂）
        36 => Some(32), // 堕化伯大尼
        37 | 39 => Some(33), // 堕化雅各（生/幽灵）
        _ => None,
    }
}

/// 将 `Level::Init m_Stage X, m_StageType Y` 映射为灰机规范中文楼层名。
pub fn floor_name_zh(stage: u32, stage_type: u32) -> String {
    let roman = if stage % 2 == 1 { "I" } else { "II" };
    match stage {
        1 | 2 => match stage_type {
            1 => format!("地窖 {roman}"),
            2 => format!("燃烧地下室 {roman}"),
            4 => format!("下水道 {roman}"),
            5 => format!("浮渣 {roman}"),
            _ => format!("地下室 {roman}"),
        },
        3 | 4 => match stage_type {
            1 => format!("地下墓穴 {roman}"),
            2 => format!("淹水洞穴 {roman}"),
            4 => format!("矿洞 {roman}"),
            5 => format!("灰坑 {roman}"),
            _ => format!("洞穴 {roman}"),
        },
        5 | 6 => match stage_type {
            1 => format!("大墓地 {roman}"),
            2 => format!("阴暗深牢 {roman}"),
            4 => format!("陵墓 {roman}"),
            5 => format!("欣嫩谷 {roman}"),
            _ => format!("深牢 {roman}"),
        },
        7 | 8 => match stage_type {
            1 => format!("血宫 {roman}"),
            2 => format!("伤痕子宫 {roman}"),
            4 | 5 => format!("腐尸 {roman}"),
            _ => format!("子宫 {roman}"),
        },
        9 => "蓝子宫".into(),
        10 => match stage_type {
            1 => "大教堂".into(),
            _ => "阴间".into(),
        },
        11 => match stage_type {
            1 => "宝箱".into(),
            _ => "黑暗房间".into(),
        },
        12 => "虚空".into(),
        13 => "家".into(),
        _ => format!("第 {stage} 层"),
    }
}

/// 将 `Room <type>.<variant>` 中的房间类型编号映射为中文房名。
pub fn room_type_name_zh(room_type: u32) -> &'static str {
    match room_type {
        1 => "普通房",
        2 => "商店",
        3 => "错误房",
        4 => "宝箱房",
        5 => "头目房",
        6 => "小头目房",
        7 => "隐藏房",
        8 => "超级隐藏房",
        9 => "游戏厅",
        10 => "诅咒房",
        11 => "挑战房",
        12 => "图书馆",
        13 => "献祭房",
        14 => "恶魔房",
        15 => "天使房",
        16 => "地道",
        17 => "头目车轮战",
        18 | 19 => "卧室",
        20 => "宝箱储藏室",
        21 => "骰子房",
        22 => "黑市",
        24 => "星象房",
        29 => "超级隐藏红房",
        _ => "特殊房间",
    }
}

/// 解析完整的 `log.txt` 文本并提取最近一局的实时状态。
pub fn parse_isaac_log_text(
    content: &str,
    report: Option<&AnalysisReport>,
    catalog: &Catalog,
) -> LiveRunState {
    let mut state = LiveRunState {
        log_found: true,
        ..Default::default()
    };
    let mut picked_set: HashSet<u32> = HashSet::new();
    let char_name_by_id: HashMap<u32, &str> = catalog
        .characters
        .iter()
        .map(|c| (c.id, c.name_zh.as_str()))
        .collect();
    let catalog_item_by_id: HashMap<u32, &crate::model::ItemDef> =
        catalog.items.iter().map(|it| (it.id, it)).collect();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        if line.contains("Isaac has shut down successfully") {
            state.game_shut_down = true;
            state.in_run = false;
            continue;
        }

        // 新开一局 / 续局：`[INFO] - RNG Start Seed: HHJR 04MM (910132372) [New, 1]`
        if let Some(pos) = line.find("RNG Start Seed:") {
            let rest = line[pos + "RNG Start Seed:".len()..].trim();
            let seed_part = rest.split('(').next().unwrap_or("").trim().to_string();
            state.in_run = true;
            state.game_shut_down = false;
            state.seed = if seed_part.is_empty() {
                None
            } else {
                Some(seed_part)
            };
            state.picked_collectibles.clear();
            state.newly_collected_in_run.clear();
            picked_set.clear();
            state.stage_id = None;
            state.stage_type = None;
            state.floor_name_zh.clear();
            state.room_type_id = None;
            state.room_type_zh.clear();
            continue;
        }

        // 角色初始化：`Initialized player with Variant 0 and Subtype 0`
        if let Some(pos) = line.find("Initialized player with Variant 0 and Subtype ") {
            let rest = &line[pos + "Initialized player with Variant 0 and Subtype ".len()..];
            if let Ok(sub) = rest
                .split_whitespace()
                .next()
                .unwrap_or("")
                .parse::<u32>()
            {
                state.player_subtype = Some(sub);
                state.character_id = map_player_subtype_to_character_id(sub);
                state.character_name_zh = state
                    .character_id
                    .and_then(|cid| char_name_by_id.get(&cid).map(|s| (*s).to_string()));
            }
            continue;
        }

        // 切层：`Level::Init m_Stage 1, m_StageType 0 Seed ...`
        if let Some(pos) = line.find("Level::Init m_Stage ") {
            let rest = &line[pos + "Level::Init m_Stage ".len()..];
            let mut parts = rest.split(',');
            let st_num = parts
                .next()
                .and_then(|s| s.trim().parse::<u32>().ok());
            let st_type = parts.next().and_then(|s| {
                s.trim()
                    .strip_prefix("m_StageType ")
                    .and_then(|v| v.split_whitespace().next())
                    .and_then(|v| v.parse::<u32>().ok())
            });
            if let Some(st) = st_num {
                let ty = st_type.unwrap_or(0);
                state.stage_id = Some(st);
                state.stage_type = Some(ty);
                state.floor_name_zh = floor_name_zh(st, ty);
            }
            continue;
        }

        // 切房：`[INFO] - Room 4.6()`
        if let Some(pos) = line.find("] - Room ") {
            let rest = &line[pos + "] - Room ".len()..];
            if let Some(rt_str) = rest.split('.').next() {
                if let Ok(rt) = rt_str.trim().parse::<u32>() {
                    state.room_type_id = Some(rt);
                    state.room_type_zh = room_type_name_zh(rt).to_string();
                }
            }
            continue;
        }

        // 拾取道具：`Adding collectible 105 (The D6) to player 0`
        if let Some(pos) = line.find("Adding collectible ") {
            let rest = &line[pos + "Adding collectible ".len()..];
            if let Ok(iid) = rest
                .split_whitespace()
                .next()
                .unwrap_or("")
                .parse::<u32>()
            {
                if iid > 0 && picked_set.insert(iid) {
                    state.picked_collectibles.push(iid);
                }
            }
            continue;
        }

        if line.contains("Game Over") || line.contains("Ending ") {
            state.in_run = false;
        }
    }

    // 交叉比对存档分析报告（O(1) 哈希表查找）：识别本局新点亮图鉴 & 当前角色剩余未拿红标
    if let Some(rep) = report {
        let item_collected_by_id: HashMap<u32, bool> =
            rep.items.iter().map(|it| (it.id, it.collected)).collect();
        for &iid in &state.picked_collectibles {
            let uncollected = match item_collected_by_id.get(&iid) {
                Some(&collected) => !collected,
                None => catalog_item_by_id.contains_key(&iid),
            };
            if uncollected {
                state.newly_collected_in_run.push(iid);
            }
        }
        if let Some(cid) = state.character_id {
            if let Some(ch) = rep.characters.iter().find(|c| c.id == cid) {
                for mk in MarkKind::ALL_POST_IT {
                    if ch.marks.get(&mk).copied().unwrap_or(MarkCompletion::NotBeaten)
                        != MarkCompletion::Hard
                    {
                        state.character_missing_hard_marks.push(mk);
                    }
                }
                state.needs_boss_rush = state
                    .character_missing_hard_marks
                    .contains(&MarkKind::BossRush);
                state.needs_hush = state.character_missing_hard_marks.contains(&MarkKind::Hush);
            }
        }
    }

    state
}

/// 从 `log.txt` 文本中提取 Lua Mod 输出的单行战绩记录（`[INFO] - Lua Debug: ISAAC_ATLAS_RUN:{...}`）。
pub fn extract_lua_run_records_from_log(
    log_text: &str,
    catalog: &Catalog,
    analysis: Option<&AnalysisReport>,
) -> Vec<RunRecord> {
    const MARKER: &str = "ISAAC_ATLAS_RUN:";
    let mut out = Vec::new();
    for line in log_text.lines() {
        let Some(pos) = line.find(MARKER) else {
            continue;
        };
        let json_part = line[pos + MARKER.len()..].trim();
        if json_part.is_empty() {
            continue;
        }
        if let Ok(record) = parse_lua_run_json(json_part, catalog, analysis) {
            merge_run_records(&mut out, vec![record]);
        }
    }
    out
}

/// 轻量化日志监听追踪器：仅当 `log.txt` 体积或修改时间变动时重新解析，零多余 IO。
pub struct LiveRadarTracker {
    pub log_path: Option<PathBuf>,
    last_mtime: Option<SystemTime>,
    last_len: Option<u64>,
    last_seed: Option<String>,
    run_started_at: Option<Instant>,
    pub state: LiveRunState,
}

impl LiveRadarTracker {
    pub fn new() -> Self {
        let log_path = default_isaac_log_path();
        Self {
            log_path,
            last_mtime: None,
            last_len: None,
            last_seed: None,
            run_started_at: None,
            state: LiveRunState::default(),
        }
    }

    /// 轮询刷新实时雷达状态；返回 `true` 表示数据有更新需要重绘。
    pub fn poll(
        &mut self,
        game_running: bool,
        report: Option<&AnalysisReport>,
        catalog: &Catalog,
    ) -> bool {
        let mut changed = false;
        if self.log_path.is_none() {
            self.log_path = default_isaac_log_path();
        }
        let Some(path) = self.log_path.clone() else {
            return false;
        };

        let meta = fs::metadata(&path).ok();
        let (mtime, len) = match meta {
            Some(m) => (m.modified().ok(), Some(m.len())),
            None => {
                if self.state.log_found {
                    self.state = LiveRunState {
                        log_path: Some(path),
                        log_found: false,
                        ..Default::default()
                    };
                    return true;
                }
                return false;
            }
        };

        let file_changed = mtime != self.last_mtime || len != self.last_len;
        if file_changed {
            self.last_mtime = mtime;
            self.last_len = len;
            if let Ok(bytes) = read_tail_bytes(&path, LOG_TAIL_MAX_BYTES) {
                let text = String::from_utf8_lossy(&bytes);
                let mut parsed = parse_isaac_log_text(&text, report, catalog);
                parsed.log_path = Some(path);
                if !game_running {
                    parsed.in_run = false;
                }
                if parsed.seed != self.last_seed {
                    self.last_seed = parsed.seed.clone();
                    self.run_started_at = if parsed.in_run {
                        Some(Instant::now())
                    } else {
                        None
                    };
                }
                self.state = parsed;
                changed = true;
            }
        }

        if game_running && self.state.in_run {
            let started = *self.run_started_at.get_or_insert_with(Instant::now);
            let elapsed = started.elapsed().as_secs();
            if elapsed != self.state.run_elapsed_secs {
                self.state.run_elapsed_secs = elapsed;
                changed = true;
            }
        } else if !game_running && self.state.in_run {
            self.state.in_run = false;
            self.run_started_at = None;
            changed = true;
        }

        changed
    }
}

impl Default for LiveRadarTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer::analyze_save;
    use crate::catalog_store::load_embedded_catalog;
    use crate::model::{GameVersion, SaveSource};
    use crate::save_parser::{
        build_synthetic_save, parse_save_bytes, ChecklistLayout, SyntheticSaveSpec,
    };

    #[test]
    fn parses_real_isaac_log_events_and_flags_newly_collected_items() {
        let catalog = load_embedded_catalog().unwrap();
        let spec = SyntheticSaveSpec::default();
        let snap = parse_save_bytes(
            &build_synthetic_save(&spec),
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )
        .unwrap();
        let report = analyze_save(&snap, &catalog, GameVersion::RepentancePlus);

        let sample = r#"
[INFO] - RNG Start Seed: HHJR 04MM (910132372) [New, 1]
[INFO] - Initialized player with Variant 0 and Subtype 31
[INFO] - Level::Init m_Stage 5, m_StageType 4 Seed 2072476321
[INFO] - Room 15.2()
[INFO] - Adding collectible 331 (Godhead) to player 0 (堕化游魂)
[INFO] - Adding collectible 105 (The D6) to player 0 (堕化游魂)
"#;
        let live = parse_isaac_log_text(sample, Some(&report), &catalog);
        assert!(live.in_run);
        assert_eq!(live.seed.as_deref(), Some("HHJR 04MM"));
        assert_eq!(live.character_id, Some(27)); // 堕化游魂
        assert_eq!(live.character_name_zh.as_deref(), Some("堕化游魂"));
        assert_eq!(live.floor_name_zh, "陵墓 I");
        assert_eq!(live.room_type_zh, "天使房");
        assert_eq!(live.picked_collectibles, vec![331, 105]);
        assert!(live.newly_collected_in_run.contains(&331));
        assert_eq!(live.character_missing_hard_marks.len(), 12);
        assert!(live.needs_boss_rush);
        assert!(live.needs_hush);
    }

    #[test]
    fn extracts_lua_run_records_from_log_debug_lines() {
        let catalog = load_embedded_catalog().unwrap();
        let spec = SyntheticSaveSpec::default();
        let snap = parse_save_bytes(
            &build_synthetic_save(&spec),
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )
        .unwrap();
        let report = analyze_save(&snap, &catalog, GameVersion::RepentancePlus);

        let log_sample = r#"
[INFO] - RNG Start Seed: HHJR 04MM (910132372) [New, 1]
[INFO] - Lua Debug: ISAAC_ATLAS_RUN:{"timestamp":1735099000,"seed":"HHJR 04MM","player_type":0,"difficulty":1,"outcome":"victory","ending":"母亲","duration_secs":1620,"items":[{"id":562,"stage":5,"stage_type":4,"elapsed_secs":600}]}
[INFO] - Lua Debug: ISAAC_ATLAS_RUN:not_valid_json
[INFO] - Lua Debug: ISAAC_ATLAS_RUN:{"timestamp":1735099000,"seed":"HHJR 04MM","player_type":0,"difficulty":1,"outcome":"victory","ending":"母亲","duration_secs":1620,"items":[{"id":562}]}
"#;
        let runs = extract_lua_run_records_from_log(log_sample, &catalog, Some(&report));
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].character_name_zh, "以撒");
        assert_eq!(runs[0].items.len(), 1);
        assert_eq!(runs[0].items[0].id, 562);
        assert!(runs[0].items[0].first_time_collected);
        assert_eq!(runs[0].items[0].floor_name, "陵墓 I");
    }

    #[test]
    fn read_tail_bytes_seeks_end_for_large_log_files() {
        let tmp = tempfile::tempdir().unwrap();
        let log_path = tmp.path().join("log.txt");
        let mut big = vec![b'A'; (LOG_TAIL_MAX_BYTES as usize) + 50_000];
        let sentinel = b"\n[INFO] - RNG Start Seed: TAIL 9999 (1) [New, 1]\n";
        big.extend_from_slice(sentinel);
        fs::write(&log_path, &big).unwrap();

        let tail = read_tail_bytes(&log_path, LOG_TAIL_MAX_BYTES).unwrap();
        assert_eq!(tail.len(), LOG_TAIL_MAX_BYTES as usize);
        assert!(String::from_utf8_lossy(&tail).contains("TAIL 9999"));
    }
}
