//! 目标反查与解锁依赖向导：从任意目标（道具 / 掉落物 / 角色 / 成就 / 挑战）倒推完整前置依赖链与当前存档缺口。

use serde::{Deserialize, Serialize};

use crate::analyzer::AnalysisReport;
use crate::challenges::CHALLENGES;
use crate::effect_tags::normalize_search_aliases;
use crate::model::{Catalog, ItemState, MarkKind};
use crate::save_parser::MarkCompletion;

/// 可反查并可持久化置顶到悬浮窗的目标引用。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum GoalRef {
    Item(u32),
    Unlockable(String),
    Character(u32),
    Achievement(u32),
    Challenge(u32),
}

impl GoalRef {
    pub fn stable_key(&self) -> String {
        match self {
            GoalRef::Item(id) => format!("item:{id}"),
            GoalRef::Unlockable(id) => format!("unlockable:{id}"),
            GoalRef::Character(id) => format!("char:{id}"),
            GoalRef::Achievement(id) => format!("ach:{id}"),
            GoalRef::Challenge(id) => format!("chal:{id}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyStepKind {
    CharacterUnlock,
    CompletionMark,
    Challenge,
    Achievement,
    Collection,
    SpecialCondition,
}

impl DependencyStepKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            DependencyStepKind::CharacterUnlock => "前置角色",
            DependencyStepKind::CompletionMark => "通关标记",
            DependencyStepKind::Challenge => "挑战前置",
            DependencyStepKind::Achievement => "成就解锁",
            DependencyStepKind::Collection => "图鉴收集",
            DependencyStepKind::SpecialCondition => "前置路线",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyStep {
    pub title_zh: String,
    pub detail_zh: String,
    pub completed: bool,
    pub step_kind: DependencyStepKind,
    pub character_id: Option<u32>,
    pub mark_kind: Option<MarkKind>,
    pub achievement_id: Option<u32>,
    pub challenge_id: Option<u32>,
}

/// 单个目标的完整前置依赖链与当前存档缺口报告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalDependencyPlan {
    pub goal: GoalRef,
    pub title_zh: String,
    pub subtitle_zh: String,
    pub category_zh: String,
    pub is_fully_done: bool,
    pub completed_steps: usize,
    pub total_steps: usize,
    pub remaining_summary_zh: String,
    pub next_action_zh: String,
    pub missing_marks: Vec<(u32, String, MarkKind)>,
    pub reward_item_id: Option<u32>,
    pub reward_trinket_id: Option<u32>,
    pub character_id: Option<u32>,
    pub steps: Vec<DependencyStep>,
}

/// 反查搜索结果条目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalSearchHit {
    pub goal: GoalRef,
    pub title_zh: String,
    pub subtitle_zh: String,
    pub category_zh: String,
    pub done: bool,
    pub score: i32,
}

fn is_ach_unlocked(report: Option<&AnalysisReport>, aid: u32) -> bool {
    let Some(r) = report else { return false };
    r.unlocked_achievement_ids.contains(&aid)
}

fn is_challenge_done(report: Option<&AnalysisReport>, cid: u32) -> bool {
    let Some(r) = report else { return false };
    r.completed_challenge_ids.contains(&cid)
}

fn mark_status(report: Option<&AnalysisReport>, char_id: u32, mark: MarkKind) -> MarkCompletion {
    let Some(r) = report else {
        return MarkCompletion::NotBeaten;
    };
    r.characters
        .iter()
        .find(|c| c.id == char_id)
        .and_then(|c| c.marks.get(&mark).copied())
        .unwrap_or(MarkCompletion::NotBeaten)
}

/// 递归附加角色前置依赖步骤（堕化角色自动追加“奇怪的门/回溯路线”与对应表角色解锁）。
fn push_character_prereq_steps(
    char_id: u32,
    report: Option<&AnalysisReport>,
    catalog: &Catalog,
    steps: &mut Vec<DependencyStep>,
) {
    let Some(ch) = catalog.characters.iter().find(|c| c.id == char_id) else {
        return;
    };

    // 堕化角色（id 17..=33）需要先拥有对应表角色 + 开启回溯红门（击败母亲，成就 #635）
    if ch.is_tainted && char_id >= 17 {
        let base_id = char_id - 17;
        push_character_prereq_steps(base_id, report, catalog, steps);

        let door_done = is_ach_unlocked(report, 635);
        steps.push(DependencyStep {
            title_zh: "开启「奇怪的门」（回溯路线）".into(),
            detail_zh: "击败备选路线终Boss「母亲」解锁深牢 II 的回溯红门（成就 #635）".into(),
            completed: door_done,
            step_kind: DependencyStepKind::SpecialCondition,
            character_id: Some(base_id),
            mark_kind: Some(MarkKind::Mother),
            achievement_id: Some(635),
            challenge_id: None,
        });
    }

    if let Some(aid) = ch.unlock_achievement_id {
        let unlocked = is_ach_unlocked(report, aid);
        steps.push(DependencyStep {
            title_zh: format!("解锁角色：{}", ch.name_zh),
            detail_zh: ch.unlock_method_zh.clone(),
            completed: unlocked,
            step_kind: DependencyStepKind::CharacterUnlock,
            character_id: Some(ch.id),
            mark_kind: None,
            achievement_id: Some(aid),
            challenge_id: None,
        });
    } else {
        steps.push(DependencyStep {
            title_zh: format!("角色可用：{}（初始角色）", ch.name_zh),
            detail_zh: "无需额外解锁，可直接开局使用".into(),
            completed: true,
            step_kind: DependencyStepKind::CharacterUnlock,
            character_id: Some(ch.id),
            mark_kind: None,
            achievement_id: None,
            challenge_id: None,
        });
    }
}

/// 附加某个成就的前置依赖（角色前置 → 通关标记/全红标缺口或挑战前置 → 成就本身）。
fn push_achievement_chain(
    aid: u32,
    report: Option<&AnalysisReport>,
    catalog: &Catalog,
    steps: &mut Vec<DependencyStep>,
    missing_marks: &mut Vec<(u32, String, MarkKind)>,
) {
    let Some(ach) = catalog.achievements.iter().find(|a| a.id == aid) else {
        return;
    };
    let ach_done = is_ach_unlocked(report, aid);

    // 1. 角色前置
    if let Some(cid) = ach.character_id {
        push_character_prereq_steps(cid, report, catalog, steps);

        // 2. 通关标记前置
        if let Some(mk) = ach.mark_kind {
            let ch_name = catalog
                .characters
                .iter()
                .find(|c| c.id == cid)
                .map(|c| c.name_zh.clone())
                .unwrap_or_else(|| format!("角色 #{cid}"));

            if mk == MarkKind::AllHard {
                let mut missing_list = Vec::new();
                for sub_mk in MarkKind::ALL_POST_IT {
                    if mark_status(report, cid, sub_mk) != MarkCompletion::Hard {
                        missing_list.push(sub_mk);
                        missing_marks.push((cid, ch_name.clone(), sub_mk));
                    }
                }
                let detail = if missing_list.is_empty() {
                    format!("{} 的 12 项困难红标已全部完成", ch_name)
                } else {
                    let names: Vec<&str> = missing_list.iter().map(|m| m.display_zh()).collect();
                    format!(
                        "还差 {} 项困难红标：{}",
                        missing_list.len(),
                        names.join(" / ")
                    )
                };
                steps.push(DependencyStep {
                    title_zh: format!("使用 {} 完成全部 12 项困难通关标记", ch_name),
                    detail_zh: detail,
                    completed: missing_list.is_empty() || ach_done,
                    step_kind: DependencyStepKind::CompletionMark,
                    character_id: Some(cid),
                    mark_kind: Some(MarkKind::AllHard),
                    achievement_id: Some(aid),
                    challenge_id: None,
                });
            } else {
                let status = mark_status(report, cid, mk);
                let mark_ok = if ach.is_hard_only {
                    status == MarkCompletion::Hard
                } else {
                    matches!(status, MarkCompletion::Normal | MarkCompletion::Hard)
                };
                if !mark_ok && !ach_done {
                    missing_marks.push((cid, ch_name.clone(), mk));
                }
                let conds = mk.conditions_zh();
                let cond_hint = if conds.is_empty() {
                    String::new()
                } else {
                    format!("（{}）", conds.join("；"))
                };
                steps.push(DependencyStep {
                    title_zh: format!(
                        "使用 {} {}「{}」",
                        ch_name,
                        if ach.is_hard_only { "困难模式通关" } else { "击败/通关" },
                        mk.display_zh()
                    ),
                    detail_zh: format!("{}{}", ach.unlock_method_zh, cond_hint),
                    completed: mark_ok || ach_done,
                    step_kind: DependencyStepKind::CompletionMark,
                    character_id: Some(cid),
                    mark_kind: Some(mk),
                    achievement_id: Some(aid),
                    challenge_id: None,
                });
            }
        }
    } else if let Some(chal) = CHALLENGES.iter().find(|c| c.achievement_id == Some(aid)) {
        let done = is_challenge_done(report, chal.id) || ach_done;
        steps.push(DependencyStep {
            title_zh: format!("完成挑战 #{} {}", chal.id, chal.name_zh),
            detail_zh: format!("挑战目标：{} · 奖励：{}", chal.goal_boss_zh, chal.reward_zh),
            completed: done,
            step_kind: DependencyStepKind::Challenge,
            character_id: None,
            mark_kind: None,
            achievement_id: Some(aid),
            challenge_id: Some(chal.id),
        });
    }

    // 3. 成就本身
    steps.push(DependencyStep {
        title_zh: format!("解锁成就 #{}「{}」", ach.id, ach.name_zh),
        detail_zh: ach.unlock_method_zh.clone(),
        completed: ach_done,
        step_kind: DependencyStepKind::Achievement,
        character_id: ach.character_id,
        mark_kind: ach.mark_kind,
        achievement_id: Some(aid),
        challenge_id: None,
    });
}

fn finalize_plan(
    goal: GoalRef,
    title_zh: String,
    subtitle_zh: String,
    category_zh: String,
    reward_item_id: Option<u32>,
    reward_trinket_id: Option<u32>,
    character_id: Option<u32>,
    steps: Vec<DependencyStep>,
    missing_marks: Vec<(u32, String, MarkKind)>,
) -> GoalDependencyPlan {
    let total_steps = steps.len();
    let completed_steps = steps.iter().filter(|s| s.completed).count();
    let missing_count = total_steps.saturating_sub(completed_steps);
    let is_fully_done = total_steps > 0 && missing_count == 0;

    let next_action_zh = steps
        .iter()
        .find(|s| !s.completed)
        .map(|s| format!("下一步：{} — {}", s.title_zh, s.detail_zh))
        .unwrap_or_else(|| "所有前置与收集步骤均已达成！".into());

    let remaining_summary_zh = if is_fully_done {
        "已全部达成".into()
    } else if !missing_marks.is_empty() {
        let preview: Vec<String> = missing_marks
            .iter()
            .take(3)
            .map(|(_, ch, mk)| format!("{ch}·{}", mk.display_zh()))
            .collect();
        let more = if missing_marks.len() > 3 {
            format!(" 等 {} 项标记", missing_marks.len())
        } else {
            String::new()
        };
        format!("缺 {missing_count} 步（含 {}{}）", preview.join(" / "), more)
    } else {
        format!("还差 {missing_count}/{total_steps} 步")
    };

    GoalDependencyPlan {
        goal,
        title_zh,
        subtitle_zh,
        category_zh,
        is_fully_done,
        completed_steps,
        total_steps,
        remaining_summary_zh,
        next_action_zh,
        missing_marks,
        reward_item_id,
        reward_trinket_id,
        character_id,
        steps,
    }
}

/// 倒推指定目标的完整前置依赖链与当前存档缺口。
pub fn resolve_goal_chain(
    goal: &GoalRef,
    report: Option<&AnalysisReport>,
    catalog: &Catalog,
) -> Option<GoalDependencyPlan> {
    let mut steps = Vec::new();
    let mut missing_marks = Vec::new();

    match goal {
        GoalRef::Item(iid) => {
            let item = catalog.items.iter().find(|i| i.id == *iid)?;
            let analyzed = report.and_then(|r| r.items.iter().find(|i| i.id == *iid));
            let collected = analyzed.map(|a| a.collected).unwrap_or(false);
            let unlocked = analyzed
                .map(|a| {
                    matches!(
                        a.state,
                        ItemState::UnlockedCollected
                            | ItemState::UnlockedUncollected
                            | ItemState::DefaultUnlocked
                    )
                })
                .unwrap_or(item.default_unlocked);

            let mut char_id = None;
            if let Some(aid) = item.achievement_id {
                char_id = catalog
                    .achievements
                    .iter()
                    .find(|a| a.id == aid)
                    .and_then(|a| a.character_id);
                push_achievement_chain(aid, report, catalog, &mut steps, &mut missing_marks);
            } else {
                steps.push(DependencyStep {
                    title_zh: "初始已解锁道具".into(),
                    detail_zh: "无需前置成就，开局即可在对应道具池中刷新".into(),
                    completed: true,
                    step_kind: DependencyStepKind::Achievement,
                    character_id: None,
                    mark_kind: None,
                    achievement_id: None,
                    challenge_id: None,
                });
            }

            let pool_text = if item.pools.is_empty() {
                "特殊/固定掉落途径".to_string()
            } else {
                format!("可刷道具池：{}", item.pools.join(" / "))
            };
            steps.push(DependencyStep {
                title_zh: format!("局内拾取点亮图鉴：{} (C{})", item.name_zh, item.id),
                detail_zh: if collected {
                    "图鉴已点亮".into()
                } else if unlocked {
                    format!("已解锁尚未收集 · {pool_text}")
                } else {
                    format!("解锁后前往拾取 · {pool_text}")
                },
                completed: collected,
                step_kind: DependencyStepKind::Collection,
                character_id: char_id,
                mark_kind: None,
                achievement_id: item.achievement_id,
                challenge_id: None,
            });

            Some(finalize_plan(
                goal.clone(),
                format!("{} (C{})", item.name_zh, item.id),
                item.name_en.clone(),
                "道具".into(),
                Some(item.id),
                None,
                char_id,
                steps,
                missing_marks,
            ))
        }
        GoalRef::Unlockable(uid) => {
            let unl = catalog.unlockables.iter().find(|u| u.id == *uid)?;
            if let Some(aid) = unl.achievement_id {
                push_achievement_chain(aid, report, catalog, &mut steps, &mut missing_marks);
            } else {
                steps.push(DependencyStep {
                    title_zh: format!("初始已解锁：{}", unl.name_zh),
                    detail_zh: unl.unlock_method_zh.clone(),
                    completed: true,
                    step_kind: DependencyStepKind::Achievement,
                    character_id: None,
                    mark_kind: None,
                    achievement_id: None,
                    challenge_id: None,
                });
            }
            let trinket_id = (unl.category == crate::model::UnlockableCategory::Trinket)
                .then_some(unl.numeric_id);
            Some(finalize_plan(
                goal.clone(),
                format!("{} ({})", unl.name_zh, unl.id),
                unl.name_en.clone(),
                unl.category.display_zh().into(),
                None,
                trinket_id,
                unl.character_id,
                steps,
                missing_marks,
            ))
        }
        GoalRef::Character(cid) => {
            let ch = catalog.characters.iter().find(|c| c.id == *cid)?;
            push_character_prereq_steps(ch.id, report, catalog, &mut steps);
            Some(finalize_plan(
                goal.clone(),
                ch.name_zh.clone(),
                ch.name_en.clone(),
                if ch.is_tainted { "堕化角色" } else { "表角色" }.into(),
                None,
                None,
                Some(ch.id),
                steps,
                missing_marks,
            ))
        }
        GoalRef::Achievement(aid) => {
            let ach = catalog.achievements.iter().find(|a| a.id == *aid)?;
            push_achievement_chain(ach.id, report, catalog, &mut steps, &mut missing_marks);
            let reward_item_id = (ach.reward_kind == "item").then_some(ach.reward_ref_id).flatten();
            let reward_trinket_id = (ach.reward_kind == "trinket").then_some(ach.reward_ref_id).flatten();
            Some(finalize_plan(
                goal.clone(),
                format!("{} (#{})", ach.name_zh, ach.id),
                ach.name_en.clone().unwrap_or_default(),
                "成就".into(),
                reward_item_id,
                reward_trinket_id,
                ach.character_id,
                steps,
                missing_marks,
            ))
        }
        GoalRef::Challenge(cid) => {
            let chal = CHALLENGES.iter().find(|c| c.id == *cid)?;
            let done = is_challenge_done(report, chal.id);
            steps.push(DependencyStep {
                title_zh: format!("完成挑战 #{} {}", chal.id, chal.name_zh),
                detail_zh: format!("目标：{} · 奖励：{}", chal.goal_boss_zh, chal.reward_zh),
                completed: done,
                step_kind: DependencyStepKind::Challenge,
                character_id: None,
                mark_kind: None,
                achievement_id: chal.achievement_id,
                challenge_id: Some(chal.id),
            });
            Some(finalize_plan(
                goal.clone(),
                format!("挑战 #{} {}", chal.id, chal.name_zh),
                chal.name_en.to_string(),
                "挑战".into(),
                None,
                None,
                None,
                steps,
                missing_marks,
            ))
        }
    }
}

/// 统一反查搜索：同时匹配 717 道具、193 掉落物、34 角色、641 成就、45 挑战（支持官译与民间别名）。
pub fn search_goals(
    raw_query: &str,
    report: Option<&AnalysisReport>,
    catalog: &Catalog,
    limit: usize,
) -> Vec<GoalSearchHit> {
    let q = normalize_search_aliases(raw_query);
    let mut hits = Vec::new();

    let score_text = |primary_zh: &str, primary_en: &str, extra: &str| -> i32 {
        if q.is_empty() {
            return 10;
        }
        let pzh = primary_zh.to_ascii_lowercase();
        let pen = primary_en.to_ascii_lowercase();
        let ext = extra.to_ascii_lowercase();
        if pzh == q || pen == q {
            100
        } else if pzh.starts_with(&q) || pen.starts_with(&q) {
            80
        } else if pzh.contains(&q) || pen.contains(&q) {
            60
        } else if ext.contains(&q) {
            35
        } else {
            0
        }
    };

    // 1. 道具（无搜索词时仅列出未解锁且未收集的道具，避免已拥有道具占位）
    for it in &catalog.items {
        let analyzed = report.and_then(|r| r.items.iter().find(|a| a.id == it.id));
        let is_locked = analyzed
            .map(|a| a.state == ItemState::Locked && !a.collected)
            .unwrap_or(!it.default_unlocked);
        if q.is_empty() && !is_locked {
            continue;
        }
        let extra = format!("c{} {} {}", it.id, it.effect_zh, it.unlock_method_zh);
        let mut sc = score_text(&it.name_zh, &it.name_en, &extra);
        if sc == 0 {
            continue;
        }
        let done = analyzed.map(|a| a.collected || a.state != ItemState::Locked).unwrap_or(it.default_unlocked);
        if !done {
            sc += 12;
        }
        if it.quality_rep_plus.unwrap_or(0) >= 4 {
            sc += 8;
        }
        hits.push(GoalSearchHit {
            goal: GoalRef::Item(it.id),
            title_zh: format!("{} (C{})", it.name_zh, it.id),
            subtitle_zh: it.unlock_method_zh.clone(),
            category_zh: "道具".into(),
            done,
            score: sc,
        });
    }

    // 2. 需解锁掉落物（无搜索词时仅列出未解锁项）
    for unl in &catalog.unlockables {
        let done = unl
            .achievement_id
            .map(|aid| is_ach_unlocked(report, aid))
            .unwrap_or(unl.default_unlocked);
        if q.is_empty() && done {
            continue;
        }
        let extra = format!("{} {} {} {}", unl.id, unl.category.display_zh(), unl.effect_zh, unl.unlock_method_zh);
        let mut sc = score_text(&unl.name_zh, &unl.name_en, &extra);
        if sc == 0 {
            continue;
        }
        if !done {
            sc += 10;
        }
        hits.push(GoalSearchHit {
            goal: GoalRef::Unlockable(unl.id.clone()),
            title_zh: format!("{} ({})", unl.name_zh, unl.id),
            subtitle_zh: unl.unlock_method_zh.clone(),
            category_zh: unl.category.display_zh().into(),
            done,
            score: sc,
        });
    }

    // 3. 角色（无搜索词时仅列出未解锁角色）
    for ch in &catalog.characters {
        let done = ch
            .unlock_achievement_id
            .map(|aid| is_ach_unlocked(report, aid))
            .unwrap_or(true);
        if q.is_empty() && done {
            continue;
        }
        let sc = score_text(&ch.name_zh, &ch.name_en, &ch.unlock_method_zh);
        if sc == 0 {
            continue;
        }
        hits.push(GoalSearchHit {
            goal: GoalRef::Character(ch.id),
            title_zh: ch.name_zh.clone(),
            subtitle_zh: ch.unlock_method_zh.clone(),
            category_zh: if ch.is_tainted { "堕化角色" } else { "表角色" }.into(),
            done,
            score: sc + if !done { 15 } else { 0 },
        });
    }

    // 4. 挑战（无搜索词时仅列出未完成挑战）
    for chal in CHALLENGES {
        let done = is_challenge_done(report, chal.id);
        if q.is_empty() && done {
            continue;
        }
        let extra = format!("#{} {} {}", chal.id, chal.goal_boss_zh, chal.reward_zh);
        let sc = score_text(chal.name_zh, chal.name_en, &extra);
        if sc == 0 {
            continue;
        }
        hits.push(GoalSearchHit {
            goal: GoalRef::Challenge(chal.id),
            title_zh: format!("挑战 #{} {}", chal.id, chal.name_zh),
            subtitle_zh: format!("奖励：{}", chal.reward_zh),
            category_zh: "挑战".into(),
            done,
            score: sc + if !done { 10 } else { 0 },
        });
    }

    // 5. 成就（仅在输入非空或筛选时补充非道具/非角色成就，避免空搜索重复占屏）
    if !q.is_empty() {
        for ach in &catalog.achievements {
            let en = ach.name_en.as_deref().unwrap_or("");
            let extra = format!("#{} {}", ach.id, ach.unlock_method_zh);
            let sc = score_text(&ach.name_zh, en, &extra);
            if sc == 0 {
                continue;
            }
            let done = is_ach_unlocked(report, ach.id);
            hits.push(GoalSearchHit {
                goal: GoalRef::Achievement(ach.id),
                title_zh: format!("{} (#{})", ach.name_zh, ach.id),
                subtitle_zh: ach.unlock_method_zh.clone(),
                category_zh: "成就".into(),
                done,
                score: sc - 5,
            });
        }
    }

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.done.cmp(&b.done))
            .then_with(|| a.title_zh.cmp(&b.title_zh))
    });
    hits.truncate(limit);
    hits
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
    fn godhead_reverse_chain_lists_lost_unlock_and_missing_hard_marks() {
        let catalog = load_embedded_catalog().unwrap();
        let spec = SyntheticSaveSpec::default();
        let snap = parse_save_bytes(
            &build_synthetic_save(&spec),
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )
        .unwrap();
        let report = analyze_save(&snap, &catalog, GameVersion::RepentancePlus);

        let plan = resolve_goal_chain(&GoalRef::Item(331), Some(&report), &catalog).unwrap();
        assert!(!plan.is_fully_done);
        // 应包含：游魂解锁 -> 12项困难红标 -> 神性成就 -> 图鉴收集
        assert!(plan.steps.len() >= 4);
        assert_eq!(plan.missing_marks.len(), 12);
    }

    #[test]
    fn tainted_character_reverse_chain_includes_base_char_and_strange_door() {
        let catalog = load_embedded_catalog().unwrap();
        let spec = SyntheticSaveSpec::default();
        let snap = parse_save_bytes(
            &build_synthetic_save(&spec),
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )
        .unwrap();
        let report = analyze_save(&snap, &catalog, GameVersion::RepentancePlus);

        // 堕化游魂 (id=27) 需要：游魂解锁 + 奇怪的门(635) + 堕化游魂成就(484)
        let plan = resolve_goal_chain(&GoalRef::Character(27), Some(&report), &catalog).unwrap();
        assert!(plan.steps.iter().any(|s| s.achievement_id == Some(82)));
        assert!(plan.steps.iter().any(|s| s.achievement_id == Some(635)));
        assert!(plan.steps.iter().any(|s| s.achievement_id == Some(484)));

        // 搜索别名“里游魂”也应命中堕化游魂
        let hits = search_goals("里游魂", Some(&report), &catalog, 10);
        assert!(hits.iter().any(|h| h.goal == GoalRef::Character(27)));
    }
}
