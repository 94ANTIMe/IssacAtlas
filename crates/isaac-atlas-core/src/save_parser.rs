use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::checksum::{calc_afterbirth_checksum, sha256_hex, SAVE_CHECKSUM_LEN, SAVE_HEADER_LEN};
use crate::error::{AtlasError, Result};
use crate::model::{GameVersion, MarkKind, SaveSource};

/// 文件头并不能区分普通忏悔与忏悔+。写入只允许经核对的完整布局。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SaveLayout {
    Plus09,
    Plus10,
    Rep09,
    ReadOnly,
}
impl SaveLayout {
    pub fn writable(self) -> bool {
        matches!(self, Self::Plus09 | Self::Plus10)
    }
    pub fn game(self) -> GameVersion {
        if self == Self::Rep09 {
            GameVersion::Repentance
        } else {
            GameVersion::RepentancePlus
        }
    }
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BestiaryEntry {
    // 按 section ID - 1 排列，分别为遭遇、击杀、命中、死亡。
    pub values: [u32; 4],
}
fn decode_bestiary(
    body: &[u8],
    size: u32,
    count: u32,
    entries: &mut BTreeMap<u32, BestiaryEntry>,
) -> Result<usize> {
    let bad = || AtlasError::Other("怪物图鉴段次序、计数或长度异常".into());
    if !matches!(count, 4 | 5) {
        return Err(bad());
    }
    let mut pos = 0;
    for section in [4, 2, 3, 1] {
        if read_u32_le(body, pos) != Some(section) {
            return Err(bad());
        }
        let n = read_u32_le(body, pos + 4).ok_or_else(bad)? as usize;
        pos += 8;
        if n % 4 != 0 || n > (body.len() - pos) / 2 {
            return Err(bad());
        }
        let mut seen = BTreeSet::new();
        for _ in 0..n / 4 {
            let key = read_u32_le(body, pos).ok_or_else(bad)?;
            if !seen.insert(key) {
                return Err(bad());
            }
            entries.entry(key).or_default().values[section as usize - 1] =
                read_u32_le(body, pos + 4).ok_or_else(bad)?;
            pos += 8;
        }
    }
    if pos != 32 + size as usize * 2 {
        return Err(bad());
    }
    Ok(pos)
}
/// 识别出的存档文件头部版本。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveFormatVersion {
    Rebirth,
    Afterbirth,
    AfterbirthPlus,
    Repentance,
    RepentancePlus,
}

impl SaveFormatVersion {
    pub fn from_magic(magic: &str) -> Option<Self> {
        match magic.trim_end_matches(['\0', ' ']) {
            "ISAACNGSAVE06R" => Some(Self::Rebirth),
            "ISAACNGSAVE07R" => Some(Self::Afterbirth),
            "ISAACNGSAVE08R" => Some(Self::AfterbirthPlus),
            "ISAACNGSAVE09R" => Some(Self::Repentance),
            "ISAACNGSAVE10R" => Some(Self::RepentancePlus),
            _ => None,
        }
    }

    pub fn magic_bytes(self) -> [u8; SAVE_HEADER_LEN] {
        let s = match self {
            Self::Rebirth => "ISAACNGSAVE06R",
            Self::Afterbirth => "ISAACNGSAVE07R",
            Self::AfterbirthPlus => "ISAACNGSAVE08R",
            Self::Repentance => "ISAACNGSAVE09R",
            Self::RepentancePlus => "ISAACNGSAVE10R",
        };
        let mut buf = [b' '; SAVE_HEADER_LEN];
        buf[..s.len()].copy_from_slice(s.as_bytes());
        buf
    }

    pub fn inferred_game_version(self) -> GameVersion {
        match self {
            Self::RepentancePlus => GameVersion::RepentancePlus,
            _ => GameVersion::Repentance,
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Rebirth => "重生 (06R)",
            Self::Afterbirth => "胎衣 (07R)",
            Self::AfterbirthPlus => "胎衣+ (08R)",
            Self::Repentance => "忏悔 (09R)",
            Self::RepentancePlus => "忏悔+ (10R)",
        }
    }
}

/// 单项通关标记的原始状态（独立于成就解锁读取，避免把单独解锁的道具误算为击败首领）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkCompletion {
    NotBeaten,
    Normal,
    Hard,
}

impl MarkCompletion {
    pub fn from_raw(value: u32) -> Self {
        match value & 3 {
            0 => Self::NotBeaten,
            1 => Self::Normal,
            _ => Self::Hard,
        }
    }

    pub fn is_beaten(self) -> bool {
        !matches!(self, Self::NotBeaten)
    }

    pub fn is_hard(self) -> bool {
        matches!(self, Self::Hard)
    }
}

/// Chunk 2（Counters）中的通关标记索引映射配置。
///
/// 说明：本机沙箱无法访问真实玩家存档，因此默认映射按社区文档约定构建，
/// 并在 `verified_on_real_save` 中明确标记 `false`，提醒用户在本机真实存档验证。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistLayout {
    pub verified_on_real_save: bool,
    pub base_offset_core: usize,
    pub note: String,
}

impl Default for ChecklistLayout {
    fn default() -> Self {
        Self {
            verified_on_real_save: false,
            // 仅作结构化合成与可配置偏移起点：在真实存档上可通过本机校验工具微调核对。
            base_offset_core: 0,
            note: "已按 REPENTOGON EventCounter 枚举对齐 34 名角色 12 项通关标记偏移（可在本机真实存档复核）。".into(),
        }
    }
}

impl ChecklistLayout {
    /// 计算 `(character_id, mark_kind)` 在 Chunk 2 counters 数组中的逻辑索引。
    ///
    /// 该函数显式隔离 12 项标记，与成就数组（Chunk 1）完全独立。
    pub fn counter_index(&self, character_id: u32, mark: MarkKind) -> Option<usize> {
        let mark_offset = match mark {
            MarkKind::MomsHeart => 0,
            MarkKind::Isaac => 1,
            MarkKind::Satan => 2,
            MarkKind::BossRush => 3,
            MarkKind::BlueBaby => 4,
            MarkKind::Lamb => 5,
            MarkKind::MegaSatan => 6,
            MarkKind::Greedier => 7,
            MarkKind::Hush => 8,
            MarkKind::Delirium => 9,
            MarkKind::Mother => 10,
            MarkKind::Beast => 11,
            MarkKind::AllHard => return None,
        };
        if character_id >= 34 {
            return None;
        }
        let c = character_id as usize;
        let i = match (mark_offset, c) {
            (10, _) => 423 + c,
            (11, _) => 457 + c,
            (m, 0..=13) => [27, 41, 55, 69, 83, 97, 116, 130, 144, 173][m] + c,
            (9, 14) => 213,
            (m, 14) => 203 + m,
            (9, _) => 404 + c - 15,
            (m, _) => 214 + 19 * m + c - 15,
        };
        Some(self.base_offset_core + i)
    }
}

/// 从 Chunk 2（Event Counters）中按 REPENTOGON 枚举提取的关键统计数值。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveStats {
    pub mom_kills: u32,
    pub deaths: u32,
    pub angel_deals_taken: u32,
    pub devil_deals_taken: u32,
    pub shop_donation_coins: u32,
    pub greed_donation_coins: u32,
    pub eden_tokens: u32,
    pub win_streak: i32,
    pub negative_streak: u32,
    pub best_streak: u32,
    pub blue_baby_kills: u32,
    pub lamb_kills: u32,
    pub mega_satan_kills: u32,
    pub boss_rushes_cleared: u32,
}

impl SaveStats {
    pub const IDX_MOM_KILLS: usize = 1;
    pub const IDX_DEATHS: usize = 10;
    pub const IDX_ANGEL_DEALS: usize = 15;
    pub const IDX_DEVIL_DEALS: usize = 16;
    pub const IDX_SHOP_DONATION: usize = 20;
    pub const IDX_EDEN_TOKENS: usize = 21;
    pub const IDX_STREAK: usize = 22;
    pub const IDX_BEST_STREAK: usize = 23;
    pub const IDX_BLUE_BABY_KILLS: usize = 24;
    pub const IDX_LAMB_KILLS: usize = 25;
    pub const IDX_MEGA_SATAN_KILLS: usize = 26;
    pub const IDX_BOSS_RUSHES: usize = 111;
    pub const IDX_NEGATIVE_STREAK: usize = 113;
    pub const IDX_GREED_DONATION: usize = 115;

    pub fn from_counters(counters: &[u32], base_offset: usize) -> Self {
        let get = |idx: usize| counters.get(base_offset + idx).copied().unwrap_or(0);
        let raw_streak = get(Self::IDX_STREAK) as i32;
        let neg_streak = get(Self::IDX_NEGATIVE_STREAK);
        let win_streak = if raw_streak != 0 {
            raw_streak
        } else if neg_streak > 0 {
            -(neg_streak as i32)
        } else {
            0
        };
        Self {
            mom_kills: get(Self::IDX_MOM_KILLS),
            deaths: get(Self::IDX_DEATHS),
            angel_deals_taken: get(Self::IDX_ANGEL_DEALS),
            devil_deals_taken: get(Self::IDX_DEVIL_DEALS),
            shop_donation_coins: get(Self::IDX_SHOP_DONATION),
            greed_donation_coins: get(Self::IDX_GREED_DONATION),
            eden_tokens: get(Self::IDX_EDEN_TOKENS),
            win_streak,
            negative_streak: neg_streak,
            best_streak: get(Self::IDX_BEST_STREAK),
            blue_baby_kills: get(Self::IDX_BLUE_BABY_KILLS),
            lamb_kills: get(Self::IDX_LAMB_KILLS),
            mega_satan_kills: get(Self::IDX_MEGA_SATAN_KILLS),
            boss_rushes_cleared: get(Self::IDX_BOSS_RUSHES),
        }
    }
}

/// 单个 Chunk 的解析摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkSummary {
    pub chunk_type: u32,
    pub declared_size: u32,
    pub entry_count: u32,
    pub byte_offset: usize,
    pub body_offset: usize,
    pub body_len: usize,
}

/// 从存档副本中只读解析出的完整快照。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSnapshot {
    pub source: SaveSource,
    pub format_version: SaveFormatVersion,
    pub layout: SaveLayout,
    pub extras: BTreeMap<u32, Vec<u32>>,
    pub bestiary: BTreeMap<u32, BestiaryEntry>,
    pub file_size: usize,
    pub file_sha256: String,
    pub checksum_expected: u32,
    pub checksum_actual: u32,
    pub checksum_valid: bool,
    pub checklist_layout_verified: bool,
    pub chunks: Vec<ChunkSummary>,
    /// 已解锁成就编号集合（direct ID，对应 Chunk 1）。
    pub unlocked_achievements: BTreeSet<u32>,
    /// 图鉴已收集道具编号集合（direct ID，对应 Chunk 4）。
    pub collected_items: BTreeSet<u32>,
    /// 原始 Event Counters（Chunk 2）。
    pub event_counters: Vec<u32>,
    /// 从 Chunk 2 提取的关键统计数值（双捐款机/伊甸代币/连胜/击杀等）。
    pub stats: SaveStats,
    /// 已完成挑战编号集合（direct ID，对应 Chunk 7）。
    pub completed_challenges: BTreeSet<u32>,
    /// 按角色分别提取的通关标记（独立于 `unlocked_achievements`）。
    pub completion_marks: BTreeMap<u32, BTreeMap<MarkKind, MarkCompletion>>,
    /// 记录解析过程中遇到的兼容性提示（非致命）。
    pub warnings: Vec<String>,
}

impl SaveSnapshot {
    pub fn is_achievement_unlocked(&self, achievement_id: u32) -> bool {
        self.unlocked_achievements.contains(&achievement_id)
    }

    pub fn is_item_collected(&self, item_id: u32) -> bool {
        self.collected_items.contains(&item_id)
    }

    pub fn mark_for(&self, character_id: u32, mark: MarkKind) -> MarkCompletion {
        self.completion_marks
            .get(&character_id)
            .and_then(|m| m.get(&mark))
            .copied()
            .unwrap_or(MarkCompletion::NotBeaten)
    }

    pub fn has_all_hard_marks(&self, character_id: u32) -> bool {
        MarkKind::ALL_POST_IT
            .iter()
            .all(|&mark| self.mark_for(character_id, mark).is_hard())
    }
}

/// 只读读取文件副本并解析以撒存档。
pub fn parse_save_file(path: &Path, source: SaveSource) -> Result<SaveSnapshot> {
    parse_save_file_with_layout(path, source, &ChecklistLayout::default())
}

/// 使用自定义通关标记布局只读解析存档文件副本。
pub fn parse_save_file_with_layout(
    path: &Path,
    source: SaveSource,
    layout: &ChecklistLayout,
) -> Result<SaveSnapshot> {
    let bytes = fs::read(path).map_err(|e| AtlasError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    parse_save_bytes(&bytes, source, layout)
}

/// 解析内存中的存档副本字节（零写入，无副作用）。
pub fn parse_save_bytes(
    data: &[u8],
    source: SaveSource,
    layout: &ChecklistLayout,
) -> Result<SaveSnapshot> {
    let min_len = SAVE_HEADER_LEN + SAVE_CHECKSUM_LEN;
    if data.len() < min_len {
        return Err(AtlasError::SaveTooShort {
            actual: data.len(),
            expected: min_len,
        });
    }

    let file_sha256 = sha256_hex(data);
    let header_raw = &data[..SAVE_HEADER_LEN];
    let header_str = String::from_utf8_lossy(header_raw)
        .trim_end_matches(['\0', ' '])
        .to_string();
    let format_version = SaveFormatVersion::from_magic(&header_str)
        .ok_or(AtlasError::UnsupportedSaveHeader { header: header_str })?;

    let checksum_pos = data.len() - SAVE_CHECKSUM_LEN;
    let payload = &data[SAVE_HEADER_LEN..checksum_pos];
    let checksum_expected = read_u32_le(data, checksum_pos).unwrap_or(0);
    let checksum_actual = calc_afterbirth_checksum(payload);
    if checksum_expected != checksum_actual {
        return Err(AtlasError::ChecksumMismatch {
            expected: checksum_expected,
            actual: checksum_actual,
        });
    }

    let mut extras = BTreeMap::new();
    let mut bestiary = BTreeMap::new();
    let mut chunks = Vec::new();
    let mut unlocked_achievements = BTreeSet::new();
    let mut event_counters = Vec::new();
    let mut collected_items = BTreeSet::new();
    let mut completed_challenges = BTreeSet::new();
    let mut warnings = Vec::new();

    if !layout.verified_on_real_save {
        warnings.push(layout.note.clone());
    }

    let mut cursor = SAVE_HEADER_LEN + 4;
    while cursor + 12 <= checksum_pos {
        let chunk_type = read_u32_le(data, cursor).unwrap();
        let declared_size = read_u32_le(data, cursor + 4).unwrap();
        let entry_count = read_u32_le(data, cursor + 8).unwrap();
        let body_start = cursor + 12;

        // Chunk 1..10 按社区文档遵循固定元素字节宽度，忽略有时不可靠的 declared_size。
        let elem_size: Option<usize> = match chunk_type {
            1 | 4 | 5 | 6 | 7 | 10 | 12 => Some(1),
            2 | 3 | 8 | 9 => Some(4),
            11 => Some(0), // Bestiary 为变长结构，安全按 declared_size 跳过。
            _ => None,
        };

        let body_len = match elem_size {
            Some(0) => decode_bestiary(
                &data[body_start..checksum_pos],
                declared_size,
                entry_count,
                &mut bestiary,
            )?,
            Some(sz) => {
                (entry_count as usize)
                    .checked_mul(sz)
                    .ok_or(AtlasError::ChunkOutOfBounds {
                        chunk_type,
                        offset: body_start,
                        needed: usize::MAX,
                        remaining: checksum_pos - body_start,
                    })?
            }
            None => declared_size as usize,
        };

        if body_start + body_len > checksum_pos {
            return Err(AtlasError::ChunkOutOfBounds {
                chunk_type,
                offset: body_start,
                needed: body_len,
                remaining: checksum_pos - body_start,
            });
        }

        let body = &data[body_start..body_start + body_len];
        match chunk_type {
            1 => {
                // Chunk 1: Achievements（direct ID）
                for (idx, &flag) in body.iter().enumerate() {
                    if idx > 0 && flag != 0 {
                        unlocked_achievements.insert(idx as u32);
                    }
                }
            }
            2 => {
                // Chunk 2: Event Counters（含独立通关标记）
                event_counters.reserve(entry_count as usize);
                for i in 0..(entry_count as usize) {
                    event_counters.push(read_u32_le(body, i * 4).unwrap_or(0));
                }
            }
            4 => {
                // Chunk 4: Collectibles（direct ID）
                for (idx, &flag) in body.iter().enumerate() {
                    if idx > 0 && flag != 0 {
                        collected_items.insert(idx as u32);
                    }
                }
            }
            7 => {
                // Chunk 7: Challenges（direct ID）
                for (idx, &flag) in body.iter().enumerate() {
                    if idx > 0 && flag != 0 {
                        completed_challenges.insert(idx as u32);
                    }
                }
            }
            3 | 5 | 6 | 8 | 10 | 12 => {
                let values = if matches!(chunk_type, 3 | 8) {
                    body.chunks_exact(4)
                        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                        .collect()
                } else {
                    body.iter().map(|&b| b as u32).collect()
                };
                extras.insert(chunk_type, values);
            }
            _ => {}
        }

        chunks.push(ChunkSummary {
            chunk_type,
            declared_size,
            entry_count,
            byte_offset: cursor,
            body_offset: body_start,
            body_len,
        });

        cursor = body_start + body_len;
    }

    if ![1, 2, 4, 7]
        .iter()
        .all(|id| chunks.iter().any(|x| x.chunk_type == *id))
    {
        return Err(AtlasError::UnsupportedSaveHeader {
            header: "缺少必要数据块".into(),
        });
    }
    // 单独从 event_counters 提取通关标记，绝不与 unlocked_achievements 混算。
    let mut completion_marks = BTreeMap::new();
    for char_id in 0..34u32 {
        let mut marks = BTreeMap::new();
        for mark in MarkKind::ALL_POST_IT {
            let state = layout
                .counter_index(char_id, mark)
                .and_then(|i| event_counters.get(i).copied())
                .map(MarkCompletion::from_raw)
                .unwrap_or(MarkCompletion::NotBeaten);
            marks.insert(mark, state);
        }
        completion_marks.insert(char_id, marks);
    }

    let counts: Vec<_> = chunks.iter().map(|c| c.entry_count).collect();
    let valid = cursor + 4 == checksum_pos
        && chunks.iter().enumerate().all(|(i, c)| {
            c.chunk_type == i as u32 + 1
                && match c.chunk_type {
                    11 => true,
                    4..=7 | 10 => c.declared_size as usize == c.body_len * 4,
                    _ => c.declared_size as usize == c.body_len,
                }
        });
    let actual_layout = match (valid, format_version, counts.as_slice()) {
        (true, SaveFormatVersion::Repentance, [642, 523, 14, 733, 7, 104, 46, 27, 2, 80, 4]) => {
            SaveLayout::Plus09
        }
        (
            true,
            SaveFormatVersion::RepentancePlus,
            [642, 523, 14, 733, 7, 104, 46, 27, 2, 81, 4, 37],
        ) => SaveLayout::Plus10,
        (true, SaveFormatVersion::Repentance, [638, 496, 14, 733, 7, 104, 46, 27, 2, 80, 4]) => {
            SaveLayout::Rep09
        }
        _ => SaveLayout::ReadOnly,
    };
    if !actual_layout.writable() {
        warnings.push("普通忏悔或未核实的存档布局，仅允许只读分析".into());
    }
    let stats = SaveStats::from_counters(&event_counters, layout.base_offset_core);

    Ok(SaveSnapshot {
        source,
        format_version,
        layout: actual_layout,
        extras,
        bestiary,
        file_size: data.len(),
        file_sha256,
        checksum_expected,
        checksum_actual,
        checksum_valid: true,
        checklist_layout_verified: layout.verified_on_real_save,
        chunks,
        unlocked_achievements,
        collected_items,
        event_counters,
        stats,
        completed_challenges,
        completion_marks,
        warnings,
    })
}

fn read_u32_le(buf: &[u8], offset: usize) -> Option<u32> {
    let slice = buf.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// 合成测试存档构造器（仅生成虚构数据，绝不读取真实玩家存档）。
#[derive(Debug, Clone)]
pub struct SyntheticSaveSpec {
    pub format_version: SaveFormatVersion,
    pub achievement_slots: usize,
    pub unlocked_achievements: Vec<u32>,
    pub collectible_slots: usize,
    pub collected_items: Vec<u32>,
    pub challenge_slots: usize,
    pub completed_challenges: Vec<u32>,
    pub marks: Vec<(u32, MarkKind, MarkCompletion)>,
    pub stats: Option<SaveStats>,
    pub layout: ChecklistLayout,
}

impl Default for SyntheticSaveSpec {
    fn default() -> Self {
        Self {
            format_version: SaveFormatVersion::RepentancePlus,
            achievement_slots: 642,
            unlocked_achievements: Vec::new(),
            collectible_slots: 733,
            collected_items: Vec::new(),
            challenge_slots: 46,
            completed_challenges: Vec::new(),
            marks: Vec::new(),
            stats: None,
            layout: ChecklistLayout::default(),
        }
    }
}

/// 构建带有效 CRC32 校验和的合成 `.dat` 字节流。
pub fn build_synthetic_save(spec: &SyntheticSaveSpec) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&spec.format_version.magic_bytes());
    out.extend_from_slice(&[0; 4]);

    // Chunk 1: Achievements
    let mut ach = vec![0u8; spec.achievement_slots];
    for &id in &spec.unlocked_achievements {
        if id >= 1 && (id as usize) < ach.len() {
            ach[id as usize] = 1;
        }
    }
    push_chunk(&mut out, 1, ach.len() as u32, &ach);

    // Chunk 2: Event Counters（预留 34 * 12 = 408 项及关键统计）
    let mut counters = vec![0u32; 523 + spec.layout.base_offset_core];
    if let Some(st) = &spec.stats {
        let b = spec.layout.base_offset_core;
        counters[b + SaveStats::IDX_MOM_KILLS] = st.mom_kills;
        counters[b + SaveStats::IDX_DEATHS] = st.deaths;
        counters[b + SaveStats::IDX_ANGEL_DEALS] = st.angel_deals_taken;
        counters[b + SaveStats::IDX_DEVIL_DEALS] = st.devil_deals_taken;
        counters[b + SaveStats::IDX_SHOP_DONATION] = st.shop_donation_coins;
        counters[b + SaveStats::IDX_EDEN_TOKENS] = st.eden_tokens;
        counters[b + SaveStats::IDX_STREAK] = st.win_streak as u32;
        counters[b + SaveStats::IDX_BEST_STREAK] = st.best_streak;
        counters[b + SaveStats::IDX_BLUE_BABY_KILLS] = st.blue_baby_kills;
        counters[b + SaveStats::IDX_LAMB_KILLS] = st.lamb_kills;
        counters[b + SaveStats::IDX_MEGA_SATAN_KILLS] = st.mega_satan_kills;
        counters[b + SaveStats::IDX_BOSS_RUSHES] = st.boss_rushes_cleared;
        counters[b + SaveStats::IDX_NEGATIVE_STREAK] = st.negative_streak;
        counters[b + SaveStats::IDX_GREED_DONATION] = st.greed_donation_coins;
    }
    for &(char_id, mark, status) in &spec.marks {
        if let Some(idx) = spec.layout.counter_index(char_id, mark) {
            if idx < counters.len() {
                counters[idx] = match status {
                    MarkCompletion::NotBeaten => 0,
                    MarkCompletion::Normal => 1,
                    MarkCompletion::Hard => 2,
                };
            }
        }
    }
    let mut counters_bytes = Vec::with_capacity(counters.len() * 4);
    for v in &counters {
        counters_bytes.extend_from_slice(&v.to_le_bytes());
    }
    push_chunk(&mut out, 2, counters.len() as u32, &counters_bytes);

    // Chunk 3: Level Counters（空/最小）
    let lvl = vec![0u8; 4 * 14];
    push_chunk(&mut out, 3, 14, &lvl);

    // Chunk 4: Collectibles
    let mut items = vec![0u8; spec.collectible_slots];
    for &id in &spec.collected_items {
        if id >= 1 && (id as usize) < items.len() {
            items[id as usize] = 1;
        }
    }
    push_chunk(&mut out, 4, items.len() as u32, &items);

    // Chunk 5: MiniBoss
    let mini = vec![0u8; 1 * 7];
    push_chunk(&mut out, 5, mini.len() as u32, &mini);

    // Chunk 6: Boss
    let boss = vec![0u8; 1 * 104];
    push_chunk(&mut out, 6, boss.len() as u32, &boss);

    // Chunk 7: Challenges
    let mut ch = vec![0u8; spec.challenge_slots];
    for &id in &spec.completed_challenges {
        if id >= 1 && (id as usize) < ch.len() {
            ch[id as usize] = 1;
        }
    }
    push_chunk(&mut out, 7, ch.len() as u32, &ch);

    // Chunk 8: Cutscenes
    let cut = vec![0u8; 4 * 27];
    push_chunk(&mut out, 8, 27, &cut);

    // Chunk 9: GameSettings
    let gs = vec![0u8; 4 * 2];
    push_chunk(&mut out, 9, 2, &gs);

    // Chunk 10: SpecialSeeds
    let ten = spec.format_version == SaveFormatVersion::RepentancePlus;
    let seeds = vec![0u8; if ten { 81 } else { 80 }];
    push_chunk(&mut out, 10, seeds.len() as u32, &seeds);
    for word in [11u32, 0, 4, 4, 0, 2, 0, 3, 0, 1, 0] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    if ten {
        push_chunk(&mut out, 12, 37, &[0u8; 37]);
    }
    out.extend_from_slice(&0u32.to_le_bytes());

    let payload = &out[SAVE_HEADER_LEN..];
    let checksum = calc_afterbirth_checksum(payload);
    out.extend_from_slice(&checksum.to_le_bytes());
    out
}

fn push_chunk(out: &mut Vec<u8>, chunk_type: u32, entry_count: u32, body: &[u8]) {
    out.extend_from_slice(&chunk_type.to_le_bytes());
    let size = if matches!(chunk_type, 4..=7 | 10) {
        entry_count * 4
    } else {
        body.len() as u32
    };
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(body);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_synthetic_repentance_plus_save() {
        let mut spec = SyntheticSaveSpec::default();
        spec.unlocked_achievements = vec![29, 433, 491];
        spec.collected_items = vec![105, 118, 562];
        spec.completed_challenges = vec![1, 2];
        spec.marks = vec![
            (16, MarkKind::BossRush, MarkCompletion::Hard),
            // 故意不给里以撒(17)设置祸兽标记，仅解锁成就 491，验证两者完全独立！
        ];
        let bytes = build_synthetic_save(&spec);
        let snap = parse_save_bytes(&bytes, SaveSource::ExternalImported, &spec.layout).unwrap();

        assert_eq!(snap.format_version, SaveFormatVersion::RepentancePlus);
        assert!(snap.checksum_valid);
        assert!(snap.is_achievement_unlocked(433));
        assert!(snap.is_achievement_unlocked(491));
        assert!(!snap.is_achievement_unlocked(463));
        assert!(snap.is_item_collected(562));
        assert!(!snap.is_item_collected(689));
        assert_eq!(snap.mark_for(16, MarkKind::BossRush), MarkCompletion::Hard);
        assert_eq!(
            snap.mark_for(17, MarkKind::Beast),
            MarkCompletion::NotBeaten
        );
    }

    #[test]
    fn rejects_corrupted_checksum() {
        let mut bytes = build_synthetic_save(&SyntheticSaveSpec::default());
        bytes[SAVE_HEADER_LEN + 20] ^= 0xFF;
        let err = parse_save_bytes(
            &bytes,
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )
        .unwrap_err();
        assert!(matches!(err, AtlasError::ChecksumMismatch { .. }));
    }

    #[test]
    fn rejects_bad_magic_header() {
        let mut bytes = build_synthetic_save(&SyntheticSaveSpec::default());
        bytes[..14].copy_from_slice(b"NOT_AN_ISAAC_!");
        let err = parse_save_bytes(
            &bytes,
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )
        .unwrap_err();
        assert!(matches!(err, AtlasError::UnsupportedSaveHeader { .. }));
    }

    #[test]
    fn read_only_file_parse_keeps_bytes_identical() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("rep+persistentgamedata1.dat");
        let bytes = build_synthetic_save(&SyntheticSaveSpec::default());
        fs::write(&path, &bytes).unwrap();
        let before = sha256_hex(&fs::read(&path).unwrap());

        let snap = parse_save_file(&path, SaveSource::LocalNoCloud).unwrap();
        let after = sha256_hex(&fs::read(&path).unwrap());

        assert_eq!(before, after);
        assert_eq!(snap.file_sha256, before);
    }
}
