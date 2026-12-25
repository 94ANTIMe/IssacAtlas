//! 安全存档编辑 · 一致性检查、变长图鉴写入与版本快照。
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::challenges::CHALLENGES;
use crate::checksum::{calc_afterbirth_checksum, sha256_hex, SAVE_CHECKSUM_LEN, SAVE_HEADER_LEN};
use crate::error::{AtlasError, Result};
use crate::model::{Catalog, MarkKind, SaveSource};
use crate::save_parser::{
    parse_save_bytes, ChecklistLayout, MarkCompletion, SaveSnapshot, SaveStats,
};

/// 快捷修改器的一键预设。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorPreset {
    /// 解锁全部 34 名表/里角色对应成就。
    UnlockAllCharacters,
    /// 商店捐款机 999、贪婪捐款机 999、伊甸代币补至至少 100。
    MaxDonationMachines,
    /// Dead God 满进度体验档（全成就、全图鉴收集、全 45 挑战、全 34×12 困难红标、双捐款机 999）。
    DeadGodTestSave,
}

impl EditorPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UnlockAllCharacters => "解锁全部 34 角色",
            Self::MaxDonationMachines => "双捐款机拉满 (999) + 伊甸币 100",
            Self::DeadGodTestSave => "Dead God 满进度体验档",
        }
    }

    pub fn desc_zh(self) -> &'static str {
        match self {
            Self::UnlockAllCharacters => "仅勾选 34 名表/里角色的解锁成就，保留其他进度不变。",
            Self::MaxDonationMachines => "商店 999（防炸机）、贪婪 999、伊甸代币补齐到至少 100。",
            Self::DeadGodTestSave => "解锁全 641 成就、点亮全 717 图鉴、完成 45 挑战与全部 408 项困难红标（建议另存到 2/3 号槽位）。",
        }
    }
}

/// 待应用的存档增量补丁（所有字段均可独立叠加，空则不做任何修改）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SavePatch {
    pub counters: BTreeMap<u32, u32>,
    #[serde(with = "pairs")]
    pub extra: BTreeMap<(u32, u32), u32>,
    #[serde(with = "pairs")]
    pub monsters: BTreeMap<(u32, u32), u32>,
    /// Chunk 1：成就开关（direct ID -> true/false）
    pub achievements: BTreeMap<u32, bool>,
    /// Chunk 4：图鉴已收集道具开关（direct ID -> true/false）
    pub collected_items: BTreeMap<u32, bool>,
    /// Chunk 7：挑战完成状态（1..=45 -> true/false）
    pub completed_challenges: BTreeMap<u32, bool>,
    /// Chunk 2：角色通关标记（(char_id, MarkKind) -> NotBeaten/Normal/Hard）
    #[serde(with = "pairs")]
    pub marks: BTreeMap<(u32, MarkKind), MarkCompletion>,
    /// Chunk 2 [20]：商店捐款机（安全限幅 0..=999）
    pub shop_donation_coins: Option<u32>,
    /// Chunk 2 [115]：贪婪捐款机（限幅 0..=1000）
    pub greed_donation_coins: Option<u32>,
    /// Chunk 2 [21]：伊甸代币
    pub eden_tokens: Option<u32>,
    /// Chunk 2 [22]/[113]：当前连胜
    pub win_streak: Option<i32>,
    /// Chunk 2 [23]：历史最高连胜
    pub best_streak: Option<u32>,
}

impl SavePatch {
    pub fn is_empty(&self) -> bool {
        self.counters.is_empty()
            && self.extra.is_empty()
            && self.monsters.is_empty()
            && self.achievements.is_empty()
            && self.collected_items.is_empty()
            && self.completed_challenges.is_empty()
            && self.marks.is_empty()
            && self.shop_donation_coins.is_none()
            && self.greed_donation_coins.is_none()
            && self.eden_tokens.is_none()
            && self.win_streak.is_none()
            && self.best_streak.is_none()
    }

    pub fn change_count(&self) -> usize {
        let mut n = self.extra.len()
            + self.monsters.len()
            + self.counters.len()
            + self.achievements.len()
            + self.collected_items.len()
            + self.completed_challenges.len()
            + self.marks.len();
        if self.shop_donation_coins.is_some() {
            n += 1;
        }
        if self.greed_donation_coins.is_some() {
            n += 1;
        }
        if self.eden_tokens.is_some() {
            n += 1;
        }
        if self.win_streak.is_some() {
            n += 1;
        }
        if self.best_streak.is_some() {
            n += 1;
        }
        n
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// 生成供界面预览的中文改动摘要列表。
    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (label, n) in [
            ("事件计数", self.counters.len()),
            ("扩展记录", self.extra.len()),
            ("怪物记录", self.monsters.len()),
        ] {
            if n > 0 {
                lines.push(format!("{label} × {n}"));
            }
        }
        if !self.marks.is_empty() {
            lines.push(format!("角色通关标记：{} 项", self.marks.len()));
        }
        if !self.counters.is_empty()
            && self.extra.is_empty()
            && self.monsters.is_empty()
            && self.achievements.is_empty()
        {
            let on = self.achievements.values().filter(|&&v| v).count();
            let off = self.achievements.len() - on;
            lines.push(format!("成就状态：解锁 +{on} / 取消 -{off}"));
        }
        if !self.collected_items.is_empty() {
            let on = self.collected_items.values().filter(|&&v| v).count();
            let off = self.collected_items.len() - on;
            lines.push(format!("图鉴收集：点亮 +{on} / 取消 -{off}"));
        }
        if !self.completed_challenges.is_empty() {
            let on = self.completed_challenges.values().filter(|&&v| v).count();
            let off = self.completed_challenges.len() - on;
            lines.push(format!("45 项挑战：完成 +{on} / 重置 -{off}"));
        }
        if let Some(v) = self.shop_donation_coins {
            lines.push(format!("商店捐款机 → {} 金币", v.min(999)));
        }
        if let Some(v) = self.greed_donation_coins {
            lines.push(format!("贪婪捐款机 → {} 金币", v.min(1000)));
        }
        if let Some(v) = self.eden_tokens {
            lines.push(format!("伊甸代币 → {v}"));
        }
        if let Some(v) = self.win_streak {
            lines.push(format!("当前连胜 → {v}"));
        }
        if let Some(v) = self.best_streak {
            lines.push(format!("最高连胜 → {v}"));
        }
        lines
    }
}

/// 原地补丁应用完成后的摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchApplySummary {
    pub applied_achievements: usize,
    pub applied_items: usize,
    pub applied_challenges: usize,
    pub applied_marks: usize,
    pub applied_counters: usize,
    pub new_checksum: u32,
    pub new_sha256: String,
}

/// 基于当前存档和预设类型生成补丁（不会修改未涉及字段）。
pub fn build_preset_patch(
    preset: EditorPreset,
    catalog: &Catalog,
    current: &SaveSnapshot,
) -> SavePatch {
    let mut patch = SavePatch::default();
    match preset {
        EditorPreset::UnlockAllCharacters => {
            for ch in &catalog.characters {
                if let Some(aid) = ch.unlock_achievement_id {
                    if !current.is_achievement_unlocked(aid) {
                        patch.achievements.insert(aid, true);
                    }
                }
            }
        }
        EditorPreset::MaxDonationMachines => {
            patch.shop_donation_coins = Some(999);
            patch.greed_donation_coins = Some(999);
            if current.stats.eden_tokens < 100 {
                patch.eden_tokens = Some(100);
            }
        }
        EditorPreset::DeadGodTestSave => {
            for ach in &catalog.achievements {
                if !current.is_achievement_unlocked(ach.id) {
                    patch.achievements.insert(ach.id, true);
                }
            }
            for item in &catalog.items {
                if !current.is_item_collected(item.id) {
                    patch.collected_items.insert(item.id, true);
                }
            }
            for ch in CHALLENGES {
                if !current.completed_challenges.contains(&ch.id) {
                    patch.completed_challenges.insert(ch.id, true);
                }
            }
            for cid in 0..34u32 {
                for mark in MarkKind::ALL_POST_IT {
                    if current.mark_for(cid, mark) != MarkCompletion::Hard {
                        patch.marks.insert((cid, mark), MarkCompletion::Hard);
                    }
                }
            }
            patch.shop_donation_coins = Some(999);
            patch.greed_donation_coins = Some(999);
            if current.stats.eden_tokens < 100 {
                patch.eden_tokens = Some(100);
            }
        }
    }
    patch
}

/// 在内存中执行严格原地字节补丁，重算 CRC32 并进行完整回读二次验证。
pub fn apply_save_patch_bytes(
    original: &[u8],
    patch: &SavePatch,
    layout: &ChecklistLayout,
) -> Result<(Vec<u8>, PatchApplySummary)> {
    // 1. 先验证原文件结构与 CRC32
    let snap = parse_save_bytes(original, SaveSource::ExternalImported, layout)?;
    crate::workbench::validate_patch(&snap, patch, layout)?;
    let mut out = original.to_vec();

    let chunk_1 = snap.chunks.iter().find(|c| c.chunk_type == 1);
    let chunk_2 = snap.chunks.iter().find(|c| c.chunk_type == 2);
    let chunk_4 = snap.chunks.iter().find(|c| c.chunk_type == 4);
    let chunk_7 = snap.chunks.iter().find(|c| c.chunk_type == 7);

    let mut applied_achievements = 0usize;
    let mut applied_items = 0usize;
    let mut applied_challenges = 0usize;
    let mut applied_marks = 0usize;
    let mut applied_counters = 0usize;

    // 2. Chunk 1: Achievements (1 byte per entry)
    if let Some(c1) = chunk_1 {
        for (&ach_id, &unlock) in &patch.achievements {
            let idx = ach_id as usize;
            if idx > 0 && idx < c1.body_len {
                out[c1.body_offset + idx] = u8::from(unlock);
                applied_achievements += 1;
            }
        }
    }

    // 3. Chunk 4: Collectibles (1 byte per entry)
    if let Some(c4) = chunk_4 {
        for (&item_id, &collected) in &patch.collected_items {
            let idx = item_id as usize;
            if idx > 0 && idx < c4.body_len {
                out[c4.body_offset + idx] = u8::from(collected);
                applied_items += 1;
            }
        }
    }

    // 4. Chunk 7: Challenges (1 byte per entry)
    if let Some(c7) = chunk_7 {
        for (&ch_id, &done) in &patch.completed_challenges {
            let idx = ch_id as usize;
            if idx > 0 && idx < c7.body_len {
                out[c7.body_offset + idx] = u8::from(done);
                applied_challenges += 1;
            }
        }
    }

    // 5. Chunk 2: Event Counters (4 bytes LE per entry)
    if let Some(c2) = chunk_2 {
        let entry_cap = c2.body_len / 4;
        let write_u32 = |buf: &mut [u8], idx: usize, val: u32| -> bool {
            if idx < entry_cap {
                let pos = c2.body_offset + idx * 4;
                buf[pos..pos + 4].copy_from_slice(&val.to_le_bytes());
                true
            } else {
                false
            }
        };

        for (&(char_id, mark), &status) in &patch.marks {
            if let Some(idx) = layout.counter_index(char_id, mark) {
                let raw = match status {
                    MarkCompletion::NotBeaten => 0,
                    MarkCompletion::Normal => 1,
                    MarkCompletion::Hard => 2,
                };
                if write_u32(&mut out, idx, (snap.event_counters[idx] & !3) | raw) {
                    applied_marks += 1;
                }
            }
        }

        let b = layout.base_offset_core;
        if let Some(v) = patch.shop_donation_coins {
            if write_u32(&mut out, b + SaveStats::IDX_SHOP_DONATION, v.min(999)) {
                applied_counters += 1;
            }
        }
        if let Some(v) = patch.greed_donation_coins {
            if write_u32(&mut out, b + SaveStats::IDX_GREED_DONATION, v.min(1000)) {
                applied_counters += 1;
            }
        }
        if let Some(v) = patch.eden_tokens {
            if write_u32(&mut out, b + SaveStats::IDX_EDEN_TOKENS, v) {
                applied_counters += 1;
            }
        }
        if let Some(v) = patch.win_streak {
            let ok_main = write_u32(&mut out, b + SaveStats::IDX_STREAK, v as u32);
            let neg = if v < 0 { v.unsigned_abs() } else { 0 };
            let _ = write_u32(&mut out, b + SaveStats::IDX_NEGATIVE_STREAK, neg);
            if ok_main {
                applied_counters += 1;
            }
        }
        if let Some(v) = patch.best_streak {
            if write_u32(&mut out, b + SaveStats::IDX_BEST_STREAK, v) {
                applied_counters += 1;
            }
        }
    }

    for (&index, &value) in &patch.counters {
        let start = chunk_2.unwrap().body_offset + 4 * index as usize;
        out[start..start + 4].copy_from_slice(&value.to_le_bytes());
        applied_counters += 1;
    }
    for (&(kind, index), &value) in &patch.extra {
        let block = snap.chunks.iter().find(|c| c.chunk_type == kind).unwrap();
        let width = if matches!(kind, 3 | 8) { 4 } else { 1 };
        let start = block.body_offset + width * index as usize;
        out[start..start + width].copy_from_slice(&value.to_le_bytes()[..width]);
        applied_counters += 1;
    }
    if !patch.monsters.is_empty() {
        let block = &snap.chunks[10];
        let mut pos = block.body_offset;
        let mut body = Vec::new();
        for section in [4u32, 2, 3, 1] {
            let bytes =
                u32::from_le_bytes(original[pos + 4..pos + 8].try_into().unwrap()) as usize * 2;
            let mut segment = original[pos + 8..pos + 8 + bytes].to_vec();
            pos += 8 + bytes;
            let mut changes: BTreeMap<u32, u32> = patch
                .monsters
                .iter()
                .filter_map(|(&(k, j), &v)| (j == section).then_some((k, v)))
                .collect();
            for record in segment.chunks_exact_mut(8) {
                let key = u32::from_le_bytes(record[..4].try_into().unwrap());
                if let Some(value) = changes.remove(&key) {
                    record[4..].copy_from_slice(&value.to_le_bytes());
                }
            }
            for (key, value) in changes {
                if value > 0 {
                    segment.extend_from_slice(&key.to_le_bytes());
                    segment.extend_from_slice(&value.to_le_bytes());
                }
            }
            body.extend_from_slice(&section.to_le_bytes());
            body.extend_from_slice(&(segment.len() as u32 / 2).to_le_bytes());
            body.extend(segment);
        }
        out[block.byte_offset + 4..block.byte_offset + 8]
            .copy_from_slice(&((body.len() as u32 - 32) / 2).to_le_bytes());
        out.splice(block.body_offset..pos, body);
    }
    // 6. 重算末尾 4 字节 CRC32 校验和
    let checksum_pos = out.len() - SAVE_CHECKSUM_LEN;
    let new_checksum = calc_afterbirth_checksum(&out[SAVE_HEADER_LEN..checksum_pos]);
    out[checksum_pos..].copy_from_slice(&new_checksum.to_le_bytes());

    // 7. 二次完整解析回读自检（若校验或 Chunk 结构异常立即报错，绝不返回损坏字节）
    let verified = parse_save_bytes(&out, SaveSource::ExternalImported, layout)?;
    let mismatch = patch
        .achievements
        .iter()
        .any(|(k, v)| verified.unlocked_achievements.contains(k) != *v)
        || patch
            .collected_items
            .iter()
            .any(|(k, v)| verified.collected_items.contains(k) != *v)
        || patch
            .completed_challenges
            .iter()
            .any(|(k, v)| verified.completed_challenges.contains(k) != *v)
        || patch
            .marks
            .iter()
            .any(|(&(cid, m), &v)| verified.mark_for(cid, m) != v)
        || patch
            .counters
            .iter()
            .any(|(&k, &v)| verified.event_counters.get(k as usize) != Some(&v))
        || patch.extra.iter().any(|(&(c, k), &v)| {
            verified
                .extras
                .get(&c)
                .and_then(|rows| rows.get(k as usize))
                != Some(&v)
        });
    if mismatch
        || !verified.checksum_valid
        || verified.layout != snap.layout
        || (patch.monsters.is_empty() && verified.file_size != original.len())
        || patch.monsters.iter().any(|(&(k, j), &v)| {
            verified
                .bestiary
                .get(&k)
                .map_or(0, |e| e.values[j as usize - 1])
                != v
        })
    {
        return Err(AtlasError::Other(
            "补丁回读校验异常：文件长度或校验和不符合预期".into(),
        ));
    }

    Ok((
        out,
        PatchApplySummary {
            applied_achievements,
            applied_items,
            applied_challenges,
            applied_marks,
            applied_counters,
            new_checksum,
            new_sha256: verified.file_sha256,
        },
    ))
}

/// 备份记录元数据（持久化于 `%LOCALAPPDATA%\IsaacAtlas\backups\backups_index.json`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    pub id: String,
    pub created_unix_secs: u64,
    pub created_label: String,
    pub source_filename: String,
    pub source_path: PathBuf,
    pub backup_path: PathBuf,
    pub file_size: u64,
    pub sha256: String,
    pub note: String,
    #[serde(default)]
    pub automatic: bool,
    #[serde(default)]
    pub pinned: bool,
}

fn backups_index_path(backups_dir: &Path) -> PathBuf {
    backups_dir.join("backups_index.json")
}

fn now_unix_and_label() -> (u64, String) {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs();
    let millis = dur.subsec_millis();
    // 简洁 UTC+8 近似人类可读时间戳（避免引入 chrono 外部依赖）
    let local_secs = secs + 8 * 3600;
    let days = local_secs / 86_400;
    let rem = local_secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    let (year, month, day) = civil_from_days(days as i64);
    let label = format!("{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02}");
    (secs * 1000 + u64::from(millis), label)
}

/// Howard Hinnant 算法：从 Unix 天数转换为公历 (年, 月, 日)。
pub(crate) fn civil_from_days(days_since_epoch: i64) -> (i32, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m as u32, d as u32)
}

/// 读取现有备份列表（按时间倒序，自动过滤已被手动删掉的文件）。
pub fn list_backups(backups_dir: &Path) -> Vec<BackupRecord> {
    let index = backups_index_path(backups_dir);
    let mut records: Vec<BackupRecord> = fs::read_to_string(&index)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    records.retain(|r| r.backup_path.is_file());
    records.sort_by(|a, b| b.created_unix_secs.cmp(&a.created_unix_secs));
    records
}

fn save_backups_index(backups_dir: &Path, records: &[BackupRecord]) -> Result<()> {
    fs::create_dir_all(backups_dir).map_err(|e| AtlasError::Io {
        path: backups_dir.to_path_buf(),
        source: e,
    })?;
    let body = serde_json::to_string_pretty(records)?;
    crate::workbench::replace_verified(&backups_index_path(backups_dir), body.as_bytes(), None)
}

/// 对指定 `.dat` 存档创建带时间戳的完整备份快照。
pub fn create_backup(source_path: &Path, backups_dir: &Path, note: &str) -> Result<BackupRecord> {
    snapshot_file(source_path, backups_dir, note, false)
}
pub fn snapshot_file(
    source_path: &Path,
    backups_dir: &Path,
    note: &str,
    automatic: bool,
) -> Result<BackupRecord> {
    let bytes = fs::read(source_path).map_err(|e| AtlasError::Io {
        path: source_path.to_path_buf(),
        source: e,
    })?;
    fs::create_dir_all(backups_dir).map_err(|e| AtlasError::Io {
        path: backups_dir.to_path_buf(),
        source: e,
    })?;

    let (ts_ms, created_label) = now_unix_and_label();
    let filename = source_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("save.dat")
        .to_string();
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("save");
    let mut records = checked_index(backups_dir)?;
    if automatic {
        parse_save_bytes(
            &bytes,
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )?;
        let hash = sha256_hex(&bytes);
        if let Some(old) = records.iter().find(|r| {
            r.automatic
                && r.source_path == source_path
                && r.sha256 == hash
                && crate::workbench::disk_hash(&r.backup_path).ok().as_ref() == Some(&hash)
        }) {
            return Ok(old.clone());
        }
    }
    let id = format!("{stem}_{ts_ms}_{}", crate::workbench::unique_id());
    let backup_path = backups_dir.join(format!("{id}.dat"));
    crate::workbench::replace_verified(&backup_path, &bytes, Some(""))?;

    let record = BackupRecord {
        id,
        created_unix_secs: ts_ms / 1000,
        created_label,
        source_filename: filename,
        source_path: source_path.to_path_buf(),
        backup_path,
        file_size: bytes.len() as u64,
        sha256: sha256_hex(&bytes),
        note: note.to_string(),
        automatic,
        pinned: false,
    };

    records.insert(0, record.clone());
    let mut older = Vec::new();
    let mut count = 0;
    if automatic {
        records.retain(|r| {
            if r.source_path == source_path && r.automatic && !r.pinned {
                count += 1;
                if count > 50 {
                    older.push(r.clone());
                    return false;
                }
            }
            true
        });
    }
    save_backups_index(backups_dir, &records)?;
    for r in older {
        if owned(&r, backups_dir) {
            let _ = fs::remove_file(r.backup_path);
        }
    }
    Ok(record)
}

/// 将已校验的存档字节原子写入目标路径（目标已存在时自动先备份）。
pub fn backup_and_write_save_atomic(
    target_path: &Path,
    patched_bytes: &[u8],
    backups_dir: &Path,
    note: &str,
) -> Result<Option<BackupRecord>> {
    let hash = crate::workbench::disk_hash(target_path)?;
    write_checked(target_path, patched_bytes, backups_dir, note, &hash)
}
pub fn write_checked(
    target_path: &Path,
    patched_bytes: &[u8],
    backups_dir: &Path,
    note: &str,
    expected: &str,
) -> Result<Option<BackupRecord>> {
    let snap = parse_save_bytes(
        patched_bytes,
        SaveSource::ExternalImported,
        &ChecklistLayout::default(),
    )?;
    if !snap.layout.writable() {
        return Err(AtlasError::Other("不支持该版本的写入".into()));
    }
    if crate::workbench::disk_hash(target_path)? != expected {
        return Err(AtlasError::Other(
            "目标文件已经变化，请重新加载并预览".into(),
        ));
    }
    let backup = if !expected.is_empty() {
        let old = crate::parse_save_file(target_path, SaveSource::ExternalImported)?;
        if old.layout != snap.layout {
            return Err(AtlasError::Other(
                "不允许跨布局覆盖存档，请另存为新文件".into(),
            ));
        }
        let r = create_backup(target_path, backups_dir, note)?;
        if r.sha256 != expected {
            return Err(AtlasError::Other("备份时源文件发生变化，已中止".into()));
        }
        Some(r)
    } else {
        None
    };
    crate::workbench::replace_verified(target_path, patched_bytes, Some(expected))?;
    Ok(backup)
}
fn owned(r: &BackupRecord, dir: &Path) -> bool {
    r.backup_path.parent() == Some(dir)
        && r.backup_path
            .file_name()
            .is_some_and(|f| f == std::ffi::OsStr::new(&format!("{}.dat", r.id)))
}
fn checked_index(dir: &Path) -> Result<Vec<BackupRecord>> {
    let path = backups_index_path(dir);
    if path.exists() {
        let data = fs::read(&path).map_err(|source| AtlasError::Io { path, source })?;
        let _: Vec<BackupRecord> = serde_json::from_slice(&data)?;
    }
    Ok(list_backups(dir))
}
pub fn pin_backup(dir: &Path, id: &str) -> Result<()> {
    let mut records = checked_index(dir)?;
    let rec = records
        .iter_mut()
        .find(|r| r.id == id)
        .ok_or_else(|| AtlasError::Other("备份已失效".into()))?;
    rec.pinned = !rec.pinned;
    save_backups_index(dir, &records)
}

/// 一键恢复指定备份至目标路径（恢复前会自动给当前文件留一份回滚保护备份）。
pub fn restore_backup(
    record: &BackupRecord,
    target_path: &Path,
    backups_dir: &Path,
) -> Result<Option<BackupRecord>> {
    let bytes = fs::read(&record.backup_path).map_err(|e| AtlasError::Io {
        path: record.backup_path.clone(),
        source: e,
    })?;
    if sha256_hex(&bytes) != record.sha256 {
        return Err(AtlasError::Other("备份内容已变更，拒绝恢复".into()));
    }
    backup_and_write_save_atomic(
        target_path,
        &bytes,
        backups_dir,
        &format!("恢复备份 {} 前的自动保护快照", record.created_label),
    )
}

/// 删除单条备份及其 `.dat` 文件。
pub fn delete_backup(backup_id: &str, backups_dir: &Path) -> Result<()> {
    let mut records = list_backups(backups_dir);
    if let Some(pos) = records.iter().position(|r| r.id == backup_id) {
        let rec = records.remove(pos);
        if owned(&rec, backups_dir) && rec.backup_path.is_file() {
            fs::remove_file(&rec.backup_path).map_err(|source| AtlasError::Io {
                path: rec.backup_path,
                source,
            })?;
        }
        save_backups_index(backups_dir, &records)?;
    }
    Ok(())
}

/// 将源存档克隆到目标槽位路径（如目标槽位已有档，会先自动备份）。
pub fn clone_save_to_path(
    source_path: &Path,
    target_path: &Path,
    backups_dir: &Path,
    note: &str,
) -> Result<Option<BackupRecord>> {
    let bytes = fs::read(source_path).map_err(|e| AtlasError::Io {
        path: source_path.to_path_buf(),
        source: e,
    })?;
    backup_and_write_save_atomic(target_path, &bytes, backups_dir, note)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_store::load_embedded_catalog;
    use crate::save_parser::{build_synthetic_save, SyntheticSaveSpec};

    #[test]
    fn in_place_patch_preserves_length_and_roundtrips_all_fields() {
        let mut spec = SyntheticSaveSpec::default();
        spec.unlocked_achievements = vec![29];
        spec.collected_items = vec![105];
        spec.completed_challenges = vec![1];
        let orig = build_synthetic_save(&spec);

        // 使用完整的 10R 结构，校验未修改的怪物图鉴、访问记录和加载计数。
        let tail_payload = orig[orig.len() - 4 - 97..orig.len() - 4].to_vec();

        let mut patch = SavePatch::default();
        patch.achievements.insert(491, true);
        patch.achievements.insert(29, false);
        patch.collected_items.insert(331, true);
        patch.completed_challenges.insert(2, true);
        patch.completed_challenges.insert(39, true);
        patch
            .marks
            .insert((17, MarkKind::Beast), MarkCompletion::Hard);
        patch
            .marks
            .insert((0, MarkKind::Mother), MarkCompletion::Normal);
        patch.shop_donation_coins = Some(1234); // 应自动限幅为 999
        patch.greed_donation_coins = Some(999);
        patch.eden_tokens = Some(77);
        patch.win_streak = Some(12);
        patch.best_streak = Some(25);

        let layout = ChecklistLayout::default();
        let (patched, summary) = apply_save_patch_bytes(&orig, &patch, &layout).unwrap();

        assert_eq!(patched.len(), orig.len());
        // 验证 Chunk 11 原始字节完全未被触碰
        let orig_tail_start = orig.len() - SAVE_CHECKSUM_LEN - tail_payload.len();
        assert_eq!(
            &patched[orig_tail_start..patched.len() - SAVE_CHECKSUM_LEN],
            tail_payload.as_slice()
        );
        assert_eq!(summary.applied_achievements, 2);
        assert_eq!(summary.applied_items, 1);
        assert_eq!(summary.applied_challenges, 2);
        assert_eq!(summary.applied_marks, 2);
        assert_eq!(summary.applied_counters, 5);

        let snap = parse_save_bytes(&patched, SaveSource::ExternalImported, &layout).unwrap();
        assert!(snap.checksum_valid);
        assert!(snap.is_achievement_unlocked(491));
        assert!(!snap.is_achievement_unlocked(29));
        assert!(snap.is_item_collected(331));
        assert!(snap.completed_challenges.contains(&2));
        assert!(snap.completed_challenges.contains(&39));
        assert_eq!(snap.mark_for(17, MarkKind::Beast), MarkCompletion::Hard);
        assert_eq!(snap.mark_for(0, MarkKind::Mother), MarkCompletion::Normal);
        assert_eq!(snap.stats.shop_donation_coins, 999);
        assert_eq!(snap.stats.greed_donation_coins, 999);
        assert_eq!(snap.stats.eden_tokens, 77);
        assert_eq!(snap.stats.win_streak, 12);
        assert_eq!(snap.stats.best_streak, 25);
    }

    #[test]
    fn dead_god_preset_and_atomic_backup_restore_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let save_path = tmp.path().join("rep+persistentgamedata1.dat");
        let backups = tmp.path().join("backups");

        let orig = build_synthetic_save(&SyntheticSaveSpec::default());
        fs::write(&save_path, &orig).unwrap();
        let orig_sha = sha256_hex(&orig);

        let catalog = load_embedded_catalog().unwrap();
        let layout = ChecklistLayout::default();
        let snap = parse_save_bytes(&orig, SaveSource::LocalNoCloud, &layout).unwrap();
        let preset = build_preset_patch(EditorPreset::DeadGodTestSave, &catalog, &snap);
        let (patched, _) = apply_save_patch_bytes(&orig, &preset, &layout).unwrap();

        let backup =
            backup_and_write_save_atomic(&save_path, &patched, &backups, "单元测试 DeadGod")
                .unwrap()
                .expect("已有目标文件时必须自动生成备份");
        assert_eq!(backup.sha256, orig_sha);

        let after_patch = parse_save_bytes(
            &fs::read(&save_path).unwrap(),
            SaveSource::LocalNoCloud,
            &layout,
        )
        .unwrap();
        assert_eq!(after_patch.completed_challenges.len(), 45);
        assert_eq!(after_patch.stats.shop_donation_coins, 999);
        assert!(after_patch.has_all_hard_marks(0));
        assert!(after_patch.has_all_hard_marks(33));

        // 一键恢复后 SHA-256 应完全回到原文件
        restore_backup(&backup, &save_path, &backups).unwrap();
        let restored_sha = sha256_hex(&fs::read(&save_path).unwrap());
        assert_eq!(restored_sha, orig_sha);
    }
}

mod pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;
    pub fn serialize<S: Serializer, K: Serialize, V: Serialize>(
        m: &BTreeMap<K, V>,
        s: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        m.iter().collect::<Vec<_>>().serialize(s)
    }
    pub fn deserialize<
        'de,
        D: Deserializer<'de>,
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
    >(
        d: D,
    ) -> std::result::Result<BTreeMap<K, V>, D::Error> {
        let mut map = BTreeMap::new();
        for (k, v) in Vec::<(K, V)>::deserialize(d)? {
            if map.insert(k, v).is_some() {
                return Err(serde::de::Error::custom("重复字段"));
            }
        }
        Ok(map)
    }
}
