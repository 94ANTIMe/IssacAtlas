//! 单局历史战绩档案（Run History）数据模型、Lua Mod / `log.txt` 解析与原子持久化存储。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::analyzer::AnalysisReport;
use crate::log_radar::{floor_name_zh, map_player_subtype_to_character_id, room_type_name_zh};
use crate::model::{Catalog, GameVersion, ItemDef, MarkKind, UnlockableCategory};
use crate::save_editor::civil_from_days;

/// 历史战绩上限（超出时自动按时间倒序保留最新 500 局）。
pub const MAX_RUN_HISTORY_RECORDS: usize = 500;

/// 单局结局类型。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunOutcome {
    Victory {
        #[serde(default)]
        ending: String,
    },
    Defeat {
        #[serde(default)]
        killed_by: String,
    },
    Reset,
}

impl Default for RunOutcome {
    fn default() -> Self {
        Self::Reset
    }
}

impl RunOutcome {
    pub fn is_victory(&self) -> bool {
        matches!(self, Self::Victory { .. })
    }

    pub fn is_defeat(&self) -> bool {
        matches!(self, Self::Defeat { .. })
    }

    pub fn is_reset(&self) -> bool {
        matches!(self, Self::Reset)
    }

    pub fn display_zh(&self) -> String {
        match self {
            Self::Victory { ending } if !ending.trim().is_empty() => format!("胜利（{ending}）"),
            Self::Victory { .. } => "胜利".to_string(),
            Self::Defeat { killed_by } if !killed_by.trim().is_empty() => {
                format!("阵亡（击杀者：{killed_by}）")
            }
            Self::Defeat { .. } => "阵亡".to_string(),
            Self::Reset => "重开".to_string(),
        }
    }
}

/// 单局结束时的面板与资源快照。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunStatsSnapshot {
    pub speed: f32,
    pub tears: f32,
    pub damage: f32,
    pub range: f32,
    pub shot_speed: f32,
    pub luck: f32,
    pub devil_chance: f32,
    pub angel_chance: f32,
    pub red_hearts: u8,
    pub max_red_hearts: u8,
    pub soul_hearts: u8,
    pub black_hearts: u8,
    pub bone_hearts: u8,
    pub rotten_hearts: u8,
    pub coins: u16,
    pub bombs: u16,
    pub keys: u16,
    pub planetarium_chance: Option<f32>,
}

/// 双人/副角色（如雅各与以扫中的以扫、堕化遗骸的灵魂）结束面板快照。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunPlayerSnapshot {
    pub player_index: u8,
    pub player_type: u32,
    pub name_zh: String,
    pub stats: RunStatsSnapshot,
}

/// 单局内拾取的道具记录。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunItemEntry {
    pub id: u32,
    pub name_zh: String,
    pub name_en: String,
    pub quality: Option<u8>,
    pub floor_name: String,
    pub elapsed_secs: u32,
    pub first_time_collected: bool,
    pub is_active: bool,
    pub owner_index: u8,
    pub owner_name_zh: String,
    pub room_type: u8,
    pub room_name_zh: String,
}

/// 单局内持有的饰品记录。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunTrinketEntry {
    pub id: u32,
    pub name_zh: String,
    pub golden: bool,
    pub owner_index: u8,
    pub owner_name_zh: String,
}

/// 单层内击杀的头目记录。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunBossKill {
    pub boss_id: u32,
    pub variant: u32,
    pub name_zh: String,
    pub killed_secs: u32,
    pub is_major_mark: bool,
}

/// 单局经过的楼层记录。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunFloorVisit {
    pub stage: u8,
    pub stage_type: u8,
    pub floor_name_zh: String,
    pub curse_zh: String,
    pub entered_secs: u32,
    pub bosses: Vec<RunBossKill>,
    pub visited_rooms: Vec<u8>,
    pub devil_spawned: bool,
    pub devil_visited: bool,
    pub angel_spawned: bool,
    pub angel_visited: bool,
}

/// 单局完整战绩记录。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunRecord {
    pub run_id: String,
    pub recorded_at_unix: u64,
    pub recorded_at_text: String,
    pub source: String,
    pub seed: String,
    pub character_id: u8,
    pub character_name_zh: String,
    pub difficulty_zh: String,
    pub outcome: RunOutcome,
    pub duration_secs: u32,
    pub is_short_reset: bool,
    pub stats: RunStatsSnapshot,
    pub secondary_players: Vec<RunPlayerSnapshot>,
    pub items: Vec<RunItemEntry>,
    pub trinkets: Vec<RunTrinketEntry>,
    pub pockets: Vec<String>,
    pub floors: Vec<RunFloorVisit>,
    pub total_bosses_killed: u32,
    pub first_time_items_count: u32,
    pub notes: String,
}

/// 历史战绩汇总指标。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RunHistorySummary {
    pub total_runs: usize,
    pub wins: usize,
    pub defeats: usize,
    pub resets: usize,
    pub win_rate: f32,
    pub avg_duration_secs: u32,
    pub best_streak: u32,
    pub total_first_time_items: u32,
}

/// 战绩持久化存储包装器。
#[derive(Debug, Clone)]
pub struct RunHistoryStore {
    path: PathBuf,
}

impl RunHistoryStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Vec<RunRecord> {
        load_run_history(&self.path)
    }

    pub fn save(&self, runs: &[RunRecord]) -> io::Result<()> {
        save_run_history(&self.path, runs)
    }

    pub fn merge_and_save(&self, incoming: Vec<RunRecord>) -> io::Result<(usize, Vec<RunRecord>)> {
        let mut existing = self.load();
        let added = merge_run_records(&mut existing, incoming);
        if added > 0 || !self.path.exists() {
            self.save(&existing)?;
        }
        Ok((added, existing))
    }
}

/// 将 Unix 秒时间戳格式化为本地（UTC+8）`YYYY-MM-DD HH:MM`。
pub fn format_unix_yyyy_mm_dd_hh_mm(unix_secs: u64) -> String {
    let local_secs = unix_secs.saturating_add(8 * 3600);
    let days = local_secs / 86_400;
    let rem = local_secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{min:02}")
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// 将难度整数（0..=3）映射为灰机规范中文名。
pub fn difficulty_name_zh(difficulty: u8) -> &'static str {
    match difficulty {
        0 => "普通",
        1 => "困难",
        2 => "贪婪",
        3 => "困难贪婪",
        _ => "普通",
    }
}

/// 将诅咒位掩码（`LevelCurse`）映射为灰机规范中文名（多诅咒以 ` / ` 连接）。
pub fn curse_mask_to_zh(mask: u32) -> String {
    if mask == 0 {
        return String::new();
    }
    let flags: [(u32, &str); 8] = [
        (1 << 0, "黑暗诅咒"),
        (1 << 1, "迷宫诅咒"),
        (1 << 2, "迷失诅咒"),
        (1 << 3, "未知诅咒"),
        (1 << 4, "诅咒之咒"),
        (1 << 5, "迷惘诅咒"),
        (1 << 6, "致盲诅咒"),
        (1 << 7, "巨人诅咒"),
    ];
    let names: Vec<&str> = flags
        .iter()
        .filter_map(|(bit, name)| if mask & bit != 0 { Some(*name) } else { None })
        .collect();
    names.join(" / ")
}

/// 判断给定 `(entity_type, variant)` 是否属于重要通关标记头目。
pub fn is_major_mark_boss(entity_type: u32, variant: u32) -> bool {
    match entity_type {
        78 => true,          // 妈妈的心脏 / 它还活着！
        84 => true,          // 撒但
        102 => true,         // 以撒 / ???
        273 => true,         // 羔羊
        274 | 275 => true,   // 超级撒但
        406 => true,         // 超级贪婪 / 超级贪婪者
        407 => true,         // 死寂
        412 => true,         // 精神错乱
        912 => true,         // 母亲
        950 => true,         // 教条
        951 => variant == 0, // 祸兽本体（10/20/30/40 为究极天启四骑士）
        _ => false,
    }
}

/// 将主要通关标记头目实体 `(boss_id, variant)` 映射为对应的 [`MarkKind`]，
/// 供战绩列表与 PNG 复盘卡片渲染真实头目图标。
pub fn boss_mark_kind_from_entity(boss_id: u32, variant: u32) -> Option<MarkKind> {
    match (boss_id, variant) {
        (78, 0 | 1) => Some(MarkKind::MomsHeart),    // 妈妈的心脏 / 它还活着！
        (102, 0) => Some(MarkKind::Isaac),           // 以撒
        (102, 1) => Some(MarkKind::BlueBaby),        // ???
        (84, 0) => Some(MarkKind::Satan),            // 撒但
        (273, 0) => Some(MarkKind::Lamb),            // 羔羊
        (274 | 275, 0) => Some(MarkKind::MegaSatan), // 超级撒但（一/二阶段）
        (406, 0 | 1) => Some(MarkKind::Greedier),    // 超级贪婪 / 超级贪婪者
        (407, 0) => Some(MarkKind::Hush),            // 死寂
        (412, 0) => Some(MarkKind::Delirium),        // 精神错乱
        (912, 0) => Some(MarkKind::Mother),          // 母亲
        (951, 0) => Some(MarkKind::Beast),           // 祸兽本体
        _ => None,
    }
}

/// 将头目实体 `(entity_type, variant)` 映射为灰机 Wiki 规范中文名称。
pub fn boss_name_zh(entity_type: u32, variant: u32) -> &'static str {
    match (entity_type, variant) {
        // 剧情与主要标记头目
        (45, _) => "妈妈",
        (78, 0) => "妈妈的心脏",
        (78, 1) => "它还活着！",
        (78, _) => "妈妈的心脏",
        (84, _) => "撒但",
        (102, 0) => "以撒",
        (102, 1) => "???",
        (102, _) => "以撒",
        (273, _) => "羔羊",
        (274, _) => "超级撒但",
        (275, _) => "超级撒但（二阶段）",
        (406, 1) => "超级贪婪者",
        (406, _) => "超级贪婪",
        (407, _) => "死寂",
        (412, _) => "精神错乱",
        (912, _) => "母亲",
        (950, _) => "教条",
        (951, 0) => "祸兽",
        (951, 10) => "究极饥荒",
        (951, 20) => "究极瘟疫",
        (951, 30) => "究极战争",
        (951, 40) => "究极死亡",
        (951, _) => "祸兽",

        // 天使与特殊头目
        (271, 1) => "堕落乌列尔",
        (271, _) => "乌列尔",
        (272, 1) => "堕落加百列",
        (272, _) => "加百列",
        (81, 1) => "坎卜斯",
        (81, _) => "堕落者",

        // 常见楼层与天启头目
        (19, 1) => "空洞虫",
        (19, 2) => "顽石双子",
        (19, 3) => "贝壳",
        (19, _) => "拉里小弟",
        (20, _) => "萌死戳",
        (28, 1) => "C.H.A.D.",
        (28, 2) => "腐肉女王",
        (28, _) => "胖蛆",
        (36, _) => "戈迪",
        (43, 1) => "基什",
        (43, _) => "萌死戳二世",
        (50, 1) => "超级贪婪（小头目）",
        (50, _) => "小贪婪",
        (62, 1) => "天谴虫",
        (62, 2) => "脆弱者",
        (62, 3) => "苦艾",
        (62, _) => "针虫",
        (63, _) => "饥荒",
        (64, _) => "瘟疫",
        (65, 1) => "征服",
        (65, _) => "战争",
        (66, _) => "死亡",
        (67, 1) => "外皮",
        (67, _) => "苍蝇公爵",
        (68, 1) => "肿胀者",
        (68, _) => "窥视者",
        (69, 1) => "洛基二世",
        (69, _) => "洛基",
        (71, 1) => "畸胎瘤",
        (71, _) => "拳头",
        (74, _) => "爆破囊肿",
        (79, 1) => "史蒂文",
        (79, 2) => "凋零者",
        (79, _) => "双子",
        (82, _) => "无头骑士",
        (97, _) => "蒙面恶魔",
        (99, _) => "小戈迪",
        (100, 1) => "恶臭寡妇",
        (100, _) => "寡妇",
        (101, 1) => "三蛛",
        (101, _) => "长腿老爹",
        (237, 2) => "小戈林",
        (237, _) => "戈林",
        (260, _) => "鬼火",
        (261, 1) => "丹格尔",
        (261, _) => "丁格尔",
        (262, _) => "百万魔",
        (263, _) => "门",
        (264, _) => "超级胖子",
        (265, _) => "牢笼",
        (266, _) => "妈妈戈迪",
        (267, _) => "黑暗者",
        (268, _) => "敌手",
        (269, 1) => "骨堆",
        (269, _) => "息肉",
        (270, _) => "弗雷德先生",
        (401, _) => "沾污者",
        (402, _) => "布朗尼",
        (403, _) => "弃儿",
        (404, _) => "小角",
        (405, _) => "抹布人",
        (409, _) => "抹布巨魔",
        (410, _) => "姐妹肉瘤",
        (411, _) => "大角",
        (413, _) => "族母",

        // 忏悔 / 忏悔+ 新增楼层头目
        (900, _) => "收割蛛",
        (901, _) => "小水泡",
        (902, _) => "唤雨师",
        (903, _) => "面容",
        (904, _) => "塞壬",
        (905, _) => "异端者",
        (906, _) => "霍恩费尔",
        (907, _) => "大基甸",
        (908, _) => "小梅子",
        (909, _) => "天谴",
        (910, _) => "奇美拉",
        (911, _) => "腐肠",
        (913, _) => "冥冥",
        (914, _) => "阻塞",
        (915, _) => "焦炭",
        (916, _) => "大乞丐",
        (917, _) => "造口",
        (918, _) => "便便虫",
        (920, _) => "魔爪",
        _ => "未知头目",
    }
}

// ============================================================================
// Lua Mod JSON 摄取与数据富化（兼容 save*.dat 与 log.txt 单行 payload）
// ============================================================================

/// 兼容 Lua 序列化空表为 `{}`（而非 `[]`）的通用数组反序列化器。
fn deserialize_lua_vec<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let val = Value::deserialize(deserializer)?;
    match val {
        Value::Null => Ok(Vec::new()),
        Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                if let Ok(parsed) = serde_json::from_value::<T>(item) {
                    out.push(parsed);
                }
            }
            Ok(out)
        }
        Value::Object(map) => {
            if map.is_empty() {
                Ok(Vec::new())
            } else {
                // 兼容 Lua 稀疏数字键表（如 {"1": ..., "2": ...}）
                let mut pairs: Vec<(usize, Value)> = map
                    .into_iter()
                    .filter_map(|(k, v)| k.parse::<usize>().ok().map(|idx| (idx, v)))
                    .collect();
                pairs.sort_by_key(|(idx, _)| *idx);
                let mut out = Vec::with_capacity(pairs.len());
                for (_, item) in pairs {
                    if let Ok(parsed) = serde_json::from_value::<T>(item) {
                        out.push(parsed);
                    }
                }
                Ok(out)
            }
        }
        _ => Ok(Vec::new()),
    }
}

fn is_phantom_empty_run(r: &RunRecord) -> bool {
    r.run_id == "mod__0_0_0_0_0"
        || (r.seed.trim().is_empty()
            && r.duration_secs == 0
            && r.items.is_empty()
            && r.floors.is_empty())
}

#[derive(Debug, Deserialize)]
struct RawLuaSaveFile {
    #[serde(default)]
    #[allow(dead_code)]
    version: u32,
    #[serde(default, deserialize_with = "deserialize_lua_vec")]
    runs: Vec<RawLuaRun>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawLuaRun {
    run_id: Option<String>,
    #[serde(alias = "timestamp", alias = "recorded_at", alias = "ended_at")]
    recorded_at_unix: Option<u64>,
    recorded_at_text: Option<String>,
    source: Option<String>,
    seed: String,
    #[serde(alias = "player_subtype", alias = "subtype")]
    player_type: Option<u32>,
    character_id: Option<u32>,
    #[serde(alias = "character_name")]
    character_name_zh: Option<String>,
    difficulty: Option<Value>,
    difficulty_zh: Option<String>,
    outcome: Option<Value>,
    ending: Option<String>,
    killed_by: Option<String>,
    killed_by_type: Option<u32>,
    killed_by_variant: Option<u32>,
    #[serde(alias = "duration", alias = "elapsed_secs")]
    duration_secs: Option<u32>,
    duration_frames: Option<u32>,
    frame_count: Option<u64>,
    stats: Option<RunStatsSnapshot>,
    #[serde(default, deserialize_with = "deserialize_lua_vec")]
    secondary_players: Vec<RawLuaSecondaryPlayer>,
    #[serde(default, deserialize_with = "deserialize_lua_vec")]
    items: Vec<RawLuaItemInput>,
    #[serde(default, deserialize_with = "deserialize_lua_vec")]
    trinkets: Vec<RawLuaTrinketInput>,
    #[serde(default, alias = "cards", alias = "pills", deserialize_with = "deserialize_lua_vec")]
    pockets: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_lua_vec")]
    floors: Vec<RawLuaFloor>,
    #[serde(default, deserialize_with = "deserialize_lua_vec")]
    bosses: Vec<RawLuaBoss>,
    notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawLuaItemInput {
    Id(u32),
    Obj(RawLuaItem),
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawLuaSecondaryPlayer {
    player_index: u8,
    player_type: u32,
    #[serde(alias = "name", alias = "name_zh")]
    name_zh: Option<String>,
    stats: Option<RunStatsSnapshot>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawLuaItem {
    #[serde(alias = "item_id", alias = "collectible_id")]
    id: u32,
    name_zh: Option<String>,
    name_en: Option<String>,
    quality: Option<u8>,
    #[serde(alias = "floor")]
    floor_name: Option<String>,
    stage: Option<u32>,
    stage_type: Option<u32>,
    #[serde(alias = "time", alias = "secs")]
    elapsed_secs: u32,
    #[serde(alias = "first_time", alias = "is_new")]
    first_time_collected: Option<bool>,
    #[serde(alias = "active")]
    is_active: Option<bool>,
    owner_index: Option<u8>,
    owner_player_type: Option<u32>,
    owner_name_zh: Option<String>,
    room_type: Option<u8>,
    room_name_zh: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawLuaTrinketInput {
    Id(u32),
    Obj(RawLuaTrinket),
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawLuaTrinket {
    #[serde(alias = "trinket_id")]
    id: u32,
    #[serde(alias = "name")]
    name_zh: Option<String>,
    golden: Option<bool>,
    owner_index: Option<u8>,
    owner_player_type: Option<u32>,
    owner_name_zh: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawLuaFloor {
    stage: u8,
    stage_type: u8,
    #[serde(alias = "name", alias = "floor_name")]
    floor_name_zh: Option<String>,
    #[serde(alias = "curse", alias = "curses")]
    curse_mask: Option<u32>,
    curse_zh: Option<String>,
    #[serde(alias = "time", alias = "elapsed_secs")]
    entered_secs: u32,
    #[serde(default, deserialize_with = "deserialize_lua_vec")]
    bosses: Vec<RawLuaBoss>,
    #[serde(default, alias = "rooms", deserialize_with = "deserialize_lua_vec")]
    visited_rooms: Vec<u8>,
    #[serde(default)]
    devil_spawned: bool,
    #[serde(default)]
    devil_visited: bool,
    #[serde(default)]
    angel_spawned: bool,
    #[serde(default)]
    angel_visited: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawLuaBoss {
    #[serde(alias = "type", alias = "entity_type", alias = "id")]
    boss_id: u32,
    variant: u32,
    #[serde(alias = "name")]
    name_zh: Option<String>,
    #[serde(alias = "time", alias = "elapsed_secs")]
    killed_secs: u32,
    is_major_mark: Option<bool>,
    stage: Option<u8>,
    stage_type: Option<u8>,
}

/// 预构建的只读查找索引，避免解析多局战绩时重复线性扫描资料库。
struct EnrichmentIndex<'a> {
    items_by_id: HashMap<u32, &'a ItemDef>,
    trinkets_by_id: HashMap<u32, &'a str>,
    chars_by_id: HashMap<u32, &'a str>,
    collected_items: Option<HashSet<u32>>,
    game_version: GameVersion,
}

impl<'a> EnrichmentIndex<'a> {
    fn new(catalog: &'a Catalog, analysis: Option<&AnalysisReport>) -> Self {
        let items_by_id = catalog.items.iter().map(|it| (it.id, it)).collect();
        let trinkets_by_id = catalog
            .unlockables
            .iter()
            .filter(|u| u.category == UnlockableCategory::Trinket)
            .map(|u| (u.numeric_id, u.name_zh.as_str()))
            .collect();
        let chars_by_id = catalog
            .characters
            .iter()
            .map(|c| (c.id, c.name_zh.as_str()))
            .collect();
        let collected_items = analysis.map(|rep| {
            rep.items
                .iter()
                .filter(|it| it.collected)
                .map(|it| it.id)
                .collect::<HashSet<u32>>()
        });
        let game_version = analysis
            .map(|rep| rep.game_version)
            .unwrap_or(GameVersion::RepentancePlus);

        Self {
            items_by_id,
            trinkets_by_id,
            chars_by_id,
            collected_items,
            game_version,
        }
    }

    fn enrich_run(&self, raw: RawLuaRun, default_source: &str) -> RunRecord {
        let recorded_at_unix = raw.recorded_at_unix.unwrap_or_else(current_unix_secs);
        let recorded_at_text = raw
            .recorded_at_text
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format_unix_yyyy_mm_dd_hh_mm(recorded_at_unix));

        // 角色 ID 映射（优先 player_type -> 34 角色表）
        let char_id_u32 = if let Some(pt) = raw.player_type {
            map_player_subtype_to_character_id(pt).unwrap_or(0)
        } else if let Some(cid) = raw.character_id {
            if self.chars_by_id.contains_key(&cid) {
                cid
            } else {
                map_player_subtype_to_character_id(cid).unwrap_or(cid)
            }
        } else {
            0
        };
        let character_id = u8::try_from(char_id_u32).unwrap_or(0);
        let character_name_zh = raw
            .character_name_zh
            .filter(|s| !s.trim().is_empty())
            .or_else(|| self.chars_by_id.get(&char_id_u32).map(|s| (*s).to_string()))
            .unwrap_or_else(|| format!("角色 #{char_id_u32}"));

        // 难度解析
        let difficulty_zh = resolve_difficulty_zh(raw.difficulty.as_ref(), raw.difficulty_zh.as_deref());

        // 时长解析
        let duration_secs = raw
            .duration_secs
            .or_else(|| raw.duration_frames.map(|f| f / 30))
            .unwrap_or(0);

        // 结局解析
        let outcome = resolve_outcome(
            raw.outcome.as_ref(),
            raw.ending.as_deref(),
            raw.killed_by.as_deref(),
            raw.killed_by_type,
            raw.killed_by_variant,
        );

        let is_short_reset =
            matches!(outcome, RunOutcome::Reset | RunOutcome::Defeat { .. }) && duration_secs < 120;

        // 道具列表富化与首次收集统计
        let mut items = Vec::with_capacity(raw.items.len());
        let mut first_time_ids = HashSet::new();
        for item_in in raw.items {
            let ri = match item_in {
                RawLuaItemInput::Id(id) => RawLuaItem {
                    id,
                    ..Default::default()
                },
                RawLuaItemInput::Obj(o) => o,
            };
            if ri.id == 0 {
                continue;
            }
            let def = self.items_by_id.get(&ri.id).copied();
            let name_zh = ri
                .name_zh
                .filter(|s| !s.trim().is_empty())
                .or_else(|| def.map(|d| d.name_zh.clone()))
                .unwrap_or_else(|| format!("道具 #{}", ri.id));
            let name_en = ri
                .name_en
                .filter(|s| !s.trim().is_empty())
                .or_else(|| def.map(|d| d.name_en.clone()))
                .unwrap_or_default();
            let quality = ri.quality.or_else(|| def.and_then(|d| d.quality_for(self.game_version)));
            let is_active = ri
                .is_active
                .unwrap_or_else(|| def.is_some_and(|d| d.item_type.eq_ignore_ascii_case("active")));
            let floor_name = ri
                .floor_name
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    ri.stage
                        .map(|st| floor_name_zh(st, ri.stage_type.unwrap_or(0)))
                })
                .unwrap_or_default();

            let not_yet_in_save = self
                .collected_items
                .as_ref()
                .is_some_and(|collected| !collected.contains(&ri.id));
            let first_time_collected = ri.first_time_collected.unwrap_or(false) || not_yet_in_save;
            if first_time_collected {
                first_time_ids.insert(ri.id);
            }

            let owner_index = ri.owner_index.unwrap_or_else(|| {
                if ri.owner_player_type == Some(20) {
                    1
                } else {
                    0
                }
            });
            let owner_name_zh = ri
                .owner_name_zh
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    resolve_owner_name_zh(owner_index, ri.owner_player_type, character_id)
                });
            let room_type = ri.room_type.unwrap_or(0);
            let room_name_zh = ri
                .room_name_zh
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if room_type > 1 {
                        room_type_name_zh(u32::from(room_type)).to_string()
                    } else {
                        String::new()
                    }
                });

            items.push(RunItemEntry {
                id: ri.id,
                name_zh,
                name_en,
                quality,
                floor_name,
                elapsed_secs: ri.elapsed_secs,
                first_time_collected,
                is_active,
                owner_index,
                owner_name_zh,
                room_type,
                room_name_zh,
            });
        }

        // 饰品列表富化（支持金饰品位 32768 解码，优先使用灰机资料库中文名）
        let mut trinkets = Vec::with_capacity(raw.trinkets.len());
        for tr_in in raw.trinkets {
            let rt = match tr_in {
                RawLuaTrinketInput::Id(id) => RawLuaTrinket {
                    id,
                    ..Default::default()
                },
                RawLuaTrinketInput::Obj(o) => o,
            };
            if rt.id == 0 {
                continue;
            }
            let (base_id, golden_from_bit) = if rt.id >= 32_768 {
                (rt.id - 32_768, true)
            } else {
                (rt.id, false)
            };
            let golden = rt.golden.unwrap_or(golden_from_bit);
            let name_zh = self
                .trinkets_by_id
                .get(&base_id)
                .map(|s| (*s).to_string())
                .or_else(|| {
                    rt.name_zh
                        .filter(|s| !s.trim().is_empty() && !s.trim().starts_with('#'))
                })
                .unwrap_or_else(|| format!("饰品 #{base_id}"));
            let owner_index = rt.owner_index.unwrap_or_else(|| {
                if rt.owner_player_type == Some(20) {
                    1
                } else {
                    0
                }
            });
            let owner_name_zh = rt
                .owner_name_zh
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    resolve_owner_name_zh(owner_index, rt.owner_player_type, character_id)
                });
            trinkets.push(RunTrinketEntry {
                id: base_id,
                name_zh,
                golden,
                owner_index,
                owner_name_zh,
            });
        }

        // 双人/副角色面板富化（如表雅各和以扫的以扫独立面板）
        let secondary_players: Vec<RunPlayerSnapshot> = raw
            .secondary_players
            .into_iter()
            .map(|sp| {
                let name_zh = sp
                    .name_zh
                    .filter(|s| !s.trim().is_empty() && !s.trim().starts_with('#'))
                    .unwrap_or_else(|| {
                        if sp.player_type == 20 {
                            "以扫".to_string()
                        } else if sp.player_type == 40 {
                            "堕化遗骸·灵魂".to_string()
                        } else if let Some(cid) = map_player_subtype_to_character_id(sp.player_type)
                        {
                            self.chars_by_id
                                .get(&cid)
                                .map(|s| (*s).to_string())
                                .unwrap_or_else(|| format!("副角色 P{}", sp.player_index + 1))
                        } else {
                            format!("副角色 P{}", sp.player_index + 1)
                        }
                    });
                RunPlayerSnapshot {
                    player_index: sp.player_index,
                    player_type: sp.player_type,
                    name_zh,
                    stats: sp.stats.unwrap_or_default(),
                }
            })
            .collect();

        // 楼层与头目击杀富化（若存在有效 stage，优先映射为统一灰机中文层名，并汇总房间与交易房经过状态）
        let mut floors: Vec<RunFloorVisit> = raw
            .floors
            .into_iter()
            .map(|rf| {
                let f_name = if rf.stage > 0 {
                    floor_name_zh(u32::from(rf.stage), u32::from(rf.stage_type))
                } else {
                    rf.floor_name_zh
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "未知楼层".to_string())
                };
                let curse_zh = rf
                    .curse_zh
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| curse_mask_to_zh(rf.curse_mask.unwrap_or(0)));
                let bosses = rf.bosses.into_iter().map(enrich_boss).collect();
                let mut visited_rooms = Vec::new();
                for rt in rf.visited_rooms {
                    if rt > 1 && !visited_rooms.contains(&rt) {
                        visited_rooms.push(rt);
                    }
                }
                let devil_visited = rf.devil_visited || visited_rooms.contains(&14);
                let devil_spawned = rf.devil_spawned || devil_visited;
                let angel_visited = rf.angel_visited || visited_rooms.contains(&15);
                let angel_spawned = rf.angel_spawned || angel_visited;
                RunFloorVisit {
                    stage: rf.stage,
                    stage_type: rf.stage_type,
                    floor_name_zh: f_name,
                    curse_zh,
                    entered_secs: rf.entered_secs,
                    bosses,
                    visited_rooms,
                    devil_spawned,
                    devil_visited,
                    angel_spawned,
                    angel_visited,
                }
            })
            .collect();

        // 若 Lua 将头目平铺在顶层 `bosses` 数组中，归并到对应楼层
        for rb in raw.bosses {
            let stage = rb.stage;
            let stage_type = rb.stage_type;
            let kill = enrich_boss(rb);
            if let Some(st) = stage {
                if let Some(fl) = floors.iter_mut().rev().find(|f| {
                    f.stage == st && stage_type.map_or(true, |t| f.stage_type == t)
                }) {
                    fl.bosses.push(kill);
                    continue;
                }
                let st_ty = stage_type.unwrap_or(0);
                floors.push(RunFloorVisit {
                    stage: st,
                    stage_type: st_ty,
                    floor_name_zh: floor_name_zh(u32::from(st), u32::from(st_ty)),
                    curse_zh: String::new(),
                    entered_secs: kill.killed_secs,
                    bosses: vec![kill],
                    visited_rooms: Vec::new(),
                    devil_spawned: false,
                    devil_visited: false,
                    angel_spawned: false,
                    angel_visited: false,
                });
            } else if let Some(last_floor) = floors.last_mut() {
                last_floor.bosses.push(kill);
            } else {
                floors.push(RunFloorVisit {
                    stage: 0,
                    stage_type: 0,
                    floor_name_zh: "未知楼层".to_string(),
                    curse_zh: String::new(),
                    entered_secs: kill.killed_secs,
                    bosses: vec![kill],
                    visited_rooms: Vec::new(),
                    devil_spawned: false,
                    devil_visited: false,
                    angel_spawned: false,
                    angel_visited: false,
                });
            }
        }

        let total_bosses_killed: u32 = floors.iter().map(|f| f.bosses.len() as u32).sum();
        let seed_trimmed = raw.seed.trim().to_string();
        let seed_compact: String = seed_trimmed
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let run_id = raw
            .run_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if let Some(ts) = raw.recorded_at_unix {
                    format!("{ts}_{seed_compact}_{character_id}_{duration_secs}")
                } else {
                    // Lua 沙盒不含 os.time()，使用不可变局内字段构造稳定去重键，
                    // 确保同一局在 save*.dat 与 log.txt 中反复采集时 run_id 始终一致。
                    let fc = raw.frame_count.unwrap_or(0);
                    format!(
                        "mod_{seed_compact}_{character_id}_{duration_secs}_{fc}_{}_{}",
                        items.len(),
                        total_bosses_killed
                    )
                }
            });

        let source = raw
            .source
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| default_source.to_string());

        RunRecord {
            run_id,
            recorded_at_unix,
            recorded_at_text,
            source,
            seed: seed_trimmed,
            character_id,
            character_name_zh,
            difficulty_zh,
            outcome,
            duration_secs,
            is_short_reset,
            stats: raw.stats.unwrap_or_default(),
            secondary_players,
            items,
            trinkets,
            pockets: raw.pockets,
            floors,
            total_bosses_killed,
            first_time_items_count: first_time_ids.len() as u32,
            notes: raw.notes.unwrap_or_default(),
        }
    }
}

fn resolve_owner_name_zh(
    owner_index: u8,
    owner_player_type: Option<u32>,
    run_character_id: u8,
) -> String {
    if owner_player_type == Some(20) || (run_character_id == 16 && owner_index == 1) {
        "以扫".to_string()
    } else if owner_player_type == Some(19) || (run_character_id == 16 && owner_index == 0) {
        "雅各".to_string()
    } else if owner_player_type == Some(40) {
        "灵魂".to_string()
    } else if owner_index > 0 {
        format!("P{}", owner_index + 1)
    } else {
        String::new()
    }
}

fn enrich_boss(rb: RawLuaBoss) -> RunBossKill {
    let mapped_name = boss_name_zh(rb.boss_id, rb.variant);
    let name_zh = rb
        .name_zh
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if mapped_name == "未知头目" && rb.boss_id > 0 {
                format!("头目 #{}.{}", rb.boss_id, rb.variant)
            } else {
                mapped_name.to_string()
            }
        });
    let is_major_mark = rb
        .is_major_mark
        .unwrap_or_else(|| is_major_mark_boss(rb.boss_id, rb.variant));
    RunBossKill {
        boss_id: rb.boss_id,
        variant: rb.variant,
        name_zh,
        killed_secs: rb.killed_secs,
        is_major_mark,
    }
}

fn resolve_difficulty_zh(raw_val: Option<&Value>, raw_zh: Option<&str>) -> String {
    if let Some(zh) = raw_zh.filter(|s| !s.trim().is_empty()) {
        return zh.trim().to_string();
    }
    match raw_val {
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .map(difficulty_name_zh)
            .unwrap_or("普通")
            .to_string(),
        Some(Value::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "0" | "normal" | "普通" => "普通".to_string(),
            "1" | "hard" | "困难" => "困难".to_string(),
            "2" | "greed" | "贪婪" => "贪婪".to_string(),
            "3" | "greedier" | "hard_greed" | "困难贪婪" => "困难贪婪".to_string(),
            _ => s.trim().to_string(),
        },
        _ => "困难".to_string(),
    }
}

/// 将形如 `"412.0"` 或 `"20.0.0"` 的实体编码字符串尝试翻译为中文头目名；其余保持原文。
fn translate_entity_code_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if (2..=3).contains(&parts.len()) {
        if let (Ok(et), Ok(var)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
            let mapped = boss_name_zh(et, var);
            if mapped != "未知头目" {
                return mapped.to_string();
            }
            return format!("实体 #{et}.{var}");
        }
    }
    trimmed.to_string()
}

fn resolve_outcome(
    raw_outcome: Option<&Value>,
    top_ending: Option<&str>,
    top_killed_by: Option<&str>,
    killed_by_type: Option<u32>,
    killed_by_variant: Option<u32>,
) -> RunOutcome {
    let fallback_killer = || -> String {
        if let Some(k) = top_killed_by.filter(|s| !s.trim().is_empty()) {
            return translate_entity_code_label(k);
        }
        if let Some(et) = killed_by_type {
            let mapped = boss_name_zh(et, killed_by_variant.unwrap_or(0));
            if mapped != "未知头目" {
                return mapped.to_string();
            }
            return format!("实体 #{et}.{}", killed_by_variant.unwrap_or(0));
        }
        String::new()
    };

    match raw_outcome {
        Some(Value::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "victory" | "win" | "won" | "胜利" => RunOutcome::Victory {
                ending: translate_entity_code_label(top_ending.unwrap_or("")),
            },
            "defeat" | "death" | "died" | "loss" | "lose" | "阵亡" => RunOutcome::Defeat {
                killed_by: fallback_killer(),
            },
            _ => RunOutcome::Reset,
        },
        Some(Value::Object(map)) => {
            let kind = map
                .get("kind")
                .or_else(|| map.get("type"))
                .or_else(|| map.get("status"))
                .and_then(Value::as_str)
                .unwrap_or("reset")
                .trim()
                .to_ascii_lowercase();
            match kind.as_str() {
                "victory" | "win" | "won" | "胜利" => {
                    let ending = map
                        .get("ending")
                        .and_then(Value::as_str)
                        .or(top_ending)
                        .map(translate_entity_code_label)
                        .unwrap_or_default();
                    RunOutcome::Victory { ending }
                }
                "defeat" | "death" | "died" | "loss" | "阵亡" => {
                    let killed_by = map
                        .get("killed_by")
                        .and_then(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .map(translate_entity_code_label)
                        .unwrap_or_else(fallback_killer);
                    RunOutcome::Defeat { killed_by }
                }
                _ => RunOutcome::Reset,
            }
        }
        _ => RunOutcome::Reset,
    }
}

/// 解析 Lua Mod `save*.dat` 的 JSON 文本（支持 `{ "version": 1, "runs": [...] }`、数组或单条对象）。
pub fn parse_lua_mod_save_payload(
    json_str: &str,
    catalog: &Catalog,
    analysis: Option<&AnalysisReport>,
) -> Result<Vec<RunRecord>, String> {
    let trimmed = json_str.trim().trim_start_matches('\u{feff}');
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let index = EnrichmentIndex::new(catalog, analysis);

    if trimmed.starts_with('{') && (trimmed.contains("\"runs\"") || trimmed.contains("\"config\"")) {
        let save_file: RawLuaSaveFile = serde_json::from_str(trimmed)
            .map_err(|e| format!("解析 Mod save*.dat 战绩文件失败：{e}"))?;
        return Ok(save_file
            .runs
            .into_iter()
            .map(|r| index.enrich_run(r, "lua_mod"))
            .filter(|r| !is_phantom_empty_run(r))
            .collect());
    }

    if trimmed.starts_with('[') {
        let raw_list: Vec<RawLuaRun> =
            serde_json::from_str(trimmed).map_err(|e| format!("解析战绩数组 JSON 失败：{e}"))?;
        return Ok(raw_list
            .into_iter()
            .map(|r| index.enrich_run(r, "lua_mod"))
            .filter(|r| !is_phantom_empty_run(r))
            .collect());
    }

    let raw_single: RawLuaRun =
        serde_json::from_str(trimmed).map_err(|e| format!("解析单局战绩 JSON 失败：{e}"))?;
    let enriched = index.enrich_run(raw_single, "lua_mod");
    if is_phantom_empty_run(&enriched) {
        return Ok(Vec::new());
    }
    Ok(vec![enriched])
}

/// 解析单条 Lua 战绩 JSON（例如来自 `log.txt` 的 `ISAAC_ATLAS_RUN:{...}` 行）。
pub fn parse_lua_run_json(
    json_str: &str,
    catalog: &Catalog,
    analysis: Option<&AnalysisReport>,
) -> Result<RunRecord, String> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() {
        return Err("空的单局战绩 JSON".to_string());
    }
    let raw: RawLuaRun =
        serde_json::from_str(trimmed).map_err(|e| format!("解析单局 JSON 失败：{e}"))?;
    let index = EnrichmentIndex::new(catalog, analysis);
    Ok(index.enrich_run(raw, "lua_mod"))
}

// ============================================================================
// 持久化存储、去重合并与汇总统计
// ============================================================================

/// 从磁盘加载历史战绩列表（文件不存在或内容损坏时返回空列表；自动清理旧版误解析产生的空占位记录）。
pub fn load_run_history(path: &Path) -> Vec<RunRecord> {
    let mut list: Vec<RunRecord> = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<RunRecord>>(&s).ok())
        .unwrap_or_default();
    list.retain(|r| !is_phantom_empty_run(r));
    list
}

/// 原子保存历史战绩列表（先写同目录临时文件并刷新，再原子重命名覆盖目标文件）。
pub fn save_run_history(path: &Path, runs: &[RunRecord]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(runs)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("run_history.json");
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let tmp_path = path.with_file_name(format!(".{file_name}.tmp.{pid}.{nanos}"));

    {
        let mut file = fs::File::create(&tmp_path)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        // Windows 极少数场景下覆盖失败时回退清理并重试
        if path.exists() {
            let _ = fs::remove_file(path);
            if let Err(retry_err) = fs::rename(&tmp_path, path) {
                let _ = fs::remove_file(&tmp_path);
                return Err(retry_err);
            }
        } else {
            let _ = fs::remove_file(&tmp_path);
            return Err(rename_err);
        }
    }

    Ok(())
}

/// 按 `run_id` 去重合并战绩，按时间倒序排列并截断至最多 500 条；返回实际新增条数。
pub fn merge_run_records(existing: &mut Vec<RunRecord>, incoming: Vec<RunRecord>) -> usize {
    let mut seen: HashSet<String> = existing.iter().map(|r| r.run_id.clone()).collect();
    let mut added = 0usize;

    for rec in incoming {
        if rec.run_id.is_empty() {
            continue;
        }
        if seen.insert(rec.run_id.clone()) {
            existing.push(rec);
            added += 1;
        }
    }

    existing.sort_by(|a, b| {
        b.recorded_at_unix
            .cmp(&a.recorded_at_unix)
            .then_with(|| b.run_id.cmp(&a.run_id))
    });
    existing.truncate(MAX_RUN_HISTORY_RECORDS);
    added
}

/// 聚合计算历史战绩总览统计（总场次、胜负、胜率、均耗时、最高连胜、累计新图鉴）。
pub fn summarize_run_history(runs: &[RunRecord]) -> RunHistorySummary {
    if runs.is_empty() {
        return RunHistorySummary::default();
    }

    let total_runs = runs.len();
    let mut wins = 0usize;
    let mut defeats = 0usize;
    let mut resets = 0usize;
    let mut total_duration: u64 = 0;
    let mut total_first_time_items: u32 = 0;

    for r in runs {
        match r.outcome {
            RunOutcome::Victory { .. } => wins += 1,
            RunOutcome::Defeat { .. } => defeats += 1,
            RunOutcome::Reset => resets += 1,
        }
        total_duration += u64::from(r.duration_secs);
        total_first_time_items = total_first_time_items.saturating_add(r.first_time_items_count);
    }

    // 按时间正序计算历史最高连胜
    let mut chrono: Vec<&RunRecord> = runs.iter().collect();
    chrono.sort_by(|a, b| {
        a.recorded_at_unix
            .cmp(&b.recorded_at_unix)
            .then_with(|| a.run_id.cmp(&b.run_id))
    });
    let mut current_streak = 0u32;
    let mut best_streak = 0u32;
    for r in chrono {
        if r.outcome.is_victory() {
            current_streak += 1;
            if current_streak > best_streak {
                best_streak = current_streak;
            }
        } else {
            current_streak = 0;
        }
    }

    let win_rate = (wins as f32 / total_runs as f32) * 100.0;
    let avg_duration_secs = (total_duration / total_runs as u64) as u32;

    RunHistorySummary {
        total_runs,
        wins,
        defeats,
        resets,
        win_rate,
        avg_duration_secs,
        best_streak,
        total_first_time_items,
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

    fn sample_analysis(collected: Vec<u32>) -> (Catalog, AnalysisReport) {
        let catalog = load_embedded_catalog().unwrap();
        let mut spec = SyntheticSaveSpec::default();
        spec.collected_items = collected;
        let snap = parse_save_bytes(
            &build_synthetic_save(&spec),
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )
        .unwrap();
        let report = analyze_save(&snap, &catalog, GameVersion::RepentancePlus);
        (catalog, report)
    }

    #[test]
    fn parses_lua_mod_save_payload_and_enriches_items_floors_and_bosses() {
        let (catalog, report) = sample_analysis(vec![105]); // D6 已收集，331 神性未收集

        let payload = r#"{
            "version": 1,
            "runs": [
                {
                    "timestamp": 1735056000,
                    "seed": "HHJR 04MM",
                    "player_type": 31,
                    "difficulty": 1,
                    "outcome": { "kind": "victory", "ending": "精神错乱" },
                    "duration_secs": 1845,
                    "stats": {
                        "speed": 1.45,
                        "tears": 4.2,
                        "damage": 18.5,
                        "range": 9.5,
                        "shot_speed": 1.1,
                        "luck": 3.0,
                        "devil_chance": 0.0,
                        "angel_chance": 0.67,
                        "soul_hearts": 2,
                        "coins": 42,
                        "bombs": 8,
                        "keys": 5,
                        "planetarium_chance": 0.21
                    },
                    "items": [
                        { "id": 105, "stage": 1, "stage_type": 0, "elapsed_secs": 35 },
                        { "id": 331, "stage": 5, "stage_type": 4, "elapsed_secs": 720 }
                    ],
                    "trinkets": [
                        { "id": 32770 }
                    ],
                    "pockets": ["神圣卡"],
                    "floors": [
                        {
                            "stage": 1,
                            "stage_type": 0,
                            "curse_mask": 65,
                            "entered_secs": 0,
                            "bosses": [
                                { "type": 20, "variant": 0, "killed_secs": 95 }
                            ]
                        },
                        {
                            "stage": 12,
                            "stage_type": 0,
                            "curse_mask": 0,
                            "entered_secs": 1500,
                            "bosses": [
                                { "type": 412, "variant": 0, "killed_secs": 1840 }
                            ]
                        }
                    ]
                }
            ]
        }"#;

        let runs = parse_lua_mod_save_payload(payload, &catalog, Some(&report)).unwrap();
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert_eq!(run.source, "lua_mod");
        assert_eq!(run.character_id, 27); // 堕化游魂
        assert_eq!(run.character_name_zh, "堕化游魂");
        assert_eq!(run.difficulty_zh, "困难");
        assert!(!run.is_short_reset);
        assert_eq!(
            run.outcome,
            RunOutcome::Victory {
                ending: "精神错乱".to_string()
            }
        );
        assert_eq!(run.run_id, "1735056000_HHJR04MM_27_1845");

        // 105 已在存档收集，331 未在存档收集 -> first_time_items_count == 1
        assert_eq!(run.items.len(), 2);
        assert!(!run.items[0].first_time_collected);
        assert!(run.items[0].is_active);
        assert!(run.items[1].first_time_collected);
        assert_eq!(run.items[1].floor_name, "陵墓 I");
        assert_eq!(run.first_time_items_count, 1);

        // 金饰品 32768 + 2 = 32770
        assert_eq!(run.trinkets.len(), 1);
        assert_eq!(run.trinkets[0].id, 2);
        assert!(run.trinkets[0].golden);

        // 楼层、诅咒与头目映射
        assert_eq!(run.floors.len(), 2);
        assert_eq!(run.floors[0].floor_name_zh, "地下室 I");
        assert_eq!(run.floors[0].curse_zh, "黑暗诅咒 / 致盲诅咒");
        assert_eq!(run.floors[0].bosses[0].name_zh, "萌死戳");
        assert!(!run.floors[0].bosses[0].is_major_mark);
        assert_eq!(run.floors[1].floor_name_zh, "虚空");
        assert_eq!(run.floors[1].bosses[0].name_zh, "精神错乱");
        assert!(run.floors[1].bosses[0].is_major_mark);
        assert_eq!(run.total_bosses_killed, 2);
    }

    #[test]
    fn maps_bosses_curses_and_short_resets_accurately() {
        assert_eq!(boss_name_zh(45, 0), "妈妈");
        assert_eq!(boss_name_zh(78, 0), "妈妈的心脏");
        assert_eq!(boss_name_zh(78, 1), "它还活着！");
        assert_eq!(boss_name_zh(102, 0), "以撒");
        assert_eq!(boss_name_zh(102, 1), "???");
        assert_eq!(boss_name_zh(84, 0), "撒但");
        assert_eq!(boss_name_zh(273, 0), "羔羊");
        assert_eq!(boss_name_zh(274, 0), "超级撒但");
        assert_eq!(boss_name_zh(406, 0), "超级贪婪");
        assert_eq!(boss_name_zh(406, 1), "超级贪婪者");
        assert_eq!(boss_name_zh(407, 0), "死寂");
        assert_eq!(boss_name_zh(412, 0), "精神错乱");
        assert_eq!(boss_name_zh(912, 0), "母亲");
        assert_eq!(boss_name_zh(950, 0), "教条");
        assert_eq!(boss_name_zh(951, 0), "祸兽");
        assert_eq!(boss_name_zh(951, 10), "究极饥荒");
        assert_eq!(boss_name_zh(951, 40), "究极死亡");
        assert_eq!(boss_name_zh(271, 1), "堕落乌列尔");
        assert_eq!(boss_name_zh(272, 1), "堕落加百列");
        assert_eq!(boss_name_zh(67, 0), "苍蝇公爵");
        assert_eq!(boss_name_zh(79, 0), "双子");
        assert_eq!(boss_name_zh(19, 0), "拉里小弟");
        assert_eq!(boss_name_zh(50, 0), "小贪婪");

        assert!(is_major_mark_boss(951, 0));
        assert!(!is_major_mark_boss(951, 20));
        assert!(is_major_mark_boss(912, 0));
        assert!(!is_major_mark_boss(20, 0));

        assert_eq!(boss_mark_kind_from_entity(78, 0), Some(MarkKind::MomsHeart));
        assert_eq!(boss_mark_kind_from_entity(78, 1), Some(MarkKind::MomsHeart));
        assert_eq!(boss_mark_kind_from_entity(102, 0), Some(MarkKind::Isaac));
        assert_eq!(boss_mark_kind_from_entity(102, 1), Some(MarkKind::BlueBaby));
        assert_eq!(boss_mark_kind_from_entity(84, 0), Some(MarkKind::Satan));
        assert_eq!(boss_mark_kind_from_entity(273, 0), Some(MarkKind::Lamb));
        assert_eq!(
            boss_mark_kind_from_entity(274, 0),
            Some(MarkKind::MegaSatan)
        );
        assert_eq!(
            boss_mark_kind_from_entity(275, 0),
            Some(MarkKind::MegaSatan)
        );
        assert_eq!(
            boss_mark_kind_from_entity(406, 0),
            Some(MarkKind::Greedier)
        );
        assert_eq!(
            boss_mark_kind_from_entity(406, 1),
            Some(MarkKind::Greedier)
        );
        assert_eq!(boss_mark_kind_from_entity(407, 0), Some(MarkKind::Hush));
        assert_eq!(
            boss_mark_kind_from_entity(412, 0),
            Some(MarkKind::Delirium)
        );
        assert_eq!(boss_mark_kind_from_entity(912, 0), Some(MarkKind::Mother));
        assert_eq!(boss_mark_kind_from_entity(951, 0), Some(MarkKind::Beast));
        assert_eq!(boss_mark_kind_from_entity(951, 10), None);
        assert_eq!(boss_mark_kind_from_entity(20, 0), None);

        assert_eq!(curse_mask_to_zh(0), "");
        assert_eq!(curse_mask_to_zh(1 | 4 | 32), "黑暗诅咒 / 迷失诅咒 / 迷惘诅咒");
        assert_eq!(curse_mask_to_zh(128), "巨人诅咒");

        let catalog = load_embedded_catalog().unwrap();
        let short_reset = parse_lua_run_json(
            r#"{"timestamp": 100, "seed": "ABCD EFGH", "player_type": 0, "outcome": "reset", "duration_secs": 45}"#,
            &catalog,
            None,
        )
        .unwrap();
        assert!(short_reset.is_short_reset);
        assert_eq!(short_reset.outcome, RunOutcome::Reset);

        let short_defeat = parse_lua_run_json(
            r#"{"timestamp": 101, "seed": "ABCD EFGH", "player_type": 0, "outcome": "defeat", "killed_by_type": 20, "duration_secs": 80}"#,
            &catalog,
            None,
        )
        .unwrap();
        assert!(short_defeat.is_short_reset);
        assert_eq!(short_defeat.outcome, RunOutcome::Defeat { killed_by: "萌死戳".to_string() });

        // 验证无 timestamp 的真实 Lua Mod 载荷具备稳定 run_id 且自动翻译实体编码结局/击杀者
        let raw_mod_json = r#"{"seed":"WXYZ 8888","player_type":31,"difficulty":1,"outcome":"victory","ending":"951.0","killed_by":"20.0.0","duration_secs":1400,"frame_count":42000,"items":[{"id":331}],"floors":[{"stage":13,"stage_type":0,"floor_name":"Home","curses":0,"entered_secs":1200,"bosses":[{"entity_type":951,"variant":0,"killed_secs":1395}]}]}"#;
        let run_a = parse_lua_run_json(raw_mod_json, &catalog, None).unwrap();
        let run_b = parse_lua_run_json(raw_mod_json, &catalog, None).unwrap();
        assert_eq!(run_a.run_id, run_b.run_id);
        assert_eq!(
            run_a.outcome,
            RunOutcome::Victory {
                ending: "祸兽".to_string()
            }
        );
        assert_eq!(run_a.floors[0].floor_name_zh, "家");

        // 真实 Lua Mod save1.dat 回归测试：空表序列化为 `{}`（如 pockets:{}, bosses:{}），雅各与以扫 player_type=19
        let lua_empty_obj_save = r#"{
            "version": 1,
            "config": {"record_runs": true},
            "runs": [
                {
                    "seed": "SEED 1234",
                    "player_type": 19,
                    "difficulty": 0,
                    "outcome": "victory",
                    "ending": "412.0",
                    "duration_secs": 3637,
                    "frame_count": 110446,
                    "items": [{"id": 580, "floor_name": "The Void", "elapsed_secs": 3000}],
                    "trinkets": {},
                    "pockets": {},
                    "floors": [{"stage": 1, "stage_type": 2, "floor_name": "Burning Basement I", "curses": 32, "entered_secs": 0, "bosses": {}}]
                }
            ]
        }"#;
        let parsed_runs = parse_lua_mod_save_payload(lua_empty_obj_save, &catalog, None).unwrap();
        assert_eq!(parsed_runs.len(), 1);
        assert_eq!(parsed_runs[0].seed, "SEED 1234");
        assert_eq!(parsed_runs[0].character_name_zh, "雅各和以扫");
        assert_eq!(parsed_runs[0].items.len(), 1);
        assert!(parsed_runs[0].pockets.is_empty());
        assert!(parsed_runs[0].trinkets.is_empty());
        assert_eq!(parsed_runs[0].floors.len(), 1);

        // v0.6.0 双角色（雅各与以扫）+ 恶魔/天使房经过 + 彩色房间归属回归测试
        let lua_v06_dual_rooms = r#"{
            "version": 1,
            "config": {"enabled": false, "record_runs": true},
            "runs": [
                {
                    "seed": "DUAL 5678",
                    "player_type": 19,
                    "difficulty": 1,
                    "outcome": "victory",
                    "duration_secs": 2400,
                    "frame_count": 72000,
                    "stats": {"speed": 1.25, "tears": 4.2, "damage": 9.8, "range": 7.5, "shot_speed": 1.1, "luck": 1.0},
                    "secondary_players": [
                        {
                            "player_index": 1,
                            "player_type": 20,
                            "name": "以扫",
                            "stats": {"speed": 1.25, "tears": 3.8, "damage": 14.5, "range": 6.8, "shot_speed": 1.0, "luck": -1.0}
                        }
                    ],
                    "items": [
                        {"id": 118, "floor_name": "Basement II", "elapsed_secs": 220, "owner_index": 1, "owner_player_type": 20, "room_type": 14},
                        {"id": 580, "floor_name": "Depths I", "elapsed_secs": 900, "owner_index": 1, "owner_player_type": 20, "room_type": 15}
                    ],
                    "trinkets": [{"id": 53, "owner_index": 1, "owner_player_type": 20}],
                    "pockets": ["[以扫] The Fool"],
                    "floors": [
                        {"stage": 2, "stage_type": 0, "entered_secs": 180, "visited_rooms": [4, 2, 5, 14], "devil_spawned": true, "devil_visited": true, "bosses": []},
                        {"stage": 4, "stage_type": 0, "entered_secs": 600, "visited_rooms": [4, 7, 5, 15], "angel_spawned": true, "angel_visited": true, "bosses": []}
                    ]
                }
            ]
        }"#;
        let dual_runs = parse_lua_mod_save_payload(lua_v06_dual_rooms, &catalog, None).unwrap();
        assert_eq!(dual_runs.len(), 1);
        let dr = &dual_runs[0];
        assert_eq!(dr.secondary_players.len(), 1);
        assert_eq!(dr.secondary_players[0].name_zh, "以扫");
        assert!((dr.secondary_players[0].stats.damage - 14.5).abs() < 0.01);
        assert_eq!(dr.items[0].owner_name_zh, "以扫");
        assert_eq!(dr.items[0].room_name_zh, "恶魔房");
        assert_eq!(dr.items[1].room_name_zh, "天使房");
        assert!(dr.floors[0].devil_visited);
        assert!(dr.floors[1].angel_visited);
        assert_eq!(dr.trinkets[0].owner_name_zh, "以扫");
    }

    #[test]
    fn merges_dedupes_persists_atomically_and_summarizes_runs() {
        let tmp = tempfile::tempdir().unwrap();
        let store_path = tmp.path().join("nested").join("run_history.json");

        let make_run = |id: &str, ts: u64, outcome: RunOutcome, dur: u32, first_items: u32| {
            RunRecord {
                run_id: id.to_string(),
                recorded_at_unix: ts,
                recorded_at_text: format_unix_yyyy_mm_dd_hh_mm(ts),
                source: "lua_mod".to_string(),
                seed: "TEST SEED".to_string(),
                character_id: 0,
                character_name_zh: "以撒".to_string(),
                difficulty_zh: "困难".to_string(),
                outcome,
                duration_secs: dur,
                is_short_reset: false,
                first_time_items_count: first_items,
                ..Default::default()
            }
        };

        let mut existing = vec![
            make_run("r1", 1000, RunOutcome::Victory { ending: "以撒".into() }, 1200, 2),
            make_run("r2", 2000, RunOutcome::Defeat { killed_by: "妈妈".into() }, 600, 1),
        ];

        let incoming = vec![
            make_run("r2", 2000, RunOutcome::Defeat { killed_by: "妈妈".into() }, 600, 1), // 重复
            make_run("r3", 3000, RunOutcome::Victory { ending: "羔羊".into() }, 1500, 3),
            make_run("r4", 4000, RunOutcome::Victory { ending: "祸兽".into() }, 1900, 0),
        ];

        let added = merge_run_records(&mut existing, incoming);
        assert_eq!(added, 2);
        assert_eq!(existing.len(), 4);
        // 最新优先排序
        assert_eq!(existing[0].run_id, "r4");
        assert_eq!(existing[3].run_id, "r1");

        // 原子写入与回读
        save_run_history(&store_path, &existing).unwrap();
        let reloaded = load_run_history(&store_path);
        assert_eq!(reloaded.len(), 4);
        assert_eq!(reloaded[0].run_id, "r4");

        // 统计汇总
        let summary = summarize_run_history(&reloaded);
        assert_eq!(summary.total_runs, 4);
        assert_eq!(summary.wins, 3);
        assert_eq!(summary.defeats, 1);
        assert_eq!(summary.resets, 0);
        assert!((summary.win_rate - 75.0).abs() < 0.01);
        assert_eq!(summary.avg_duration_secs, 1300);
        assert_eq!(summary.best_streak, 2); // r3, r4 连胜
        assert_eq!(summary.total_first_time_items, 6);
    }
}
