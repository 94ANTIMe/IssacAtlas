//! 存档编辑统一校验、差异与合并。计数器的原始下标不是随意写入的接口。
use crate::{checksum::sha256_hex, *};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        OnceLock,
    },
};

pub(crate) fn unique_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}_{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}
pub fn disk_hash(path: &Path) -> Result<String> {
    match fs::read(path) {
        Ok(b) => Ok(sha256_hex(&b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(source) => Err(AtlasError::Io {
            source,
            path: path.to_owned(),
        }),
    }
}
/// 临时文件与目标同卷。Windows 的 std::fs::rename 支持替换已有文件。
pub fn replace_verified(path: &Path, bytes: &[u8], expected: Option<&str>) -> Result<()> {
    let err = |source| AtlasError::Io {
        path: path.to_owned(),
        source,
    };
    if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(err)?;
    }
    let tmp = path.with_extension(format!("atlas-{}.tmp", unique_id()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(err)?;
    let result = (|| {
        file.write_all(bytes).map_err(err)?;
        file.sync_all().map_err(err)?;
        drop(file);
        if fs::read(&tmp).map_err(err)? != bytes {
            return Err(AtlasError::Other("临时文件校验失败".into()));
        }
        if let Some(hash) = expected {
            if disk_hash(path)? != hash {
                return Err(AtlasError::Other("目标已变化，已中止替换".into()));
            }
        }
        if expected == Some("") {
            fs::hard_link(&tmp, path).map_err(err)?;
        } else {
            fs::rename(&tmp, path).map_err(err)?;
        }
        if fs::read(path).map_err(err)? != bytes {
            return Err(AtlasError::Other(
                "最终文件回读失败，请使用修改前备份".into(),
            ));
        }
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    result
}
#[derive(Clone, Debug, Deserialize)]
pub struct CounterDefinition {
    pub id: u32,
    pub name: String,
    pub symbol: String,
    pub group: String,
    pub editable: bool,
    pub achievement: Option<u32>,
    pub goal: Option<u32>,
}
pub fn counters() -> &'static [CounterDefinition] {
    static TABLE: OnceLock<Vec<CounterDefinition>> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/counters.json")).expect("已检验的事件表")
    })
}
pub fn validate_patch(s: &SaveSnapshot, p: &SavePatch, layout: &ChecklistLayout) -> Result<()> {
    if !s.layout.writable() || layout.base_offset_core != 0 {
        return Err(AtlasError::Other("该存档布局只可分析，不支持编辑".into()));
    }
    let bad = || AtlasError::Other("修改中含越界、重复或未核实字段，整批已阻止".into());
    if p.eden_tokens.is_some_and(|x| x > i32::MAX as u32)
        || p.best_streak.is_some_and(|x| x > i32::MAX as u32)
        || p.win_streak == Some(i32::MIN)
    {
        return Err(bad());
    }
    for (chunk, values) in [
        (1, &p.achievements),
        (4, &p.collected_items),
        (7, &p.completed_challenges),
    ] {
        let cap = s.chunks[chunk - 1].entry_count;
        if values.keys().any(|&id| id == 0 || id >= cap) {
            return Err(bad());
        }
    }
    for &(cid, m) in p.marks.keys() {
        if !layout
            .counter_index(cid, m)
            .is_some_and(|i| i < s.event_counters.len())
        {
            return Err(bad());
        }
    }
    for (&i, &v) in &p.counters {
        if v > i32::MAX as u32
            || i as usize >= s.event_counters.len()
            || !counters().iter().any(|x| x.id == i && x.editable)
            || matches!(i, 20..=23 | 113 | 115)
            || (0..34).any(|c| {
                MarkKind::ALL_POST_IT
                    .iter()
                    .any(|&m| layout.counter_index(c, m) == Some(i as usize))
            })
        {
            return Err(bad());
        }
    }
    for (&(c, i), &v) in &p.extra {
        if !s.extras.get(&c).is_some_and(|a| (i as usize) < a.len())
            || v > if matches!(c, 3 | 8) {
                i32::MAX as u32
            } else {
                1
            }
        {
            return Err(bad());
        }
    }
    if p.monsters.iter().any(|(&(key, sec), &val)| {
        key == 0
            || (!s.bestiary.contains_key(&key)
                && !crate::library::book().iter().any(|e| {
                    e.key.strip_prefix('M').and_then(|k| k.parse::<u32>().ok()) == Some(key)
                }))
            || !(1..=4).contains(&sec)
            || val > i32::MAX as u32
    }) {
        return Err(bad());
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveTemplate {
    pub version: u32,
    pub patch: SavePatch,
}
impl SaveTemplate {
    pub fn encode(patch: &SavePatch) -> Result<String> {
        Ok(serde_json::to_string_pretty(&Self {
            version: 1,
            patch: patch.clone(),
        })?)
    }
    pub fn decode(data: &str, s: &SaveSnapshot) -> Result<SavePatch> {
        if data.len() > 2_000_000 {
            return Err(AtlasError::Other("模板过大".into()));
        }
        let t: Self = serde_json::from_str(data)?;
        if t.version != 1 {
            return Err(AtlasError::Other("未知的模板版本".into()));
        }
        validate_patch(s, &t.patch, &ChecklistLayout::default())?;
        Ok(t.patch)
    }
}
#[derive(Default, Clone, Debug)]
pub struct PatchPreview {
    pub changes: Vec<String>,
}
impl PatchPreview {
    pub fn build(s: &SaveSnapshot, p: &SavePatch) -> Self {
        let mut changes = Vec::new();
        for (title, map, set) in [
            ("成就", &p.achievements, &s.unlocked_achievements),
            ("收集", &p.collected_items, &s.collected_items),
            ("挑战", &p.completed_challenges, &s.completed_challenges),
        ] {
            for (k, &v) in map {
                changes.push(format!(
                    "{title} #{k}  ·  {} → {}",
                    set.contains(k) as u8,
                    v as u8
                ));
            }
        }
        for (&(cid, m), &v) in &p.marks {
            changes.push(format!(
                "角色 {cid} · {}  {:?} → {v:?}",
                m.display_zh(),
                s.mark_for(cid, m)
            ));
        }
        for (&k, &v) in &p.counters {
            changes.push(format!(
                "计数 #{k}  ·  {} → {v}",
                s.event_counters.get(k as usize).unwrap_or(&0)
            ));
        }
        for (&(c, k), &v) in &p.extra {
            changes.push(format!(
                "数据块 {c} / {k}  ·  {} → {v}",
                s.extras
                    .get(&c)
                    .and_then(|a| a.get(k as usize))
                    .unwrap_or(&0)
            ));
        }
        for (&(k, i), &v) in &p.monsters {
            changes.push(format!(
                "怪物 {k:08X} / {i}  ·  {} → {v}",
                s.bestiary
                    .get(&k)
                    .and_then(|r| r.values.get(i.wrapping_sub(1) as usize))
                    .unwrap_or(&0)
            ));
        }
        let st = &s.stats;
        for (label, old, v) in [
            (
                "商店",
                st.shop_donation_coins,
                p.shop_donation_coins.map(|x| x.min(999)),
            ),
            (
                "贪婪",
                st.greed_donation_coins,
                p.greed_donation_coins.map(|x| x.min(1000)),
            ),
            ("伊甸", st.eden_tokens, p.eden_tokens),
            ("最高连胜", st.best_streak, p.best_streak),
        ] {
            if let Some(n) = v {
                changes.push(format!("{label}  ·  {old} → {n}"));
            }
        }
        if let Some(v) = p.win_streak {
            changes.push(format!("当前连胜  ·  {} → {v}", st.win_streak));
        }
        Self { changes }
    }
}

#[derive(Clone, Debug)]
pub struct SaveDiagnostic {
    pub level: &'static str,
    pub message: String,
    pub reward: Option<u32>,
}
/// 同一奖励可要求多个标记。仅当所有前置标记成立时联动。
pub fn mark_reward_earned(
    catalog: &Catalog,
    aid: u32,
    progress: impl Fn(u32, MarkKind) -> MarkCompletion,
) -> Option<bool> {
    let a = catalog.achievements.iter().find(|a| a.id == aid)?;
    if a.verification_status != VerificationStatus::Verified {
        return None;
    }
    let mut rows = catalog
        .mark_rewards
        .iter()
        .filter(|r| r.achievement_id == Some(aid))
        .peekable();
    rows.peek()?;
    let mut earned = true;
    for row in rows {
        if row.verification_status != VerificationStatus::Verified {
            return None;
        }
        let cid = row.character_id;
        if row.mark_kind == MarkKind::AllHard {
            earned &= MarkKind::ALL_POST_IT
                .iter()
                .all(|&m| progress(cid, m).is_hard());
        } else {
            let m = progress(cid, row.mark_kind);
            earned &= if a.is_hard_only {
                m.is_hard()
            } else {
                m.is_beaten()
            };
        }
    }
    Some(earned)
}
pub fn diagnose(s: &SaveSnapshot, c: &Catalog) -> Vec<SaveDiagnostic> {
    let mut out = Vec::new();
    if !s.layout.writable() {
        out.push(SaveDiagnostic {
            level: "无法判断",
            message: "只读布局，禁止写入".into(),
            reward: None,
        });
    }
    let mut missing = |aid: u32, why: String, certain: bool| {
        if !s.is_achievement_unlocked(aid) {
            out.push(SaveDiagnostic {
                level: if certain { "奖励缺失" } else { "需复核" },
                message: format!("{why} · 成就 #{aid} 未解锁"),
                reward: certain.then_some(aid),
            });
        }
    };
    for d in counters().iter().filter(|d| d.editable) {
        if let (Some(goal), Some(id), Some(&value)) =
            (d.goal, d.achievement, s.event_counters.get(d.id as usize))
        {
            if value >= goal && value <= i32::MAX as u32 {
                missing(
                    id,
                    format!("{}已达 {}，可能需要在游戏内再次触发", d.name, goal),
                    false,
                );
            }
        }
    }
    for ch in CHALLENGES {
        if s.completed_challenges.contains(&ch.id) {
            if let Some(id) = ch.achievement_id {
                missing(id, format!("挑战 {}", ch.name_zh), s.layout.writable());
            }
        }
    }
    for a in &c.achievements {
        if a.mark_kind.is_some()
            && mark_reward_earned(c, a.id, |cid, m| s.mark_for(cid, m)) == Some(true)
        {
            missing(
                a.id,
                format!("{} · {}", a.name_zh, a.unlock_method_zh),
                s.layout.writable(),
            );
        }
    }
    for it in &c.items {
        if s.is_item_collected(it.id) {
            if let Some(a) = it.achievement_id {
                missing(a, format!("已收集 {}，可能来自特殊机制", it.name_zh), false);
            }
        }
    }
    for ch in &c.characters {
        if let Some(a) = ch.unlock_achievement_id {
            if MarkKind::ALL_POST_IT
                .iter()
                .any(|&m| s.mark_for(ch.id, m).is_beaten())
            {
                missing(a, format!("{} 已有通关记录", ch.name_zh), false);
            }
        }
    }
    out
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MergeGroup {
    All,
    Achievements,
    Collection,
    Challenges,
    Marks,
    Stats,
    Monsters,
    Extras,
}
pub struct MergePlan {
    pub group: MergeGroup,
    pub replace: bool,
    pub character: Option<u32>,
}
impl MergePlan {
    pub fn build(&self, left: &SaveSnapshot, right: &SaveSnapshot) -> Result<SavePatch> {
        if !left.layout.writable() || left.layout != right.layout {
            return Err(AtlasError::Other(
                "左右存档布局不同或未核实，无法合并".into(),
            ));
        }
        let mut p = SavePatch::default();
        let use_group = |g| self.group == MergeGroup::All || self.group == g;
        for (group, a, b, dst) in [
            (
                MergeGroup::Achievements,
                &left.unlocked_achievements,
                &right.unlocked_achievements,
                &mut p.achievements,
            ),
            (
                MergeGroup::Collection,
                &left.collected_items,
                &right.collected_items,
                &mut p.collected_items,
            ),
            (
                MergeGroup::Challenges,
                &left.completed_challenges,
                &right.completed_challenges,
                &mut p.completed_challenges,
            ),
        ] {
            if use_group(group) {
                for &id in a.symmetric_difference(b) {
                    if self.replace || b.contains(&id) {
                        dst.insert(id, b.contains(&id));
                    }
                }
            }
        }
        if use_group(MergeGroup::Marks) {
            for cid in 0..34 {
                if self.character.is_some_and(|c| c != cid) {
                    continue;
                }
                for m in MarkKind::ALL_POST_IT {
                    let a = left.mark_for(cid, m);
                    let b = right.mark_for(cid, m);
                    if a != b && (self.replace || b.is_hard() || !a.is_beaten()) {
                        p.marks.insert((cid, m), b);
                    }
                }
            }
        }
        if self.group == MergeGroup::Stats {
            for d in counters().iter().filter(|x| x.editable) {
                let k = d.id as usize;
                let a = left.event_counters[k];
                let b = right.event_counters[k];
                if a != b && (self.replace || b > a) {
                    p.counters.insert(d.id, b);
                }
            }
            let a = &left.stats;
            let b = &right.stats;
            macro_rules! merge_num {
                ($field:ident) => {
                    if a.$field != b.$field && (self.replace || b.$field > a.$field) {
                        p.$field = Some(b.$field);
                    }
                };
            }
            merge_num!(shop_donation_coins);
            merge_num!(greed_donation_coins);
            merge_num!(win_streak);
            merge_num!(best_streak);
            merge_num!(eden_tokens);
        }
        if self.group == MergeGroup::Monsters {
            for &key in left.bestiary.keys().chain(right.bestiary.keys()) {
                for j in 0..4 {
                    let a = left.bestiary.get(&key).map_or(0, |e| e.values[j]);
                    let b = right.bestiary.get(&key).map_or(0, |e| e.values[j]);
                    if a != b && (self.replace || b > a) {
                        p.monsters.insert((key, j as u32 + 1), b);
                    }
                }
            }
        }
        if self.group == MergeGroup::Extras {
            for (&c, rows) in &right.extras {
                for (i, &v) in rows.iter().enumerate() {
                    let a = left.extras[&c][i];
                    if v != a && (self.replace || v > a) {
                        p.extra.insert((c, i as u32), v);
                    }
                }
            }
        }
        validate_patch(left, &p, &ChecklistLayout::default())?;
        Ok(p)
    }
}
impl SavePatch {
    /// 与 PatchPreview 中的展示顺序一致，允许合并时仅接受部分字段。
    pub fn omit_index(&mut self, mut index: usize) {
        macro_rules! skip_map {
            ($field:ident) => {{
                if index < self.$field.len() {
                    if let Some(k) = self.$field.keys().nth(index).copied() {
                        self.$field.remove(&k);
                    }
                    return;
                }
                index -= self.$field.len();
            }};
        }
        skip_map!(achievements);
        skip_map!(collected_items);
        skip_map!(completed_challenges);
        skip_map!(marks);
        skip_map!(counters);
        skip_map!(extra);
        skip_map!(monsters);
        for field in [
            &mut self.shop_donation_coins,
            &mut self.greed_donation_coins,
            &mut self.eden_tokens,
            &mut self.best_streak,
        ] {
            if field.is_some() {
                if index == 0 {
                    *field = None;
                    return;
                }
                index -= 1;
            }
        }
        if index == 0 {
            self.win_streak = None
        }
    }
}
