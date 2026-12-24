//! 本局进度战报（增量 Diff）、历史时间线持久化与双存档 PK 对比引擎。

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::analyzer::AnalysisReport;
use crate::challenges::CHALLENGES;
use crate::model::{Catalog, ItemState, MarkKind};
use crate::save_editor::civil_from_days;
use crate::save_parser::{MarkCompletion, SaveSnapshot};

/// 同一存档先后两次快照之间的“本局收获战报”。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecapDiff {
    pub prev_sha256: String,
    pub curr_sha256: String,
    pub captured_label: String,
    pub new_achievements: Vec<(u32, String)>,
    pub new_collected_items: Vec<(u32, String, Option<u8>)>,
    pub new_marks: Vec<(u32, String, MarkKind, MarkCompletion)>,
    pub new_challenges: Vec<(u32, String)>,
    pub shop_donation_delta: i64,
    pub greed_donation_delta: i64,
    pub eden_token_delta: i64,
    pub streak_delta: i64,
}

impl RunRecapDiff {
    pub fn is_empty(&self) -> bool {
        self.new_achievements.is_empty()
            && self.new_collected_items.is_empty()
            && self.new_marks.is_empty()
            && self.new_challenges.is_empty()
            && self.shop_donation_delta == 0
            && self.greed_donation_delta == 0
            && self.eden_token_delta == 0
            && self.streak_delta == 0
    }

    pub fn headline_zh(&self) -> String {
        let mut parts = Vec::new();
        if !self.new_marks.is_empty() {
            parts.push(format!("新增 {} 项通关标记", self.new_marks.len()));
        }
        if !self.new_achievements.is_empty() {
            parts.push(format!("解锁 {} 项成就", self.new_achievements.len()));
        }
        if !self.new_collected_items.is_empty() {
            parts.push(format!("收集 {} 件新道具", self.new_collected_items.len()));
        }
        if !self.new_challenges.is_empty() {
            parts.push(format!("完成 {} 项挑战", self.new_challenges.len()));
        }
        if self.shop_donation_delta != 0 {
            parts.push(format!("商店捐款 {:+}", self.shop_donation_delta));
        }
        if self.greed_donation_delta != 0 {
            parts.push(format!("贪婪捐款 {:+}", self.greed_donation_delta));
        }
        if parts.is_empty() {
            "存档已更新（计数或内部状态变动）".into()
        } else {
            parts.join(" · ")
        }
    }
}

fn now_label_and_secs() -> (u64, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let local_secs = secs + 8 * 3600;
    let days = local_secs / 86_400;
    let rem = local_secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    let (year, month, day) = civil_from_days(days as i64);
    (secs, format!("{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02}"))
}

/// 对比同一存档的新旧快照，生成本局战报。
pub fn diff_snapshots(
    prev: &SaveSnapshot,
    curr: &SaveSnapshot,
    catalog: &Catalog,
) -> RunRecapDiff {
    let (_, captured_label) = now_label_and_secs();

    let mut new_achievements = Vec::new();
    for &aid in curr.unlocked_achievements.difference(&prev.unlocked_achievements) {
        let name = catalog
            .achievements
            .iter()
            .find(|a| a.id == aid)
            .map(|a| a.name_zh.clone())
            .unwrap_or_else(|| format!("成就 #{aid}"));
        new_achievements.push((aid, name));
    }

    let mut new_collected_items = Vec::new();
    for &iid in curr.collected_items.difference(&prev.collected_items) {
        if let Some(item) = catalog.items.iter().find(|i| i.id == iid) {
            new_collected_items.push((
                iid,
                item.name_zh.clone(),
                item.quality_rep_plus.or(item.quality_rep),
            ));
        }
    }

    let mut new_marks = Vec::new();
    for ch in &catalog.characters {
        for mark in MarkKind::ALL_POST_IT {
            let old_m = prev.mark_for(ch.id, mark);
            let new_m = curr.mark_for(ch.id, mark);
            let upgraded = matches!(
                (old_m, new_m),
                (MarkCompletion::NotBeaten, MarkCompletion::Normal | MarkCompletion::Hard)
                    | (MarkCompletion::Normal, MarkCompletion::Hard)
            );
            if upgraded {
                new_marks.push((ch.id, ch.name_zh.clone(), mark, new_m));
            }
        }
    }

    let mut new_challenges = Vec::new();
    for &cid in curr.completed_challenges.difference(&prev.completed_challenges) {
        let name = CHALLENGES
            .iter()
            .find(|c| c.id == cid)
            .map(|c| format!("#{} {}", c.id, c.name_zh))
            .unwrap_or_else(|| format!("挑战 #{cid}"));
        new_challenges.push((cid, name));
    }

    RunRecapDiff {
        prev_sha256: prev.file_sha256.clone(),
        curr_sha256: curr.file_sha256.clone(),
        captured_label,
        new_achievements,
        new_collected_items,
        new_marks,
        new_challenges,
        shop_donation_delta: i64::from(curr.stats.shop_donation_coins)
            - i64::from(prev.stats.shop_donation_coins),
        greed_donation_delta: i64::from(curr.stats.greed_donation_coins)
            - i64::from(prev.stats.greed_donation_coins),
        eden_token_delta: i64::from(curr.stats.eden_tokens) - i64::from(prev.stats.eden_tokens),
        streak_delta: i64::from(curr.stats.win_streak) - i64::from(prev.stats.win_streak),
    }
}

/// 进度时间线单条持久化记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressTimelineEntry {
    pub timestamp_unix: u64,
    pub timestamp_label: String,
    pub save_label: String,
    pub save_sha256: String,
    pub achievements_count: usize,
    pub collected_items_count: usize,
    pub challenges_count: usize,
    pub hard_marks_count: usize,
    pub dead_god_percent: f32,
    pub summary_zh: String,
}

/// 从磁盘加载历史进度时间线。
pub fn load_timeline(path: &Path) -> Vec<ProgressTimelineEntry> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// 追加一条进度时间线记录（同文件同 SHA-256 连续重复时自动去重，最多保留 200 条）。
pub fn append_timeline_entry(
    path: &Path,
    save_label: &str,
    report: &AnalysisReport,
    recap: Option<&RunRecapDiff>,
) -> Vec<ProgressTimelineEntry> {
    let mut list = load_timeline(path);
    if list
        .first()
        .is_some_and(|e| e.save_sha256 == report.save_sha256 && e.save_label == save_label)
    {
        return list;
    }

    let (timestamp_unix, timestamp_label) = now_label_and_secs();
    let summary_zh = match recap {
        Some(r) if !r.is_empty() => r.headline_zh(),
        _ => format!(
            "快照记录：成就 {} · 图鉴 {} · 挑战 {} · 困难红标 {}",
            report.dead_god.achievements_unlocked,
            report.dead_god.items_collected,
            report.dead_god.challenges_completed,
            report.dead_god.hard_marks
        ),
    };

    let entry = ProgressTimelineEntry {
        timestamp_unix,
        timestamp_label,
        save_label: save_label.to_string(),
        save_sha256: report.save_sha256.clone(),
        achievements_count: report.dead_god.achievements_unlocked,
        collected_items_count: report.dead_god.items_collected,
        challenges_count: report.dead_god.challenges_completed,
        hard_marks_count: report.dead_god.hard_marks,
        dead_god_percent: report.dead_god.overall_percent,
        summary_zh,
    };

    list.insert(0, entry);
    list.truncate(200);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(path, json);
    }
    list
}

/// 双存档 PK 时的单个道具摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareItemBrief {
    pub id: u32,
    pub name_zh: String,
    pub quality: Option<u8>,
    pub unlock_method_zh: String,
}

/// 双存档 PK 时的单个角色红标对比行。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterCompareRow {
    pub character_id: u32,
    pub name_zh: String,
    pub is_tainted: bool,
    pub left_hard: usize,
    pub right_hard: usize,
    pub left_beaten: usize,
    pub right_beaten: usize,
}

/// 双存档全维度对比报告（主档 vs 好友/另一槽位）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveComparisonReport {
    pub left_label: String,
    pub right_label: String,
    pub left_dead_god_pct: f32,
    pub right_dead_god_pct: f32,
    pub left_achievements: usize,
    pub right_achievements: usize,
    pub left_collected: usize,
    pub right_collected: usize,
    pub left_challenges: usize,
    pub right_challenges: usize,
    pub left_hard_marks: usize,
    pub right_hard_marks: usize,
    pub left_q4_unlocked: usize,
    pub right_q4_unlocked: usize,
    pub left_only_high_items: Vec<CompareItemBrief>,
    pub right_only_high_items: Vec<CompareItemBrief>,
    pub both_missing_high_items: Vec<CompareItemBrief>,
    pub character_rows: Vec<CharacterCompareRow>,
}

/// 对比左右两份分析报告，生成双档 PK 数据。
pub fn compare_reports(
    left_label: &str,
    left: &AnalysisReport,
    right_label: &str,
    right: &AnalysisReport,
) -> SaveComparisonReport {
    let is_unlocked = |st: ItemState| {
        matches!(
            st,
            ItemState::UnlockedCollected
                | ItemState::UnlockedUncollected
                | ItemState::DefaultUnlocked
        )
    };

    let mut left_q4_unlocked = 0usize;
    let mut right_q4_unlocked = 0usize;
    let mut left_only_high = Vec::new();
    let mut right_only_high = Vec::new();
    let mut both_missing_high = Vec::new();

    for (li, ri) in left.items.iter().zip(right.items.iter()) {
        let lu = is_unlocked(li.state);
        let ru = is_unlocked(ri.state);
        if li.quality == Some(4) {
            if lu {
                left_q4_unlocked += 1;
            }
            if ru {
                right_q4_unlocked += 1;
            }
        }
        if li.quality.is_some_and(|q| q >= 3) {
            let brief = || CompareItemBrief {
                id: li.id,
                name_zh: li.name_zh.clone(),
                quality: li.quality,
                unlock_method_zh: li.unlock_method_zh.clone(),
            };
            match (lu, ru) {
                (true, false) if ri.state == ItemState::Locked => left_only_high.push(brief()),
                (false, true) if li.state == ItemState::Locked => right_only_high.push(brief()),
                (false, false)
                    if li.state == ItemState::Locked && ri.state == ItemState::Locked =>
                {
                    both_missing_high.push(brief());
                }
                _ => {}
            }
        }
    }

    let sort_brief = |list: &mut Vec<CompareItemBrief>| {
        list.sort_by(|a, b| {
            b.quality
                .unwrap_or(0)
                .cmp(&a.quality.unwrap_or(0))
                .then_with(|| a.id.cmp(&b.id))
        });
    };
    sort_brief(&mut left_only_high);
    sort_brief(&mut right_only_high);
    sort_brief(&mut both_missing_high);

    let mut character_rows = Vec::with_capacity(left.characters.len());
    for (lc, rc) in left.characters.iter().zip(right.characters.iter()) {
        character_rows.push(CharacterCompareRow {
            character_id: lc.id,
            name_zh: lc.name_zh.clone(),
            is_tainted: lc.is_tainted,
            left_hard: lc.hard_count,
            right_hard: rc.hard_count,
            left_beaten: lc.beaten_count,
            right_beaten: rc.beaten_count,
        });
    }

    SaveComparisonReport {
        left_label: left_label.to_string(),
        right_label: right_label.to_string(),
        left_dead_god_pct: left.dead_god.overall_percent,
        right_dead_god_pct: right.dead_god.overall_percent,
        left_achievements: left.dead_god.achievements_unlocked,
        right_achievements: right.dead_god.achievements_unlocked,
        left_collected: left.dead_god.items_collected,
        right_collected: right.dead_god.items_collected,
        left_challenges: left.dead_god.challenges_completed,
        right_challenges: right.dead_god.challenges_completed,
        left_hard_marks: left.dead_god.hard_marks,
        right_hard_marks: right.dead_god.hard_marks,
        left_q4_unlocked,
        right_q4_unlocked,
        left_only_high_items: left_only_high,
        right_only_high_items: right_only_high,
        both_missing_high_items: both_missing_high,
        character_rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer::analyze_save;
    use crate::catalog_store::load_embedded_catalog;
    use crate::model::{GameVersion, SaveSource};
    use crate::save_parser::{
        build_synthetic_save, parse_save_bytes, ChecklistLayout, SaveStats, SyntheticSaveSpec,
    };

    #[test]
    fn diff_and_compare_detect_gains_and_pk_differences() {
        let catalog = load_embedded_catalog().unwrap();
        let layout = ChecklistLayout::default();

        let mut s1 = SyntheticSaveSpec::default();
        s1.unlocked_achievements = vec![29];
        s1.collected_items = vec![105];
        s1.completed_challenges = vec![1];
        s1.stats = Some(SaveStats {
            shop_donation_coins: 200,
            greed_donation_coins: 100,
            eden_tokens: 5,
            win_streak: 1,
            ..Default::default()
        });
        let snap1 =
            parse_save_bytes(&build_synthetic_save(&s1), SaveSource::LocalNoCloud, &layout)
                .unwrap();

        let mut s2 = s1.clone();
        s2.unlocked_achievements = vec![29, 433, 491];
        s2.collected_items = vec![105, 562];
        s2.completed_challenges = vec![1, 2];
        s2.marks = vec![(16, MarkKind::BossRush, MarkCompletion::Hard)];
        s2.stats = Some(SaveStats {
            shop_donation_coins: 250,
            greed_donation_coins: 130,
            eden_tokens: 6,
            win_streak: 2,
            ..Default::default()
        });
        let snap2 =
            parse_save_bytes(&build_synthetic_save(&s2), SaveSource::LocalNoCloud, &layout)
                .unwrap();

        let diff = diff_snapshots(&snap1, &snap2, &catalog);
        assert!(!diff.is_empty());
        assert_eq!(diff.new_achievements.len(), 2);
        assert_eq!(diff.new_collected_items.len(), 1);
        assert_eq!(diff.new_marks.len(), 1);
        assert_eq!(diff.new_challenges.len(), 1);
        assert_eq!(diff.shop_donation_delta, 50);
        assert_eq!(diff.greed_donation_delta, 30);

        let r1 = analyze_save(&snap1, &catalog, GameVersion::RepentancePlus);
        let r2 = analyze_save(&snap2, &catalog, GameVersion::RepentancePlus);
        let cmp = compare_reports("槽位1", &r1, "槽位2", &r2);
        assert!(cmp.right_achievements > cmp.left_achievements);
        assert!(cmp.right_hard_marks > cmp.left_hard_marks);
        assert!(!cmp.right_only_high_items.is_empty());
    }
}
