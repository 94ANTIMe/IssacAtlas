use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::challenges::{CHALLENGES, TOTAL_CHALLENGES};
use crate::effect_tags::{extract_item_tags, EffectTag};
use crate::model::{
    Catalog, GameVersion, ItemDef, ItemState, MarkKind, RouteGroup, RouteStrategy, SourceRef,
    UnlockableCategory, VerificationStatus,
};
use crate::save_parser::{MarkCompletion, SaveSnapshot, SaveStats};

/// 单件道具的本地分析结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedItem {
    pub id: u32,
    pub name_zh: String,
    pub name_en: String,
    #[serde(default)]
    pub item_type: String,
    pub quality: Option<u8>,
    pub quality_rep: Option<u8>,
    pub quality_rep_plus: Option<u8>,
    pub effect_zh: String,
    #[serde(default)]
    pub effect_tags: Vec<EffectTag>,
    pub pools: Vec<String>,
    pub achievement_id: Option<u32>,
    pub state: ItemState,
    pub unlocked: Option<bool>,
    pub collected: bool,
    pub unlock_method_zh: String,
    pub verification_status: VerificationStatus,
    pub verification_note: String,
    pub icon_filename: Option<String>,
    pub sources: Vec<SourceRef>,
}

/// 单件非道具掉落物（饰品 / 胶囊 / 塔罗与卡牌 / 符文与魂石 / 特殊掉落物与箱子）的解锁分析结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedUnlockable {
    pub id: String,
    pub numeric_id: u32,
    pub category: UnlockableCategory,
    pub name_zh: String,
    pub name_en: String,
    pub effect_zh: String,
    pub achievement_id: Option<u32>,
    pub unlocked: bool,
    pub unlock_method_zh: String,
    pub character_id: Option<u32>,
    pub mark_kind: Option<MarkKind>,
    pub icon_filename: Option<String>,
    pub huiji_page: Option<String>,
}

/// 按非道具掉落物类别聚合的解锁统计。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnlockableCategoryStats {
    pub total: usize,
    pub unlocked: usize,
    pub locked: usize,
}

/// 分品质统计（仅计入已核实且品质已知的道具）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QualityBucketStats {
    pub total_verified_known_quality: usize,
    pub unlocked_collected: usize,
    pub unlocked_uncollected: usize,
    pub locked: usize,
    pub default_unlocked: usize,
    pub default_collected: usize,
}

/// 单个角色的通关标记与进度汇总。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterProgress {
    pub id: u32,
    pub name_zh: String,
    pub name_en: String,
    pub is_tainted: bool,
    pub unlocked: Option<bool>,
    pub unlock_achievement_id: Option<u32>,
    pub unlock_method_zh: String,
    pub marks: BTreeMap<MarkKind, MarkCompletion>,
    pub beaten_count: usize,
    pub hard_count: usize,
    pub all_hard_complete: bool,
}

/// 单局目标推荐卡片。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecommendation {
    pub strategy: RouteStrategy,
    pub priority_score: i32,
    pub title: String,
    pub character_id: Option<u32>,
    pub character_name_zh: String,
    pub route_label_zh: String,
    pub targets: Vec<RecommendedTarget>,
    pub conditions: Vec<String>,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendedTarget {
    pub mark_kind: Option<MarkKind>,
    pub achievement_id: Option<u32>,
    pub reward_item_id: Option<u32>,
    #[serde(default)]
    pub reward_character_id: Option<u32>,
    pub reward_name_zh: String,
    pub reward_quality: Option<u8>,
    pub kind_label_zh: String,
}

/// Dead God（死神）四维总完成度统计。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeadGodProgress {
    pub achievements_unlocked: usize,
    pub achievements_total: usize,
    pub items_collected: usize,
    pub items_total: usize,
    pub challenges_completed: usize,
    pub challenges_total: usize,
    pub hard_marks: usize,
    pub hard_marks_total: usize,
    pub overall_percent: f32,
}

/// 完整分析报告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisReport {
    pub game_version: GameVersion,
    pub data_version: String,
    pub catalog_completeness: String,
    pub save_sha256: String,
    pub save_source_zh: String,
    pub checklist_layout_verified: bool,
    pub total_items_in_catalog: usize,
    pub unlocked_achievements_count: usize,
    pub collected_items_count: usize,
    pub challenges_completed_count: usize,
    pub dead_god: DeadGodProgress,
    pub stats: SaveStats,
    pub pending_verification_count: usize,
    pub unknown_quality_count: usize,
    pub quality_stats: BTreeMap<u8, QualityBucketStats>,
    pub items: Vec<AnalyzedItem>,
    #[serde(default)]
    pub unlockables: Vec<AnalyzedUnlockable>,
    #[serde(default)]
    pub unlockable_stats: BTreeMap<UnlockableCategory, UnlockableCategoryStats>,
    #[serde(default)]
    pub unlocked_achievement_ids: BTreeSet<u32>,
    #[serde(default)]
    pub completed_challenge_ids: BTreeSet<u32>,
    pub characters: Vec<CharacterProgress>,
    pub recommendations: BTreeMap<RouteStrategy, Vec<RunRecommendation>>,
    pub warnings: Vec<String>,
}

/// 执行本地存档分析，严格分离解锁、收集、通关标记与待核实项。
pub fn analyze_save(
    save: &SaveSnapshot,
    catalog: &Catalog,
    version: GameVersion,
) -> AnalysisReport {
    let mut items = Vec::with_capacity(catalog.items.len());
    let mut quality_stats: BTreeMap<u8, QualityBucketStats> = BTreeMap::new();
    let mut pending_verification_count = 0usize;
    let mut unknown_quality_count = 0usize;

    for def in &catalog.items {
        let quality = def.quality_for(version);
        if quality.is_none() {
            unknown_quality_count += 1;
        }
        let analyzed = classify_item(def, save, version);
        if analyzed.state == ItemState::PendingVerification {
            pending_verification_count += 1;
        } else if let Some(q) = quality {
            let bucket = quality_stats.entry(q).or_default();
            bucket.total_verified_known_quality += 1;
            match analyzed.state {
                ItemState::UnlockedCollected => bucket.unlocked_collected += 1,
                ItemState::UnlockedUncollected => bucket.unlocked_uncollected += 1,
                ItemState::Locked => bucket.locked += 1,
                ItemState::DefaultUnlocked => {
                    bucket.default_unlocked += 1;
                    if analyzed.collected {
                        bucket.default_collected += 1;
                    }
                }
                ItemState::PendingVerification => {}
            }
        }
        items.push(analyzed);
    }

    // 字符进度与通关标记（独立于奖励成就是否已解锁）
    let mut characters = Vec::with_capacity(catalog.characters.len());
    for ch in &catalog.characters {
        let unlocked = if ch.id == 0 {
            Some(true)
        } else if ch.verification_status == VerificationStatus::PendingVerification {
            ch.unlock_achievement_id
                .map(|aid| save.is_achievement_unlocked(aid))
        } else {
            ch.unlock_achievement_id
                .map(|aid| save.is_achievement_unlocked(aid))
        };
        let marks = save
            .completion_marks
            .get(&ch.id)
            .cloned()
            .unwrap_or_default();
        let beaten_count = marks.values().filter(|m| m.is_beaten()).count();
        let hard_count = marks.values().filter(|m| m.is_hard()).count();
        let all_hard_complete = save.has_all_hard_marks(ch.id);

        characters.push(CharacterProgress {
            id: ch.id,
            name_zh: ch.name_zh.clone(),
            name_en: ch.name_en.clone(),
            is_tainted: ch.is_tainted,
            unlocked,
            unlock_achievement_id: ch.unlock_achievement_id,
            unlock_method_zh: ch.unlock_method_zh.clone(),
            marks,
            beaten_count,
            hard_count,
            all_hard_complete,
        });
    }

    let mut recommendations = BTreeMap::new();
    for strategy in RouteStrategy::ALL {
        recommendations.insert(
            strategy,
            build_recommendations(strategy, save, catalog, &items, version),
        );
    }

    let mut warnings = save.warnings.clone();
    if catalog.meta.completeness == "seed_verified_partial" {
        warnings.push(
            "当前内置为已核实的种子离线资料库，并非全量约 720 件道具；联网后可点击更新或运行 tools/sync_public_data.py 同步完整数据。".into(),
        );
    }

    let collected_items_count = catalog
        .items
        .iter()
        .filter(|x| save.is_item_collected(x.id))
        .count();
    let challenges_completed_count = CHALLENGES
        .iter()
        .filter(|c| save.completed_challenges.contains(&c.id))
        .count();
    let achievements_total = catalog.achievements.len().max(1);
    let achievements_unlocked = catalog
        .achievements
        .iter()
        .filter(|a| save.is_achievement_unlocked(a.id))
        .count();
    let hard_marks: usize = characters.iter().map(|c| c.hard_count).sum();
    let hard_marks_total = (characters.len() * MarkKind::ALL_POST_IT.len()).max(1);
    let items_total = catalog.items.len().max(1);

    let overall_percent = ((achievements_unlocked as f32 / achievements_total as f32) * 0.40
        + (collected_items_count as f32 / items_total as f32) * 0.25
        + (hard_marks as f32 / hard_marks_total as f32) * 0.25
        + (challenges_completed_count as f32 / TOTAL_CHALLENGES as f32) * 0.10)
        * 100.0;

    let dead_god = DeadGodProgress {
        achievements_unlocked,
        achievements_total,
        items_collected: collected_items_count,
        items_total,
        challenges_completed: challenges_completed_count,
        challenges_total: TOTAL_CHALLENGES,
        hard_marks,
        hard_marks_total,
        overall_percent: overall_percent.clamp(0.0, 100.0),
    };

    // 非道具掉落物（饰品 / 胶囊 / 塔罗牌与卡牌 / 符文与魂石 / 特殊掉落物）解锁分析
    let mut unlockables = Vec::with_capacity(catalog.unlockables.len());
    let mut unlockable_stats: BTreeMap<UnlockableCategory, UnlockableCategoryStats> = BTreeMap::new();
    for u in &catalog.unlockables {
        let unlocked = if u.default_unlocked {
            true
        } else if let Some(aid) = u.achievement_id {
            save.is_achievement_unlocked(aid)
        } else {
            true
        };
        let stat = unlockable_stats.entry(u.category).or_default();
        stat.total += 1;
        if unlocked {
            stat.unlocked += 1;
        } else {
            stat.locked += 1;
        }
        unlockables.push(AnalyzedUnlockable {
            id: u.id.clone(),
            numeric_id: u.numeric_id,
            category: u.category,
            name_zh: u.name_zh.clone(),
            name_en: u.name_en.clone(),
            effect_zh: u.effect_zh.clone(),
            achievement_id: u.achievement_id,
            unlocked,
            unlock_method_zh: u.unlock_method_zh.clone(),
            character_id: u.character_id,
            mark_kind: u.mark_kind,
            icon_filename: u.icon_filename.clone(),
            huiji_page: u.huiji_page.clone(),
        });
    }

    AnalysisReport {
        game_version: version,
        data_version: catalog.meta.data_version.clone(),
        catalog_completeness: catalog.meta.completeness.clone(),
        save_sha256: save.file_sha256.clone(),
        save_source_zh: save.source.display_zh().to_string(),
        checklist_layout_verified: save.checklist_layout_verified,
        total_items_in_catalog: catalog.items.len(),
        unlocked_achievements_count: save.unlocked_achievements.len(),
        collected_items_count,
        challenges_completed_count,
        dead_god,
        stats: save.stats.clone(),
        pending_verification_count,
        unknown_quality_count,
        quality_stats,
        items,
        unlockables,
        unlockable_stats,
        unlocked_achievement_ids: save.unlocked_achievements.clone(),
        completed_challenge_ids: save.completed_challenges.clone(),
        characters,
        recommendations,
        warnings,
    }
}

fn classify_item(def: &ItemDef, save: &SaveSnapshot, version: GameVersion) -> AnalyzedItem {
    let collected = save.is_item_collected(def.id);
    let quality = def.quality_for(version);

    let (state, unlocked) = if def.verification_status == VerificationStatus::PendingVerification {
        (ItemState::PendingVerification, None)
    } else if def.default_unlocked {
        (ItemState::DefaultUnlocked, Some(true))
    } else if let Some(aid) = def.achievement_id {
        if save.is_achievement_unlocked(aid) {
            let st = if collected {
                ItemState::UnlockedCollected
            } else {
                ItemState::UnlockedUncollected
            };
            (st, Some(true))
        } else {
            (ItemState::Locked, Some(false))
        }
    } else {
        (ItemState::PendingVerification, None)
    };

    let effect_tags = extract_item_tags(def);
    AnalyzedItem {
        id: def.id,
        name_zh: def.name_zh.clone(),
        name_en: def.name_en.clone(),
        item_type: def.item_type.clone(),
        quality,
        quality_rep: def.quality_rep,
        quality_rep_plus: def.quality_rep_plus,
        effect_zh: def.effect_zh.clone(),
        effect_tags,
        pools: def.pools.clone(),
        achievement_id: def.achievement_id,
        state,
        unlocked,
        collected,
        unlock_method_zh: def.unlock_method_zh.clone(),
        verification_status: def.verification_status,
        verification_note: def.verification_note.clone(),
        icon_filename: def.icon_filename.clone(),
        sources: def.sources.clone(),
    }
}

fn build_recommendations(
    strategy: RouteStrategy,
    save: &SaveSnapshot,
    catalog: &Catalog,
    analyzed_items: &[AnalyzedItem],
    version: GameVersion,
) -> Vec<RunRecommendation> {
    let item_map: HashMap<u32, &AnalyzedItem> = analyzed_items.iter().map(|i| (i.id, i)).collect();
    let char_name = |cid: u32| -> String {
        catalog
            .characters
            .iter()
            .find(|c| c.id == cid)
            .map(|c| c.name_zh.clone())
            .unwrap_or_else(|| format!("角色 #{cid}"))
    };

    match strategy {
        RouteStrategy::Quality4First => {
            recommend_by_item_quality(strategy, 4, save, catalog, &item_map, version, &char_name)
        }
        RouteStrategy::Quality3PlusFirst => {
            recommend_by_item_quality(strategy, 3, save, catalog, &item_map, version, &char_name)
        }
        RouteStrategy::CharacterUnlockFirst => {
            let mut recs = Vec::new();
            for ch in &catalog.characters {
                if ch.verification_status != VerificationStatus::Verified {
                    continue;
                }
                if let Some(aid) = ch.unlock_achievement_id {
                    if !save.is_achievement_unlocked(aid) {
                        // 按角色实际解锁条件绑定具体使用角色与 Boss（无法确定具体角色/Boss 时保持 None，界面不显示假图标占位）
                        let (req_char_id, req_mark): (Option<u32>, Option<MarkKind>) = if ch.is_tainted
                            && ch.id >= 17
                            && ch.id <= 33
                        {
                            (Some(ch.id - 17), Some(MarkKind::Beast))
                        } else {
                            match ch.id {
                                3 => (None, Some(MarkKind::Satan)),
                                4 | 9 => (None, Some(MarkKind::MomsHeart)),
                                11 => (Some(7), Some(MarkKind::Greedier)),
                                12 => (None, Some(MarkKind::Greedier)),
                                13 => (None, Some(MarkKind::MegaSatan)),
                                15 => (Some(8), Some(MarkKind::MomsHeart)),
                                16 => (None, Some(MarkKind::Mother)),
                                _ => (None, None),
                            }
                        };
                        let req_char_name = match req_char_id {
                            Some(cid) => char_name(cid),
                            None => "任意可用角色".into(),
                        };
                        let route_label = if ch.is_tainted {
                            "回溯家层（红钥匙/碎红钥匙）".to_string()
                        } else if let Some(mk) = req_mark {
                            mk.display_zh().to_string()
                        } else {
                            "按解锁条件安排".to_string()
                        };

                        recs.push(RunRecommendation {
                            strategy,
                            priority_score: if ch.is_tainted { 90 } else { 100 },
                            title: format!("解锁角色：{}", ch.name_zh),
                            character_id: req_char_id,
                            character_name_zh: req_char_name,
                            route_label_zh: route_label,
                            targets: vec![RecommendedTarget {
                                mark_kind: req_mark,
                                achievement_id: Some(aid),
                                reward_item_id: None,
                                reward_character_id: Some(ch.id),
                                reward_name_zh: ch.name_zh.clone(),
                                reward_quality: None,
                                kind_label_zh: "角色解锁".into(),
                            }],
                            conditions: if ch.is_tainted {
                                vec!["需在深牢 II 留存饰品生成碎红钥匙，或持有红钥匙打开父母卧室右侧暗门".into()]
                            } else {
                                Vec::new()
                            },
                            rationale: ch.unlock_method_zh.clone(),
                        });
                    }
                }
            }
            recs
        }
        RouteStrategy::MultiTargetSingleRun => {
            // 仅把路线兼容的「真正未解锁」目标组合成一局（跳过已解锁成就及已拥有/已收集奖励道具）
            let mut by_char: BTreeMap<u32, Vec<(&MarkKind, &crate::model::MarkRewardDef)>> =
                BTreeMap::new();
            for mr in &catalog.mark_rewards {
                if mr.verification_status != VerificationStatus::Verified {
                    continue;
                }
                if mr.mark_kind == MarkKind::AllHard {
                    continue;
                }
                let ach_done = mr
                    .achievement_id
                    .map(|aid| save.is_achievement_unlocked(aid))
                    .unwrap_or(false);
                if ach_done {
                    continue;
                }
                if let Some(iid) = mr.reward_item_id {
                    if let Some(it) = item_map.get(&iid) {
                        if it.state != ItemState::Locked || it.collected {
                            continue;
                        }
                    }
                }
                by_char.entry(mr.character_id).or_default().push((&mr.mark_kind, mr));
            }

            let mut recs = Vec::new();
            for (cid, entries) in by_char {
                let mut flexible = Vec::new();
                let mut chest = Vec::new();
                let mut dark = Vec::new();
                let mut mother = Vec::new();
                let mut beast = Vec::new();
                let mut greed = Vec::new();

                for (mk, mr) in entries {
                    match mk.route_group() {
                        RouteGroup::FlexibleMain => flexible.push((*mk, mr)),
                        RouteGroup::Chest => chest.push((*mk, mr)),
                        RouteGroup::DarkRoom => dark.push((*mk, mr)),
                        RouteGroup::CorpseMother => mother.push((*mk, mr)),
                        RouteGroup::HomeBeast => beast.push((*mk, mr)),
                        RouteGroup::Greed => greed.push((*mk, mr)),
                        RouteGroup::Meta => {}
                    }
                }

                // 可组合的独立路线桶：主线(Chest/DarkRoom)+Flexible、Mother、Beast、Greed
                if !chest.is_empty() || !flexible.is_empty() {
                    let mut combo = chest;
                    combo.extend(flexible.iter().copied());
                    if !combo.is_empty() {
                        recs.push(build_combo_rec(
                            strategy,
                            cid,
                            &char_name(cid),
                            "主线（教堂/宝箱 + 兼容支线节点）",
                            &combo,
                            &item_map,
                            version,
                        ));
                    }
                }
                if !dark.is_empty() {
                    let mut combo = dark;
                    combo.extend(flexible.iter().copied());
                    recs.push(build_combo_rec(
                        strategy,
                        cid,
                        &char_name(cid),
                        "主线（阴间/黑暗房间 + 兼容支线节点）",
                        &combo,
                        &item_map,
                        version,
                    ));
                }
                if !mother.is_empty() {
                    recs.push(build_combo_rec(
                        strategy,
                        cid,
                        &char_name(cid),
                        "腐尸线（母亲，不可与祸兽/贪婪混搭）",
                        &mother,
                        &item_map,
                        version,
                    ));
                }
                if !beast.is_empty() {
                    recs.push(build_combo_rec(
                        strategy,
                        cid,
                        &char_name(cid),
                        "回溯线（祸兽，不可与母亲/宝箱/贪婪混搭）",
                        &beast,
                        &item_map,
                        version,
                    ));
                }
                if !greed.is_empty() {
                    recs.push(build_combo_rec(
                        strategy,
                        cid,
                        &char_name(cid),
                        "贪婪模式（独立模式）",
                        &greed,
                        &item_map,
                        version,
                    ));
                }
            }
            recs.sort_by(|a, b| b.priority_score.cmp(&a.priority_score));
            recs
        }
        RouteStrategy::AllAchievementsFirst => {
            // 全成就优先：严格仅展示尚未解锁的成就与道具（已解锁或已收集拥有的道具自动过滤，不再出现）
            let mut recs = Vec::new();
            for mr in &catalog.mark_rewards {
                if mr.verification_status != VerificationStatus::Verified {
                    continue;
                }
                let mark_missing = if mr.mark_kind == MarkKind::AllHard {
                    !save.has_all_hard_marks(mr.character_id)
                } else {
                    !save.mark_for(mr.character_id, mr.mark_kind).is_hard()
                };
                let ach_unlocked = mr
                    .achievement_id
                    .map(|aid| save.is_achievement_unlocked(aid))
                    .unwrap_or(false);

                if ach_unlocked || !mark_missing {
                    continue;
                }
                if let Some(iid) = mr.reward_item_id {
                    if let Some(it) = item_map.get(&iid) {
                        if it.state != ItemState::Locked || it.collected {
                            continue;
                        }
                    }
                }

                let reward_quality = mr
                    .reward_item_id
                    .and_then(|iid| catalog.items.iter().find(|i| i.id == iid))
                    .and_then(|i| i.quality_for(version));

                let mut note = format!(
                    "{} -> {}（奖励：{}）",
                    char_name(mr.character_id),
                    mr.mark_kind.display_zh(),
                    mr.reward_name_zh
                );
                if mr.mark_kind == MarkKind::AllHard {
                    note.push_str("（汇总目标，需多局完成全部困难标记）");
                }

                let conditions = mr
                    .mark_kind
                    .conditions_zh()
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect();

                recs.push(RunRecommendation {
                    strategy,
                    priority_score: if mr.mark_kind == MarkKind::AllHard { 80 } else { 95 },
                    title: format!("{} · {}", char_name(mr.character_id), mr.mark_kind.display_zh()),
                    character_id: Some(mr.character_id),
                    character_name_zh: char_name(mr.character_id),
                    route_label_zh: mr.mark_kind.display_zh().to_string(),
                    targets: vec![RecommendedTarget {
                        mark_kind: Some(mr.mark_kind),
                        achievement_id: mr.achievement_id,
                        reward_item_id: mr.reward_item_id,
                        reward_character_id: None,
                        reward_name_zh: mr.reward_name_zh.clone(),
                        reward_quality,
                        kind_label_zh: "未解锁成就/标记".into(),
                    }],
                    conditions,
                    rationale: note,
                });
            }
            recs.sort_by(|a, b| b.priority_score.cmp(&a.priority_score));
            recs
        }
    }
}

fn recommend_by_item_quality(
    strategy: RouteStrategy,
    min_quality: u8,
    save: &SaveSnapshot,
    catalog: &Catalog,
    item_map: &HashMap<u32, &AnalyzedItem>,
    version: GameVersion,
    char_name: &impl Fn(u32) -> String,
) -> Vec<RunRecommendation> {
    let mut recs = Vec::new();
    for mr in &catalog.mark_rewards {
        if mr.verification_status != VerificationStatus::Verified {
            continue;
        }
        let Some(item_id) = mr.reward_item_id else {
            continue;
        };
        let Some(item) = item_map.get(&item_id) else {
            continue;
        };
        // 关键规则：
        // 1. 排除待核实道具
        // 2. 道具推荐只关注“既未解锁也未收集拥有”的未解锁项！
        if item.state != ItemState::Locked || item.collected {
            continue;
        }
        let Some(q) = item.quality else {
            continue;
        };
        if q < min_quality {
            continue;
        }

        // 确保未重复推荐已解锁成就
        if let Some(aid) = mr.achievement_id {
            if save.is_achievement_unlocked(aid) {
                continue;
            }
        }

        let _ = version;
        let mut conditions:Vec<String> = mr
            .mark_kind
            .conditions_zh()
            .iter()
            .map(|s| (*s).to_string())
            .collect();

        let locked_char=catalog.characters.iter().find(|c| c.id==mr.character_id && c.unlock_achievement_id.is_some_and(|a|!save.is_achievement_unlocked(a)));
        if let Some(c)=locked_char { conditions.insert(0,format!("先解锁{} · {}",c.name_zh,c.unlock_method_zh)); }
        recs.push(RunRecommendation {
            strategy,
            priority_score: (if locked_char.is_some(){-12}else{0})+i32::from(q) * 25 + if mr.mark_kind == MarkKind::AllHard { -10 } else { 0 },
            title: format!("解锁 Q{q} {}（{}）", item.name_zh, char_name(mr.character_id)),
            character_id: Some(mr.character_id),
            character_name_zh: char_name(mr.character_id),
            route_label_zh: mr.mark_kind.display_zh().to_string(),
            targets: vec![RecommendedTarget {
                mark_kind: Some(mr.mark_kind),
                achievement_id: mr.achievement_id,
                reward_item_id: Some(item.id),
                reward_character_id: None,
                reward_name_zh: item.name_zh.clone(),
                reward_quality: Some(q),
                kind_label_zh: format!("Q{q} 道具解锁"),
            }],
            conditions,
            rationale: item.unlock_method_zh.clone(),
        });
    }
    recs.sort_by(|a, b| b.priority_score.cmp(&a.priority_score));
    recs
}

fn build_combo_rec(
    strategy: RouteStrategy,
    character_id: u32,
    character_name_zh: &str,
    route_label_zh: &str,
    combo: &[(MarkKind, &crate::model::MarkRewardDef)],
    item_map: &HashMap<u32, &AnalyzedItem>,
    version: GameVersion,
) -> RunRecommendation {
    let _ = version;
    let mut targets = Vec::new();
    let mut conditions = Vec::new();
    let mut seen_cond = std::collections::HashSet::new();

    for (mk, mr) in combo {
        let q = mr
            .reward_item_id
            .and_then(|iid| item_map.get(&iid))
            .and_then(|i| i.quality);
        targets.push(RecommendedTarget {
            mark_kind: Some(*mk),
            achievement_id: mr.achievement_id,
            reward_item_id: mr.reward_item_id,
            reward_character_id: None,
            reward_name_zh: mr.reward_name_zh.clone(),
            reward_quality: q,
            kind_label_zh: mk.display_zh().to_string(),
        });
        for &c in mk.conditions_zh() {
            if seen_cond.insert(c) {
                conditions.push(c.to_string());
            }
        }
    }

    let score = (targets.len() as i32) * 30
        + targets
            .iter()
            .filter_map(|t| t.reward_quality)
            .map(|q| i32::from(q) * 5)
            .sum::<i32>();

    RunRecommendation {
        strategy,
        priority_score: score,
        title: format!("{} · {} 个兼容目标", character_name_zh, targets.len()),
        character_id: Some(character_id),
        character_name_zh: character_name_zh.to_string(),
        route_label_zh: route_label_zh.to_string(),
        targets,
        conditions,
        rationale: "仅组合路线兼容的通关标记；限时与随机入口条件已单独标注。".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_store::load_embedded_catalog;
    use crate::model::SaveSource;
    use crate::save_parser::{build_synthetic_save, parse_save_bytes, SyntheticSaveSpec};

    #[test]
    fn rock_bottom_quality_differs_between_rep_and_rep_plus() {
        let catalog = load_embedded_catalog().unwrap();
        let bytes = build_synthetic_save(&SyntheticSaveSpec::default());
        let save = parse_save_bytes(&bytes, SaveSource::ExternalImported, &Default::default()).unwrap();

        let rep = analyze_save(&save, &catalog, GameVersion::Repentance);
        let rep_plus = analyze_save(&save, &catalog, GameVersion::RepentancePlus);

        let rb_rep = rep.items.iter().find(|i| i.id == 562).unwrap();
        let rb_plus = rep_plus.items.iter().find(|i| i.id == 562).unwrap();
        assert_eq!(rb_rep.quality, Some(3));
        assert_eq!(rb_plus.quality, Some(4));
        assert_eq!(rb_plus.state, ItemState::Locked);
    }

    #[test]
    fn unlocked_or_collected_items_are_excluded_from_all_next_run_recommendations() {
        let catalog = load_embedded_catalog().unwrap();
        let mut spec = SyntheticSaveSpec::default();
        // 已解锁错误王冠成就 491，且已收集 C562 谷底石（即使成就未解锁）
        spec.unlocked_achievements = vec![491];
        spec.collected_items = vec![562];
        let bytes = build_synthetic_save(&spec);
        let save = parse_save_bytes(&bytes, SaveSource::ExternalImported, &spec.layout).unwrap();

        let report = analyze_save(&save, &catalog, GameVersion::RepentancePlus);
        let gc = report.items.iter().find(|i| i.id == 689).unwrap();
        assert_eq!(gc.state, ItemState::UnlockedUncollected);

        for strategy in [
            RouteStrategy::Quality4First,
            RouteStrategy::Quality3PlusFirst,
            RouteStrategy::MultiTargetSingleRun,
            RouteStrategy::AllAchievementsFirst,
        ] {
            let recs = &report.recommendations[&strategy];
            assert!(
                !recs
                    .iter()
                    .any(|r| r.targets.iter().any(|t| t.reward_item_id == Some(689))),
                "策略 {:?} 必须跳过已解锁的错误王冠",
                strategy
            );
            assert!(
                !recs
                    .iter()
                    .any(|r| r.targets.iter().any(|t| t.reward_item_id == Some(562))),
                "策略 {:?} 必须跳过已收集拥有的谷底石",
                strategy
            );
        }
    }

    #[test]
    fn pending_verification_and_unknown_quality_excluded_from_definite_stats() {
        let mut catalog = load_embedded_catalog().unwrap();
        for i in &mut catalog.items {
            if [723,651,669].contains(&i.id) { i.verification_status=VerificationStatus::PendingVerification; }
            if i.id==1 { i.quality_rep = None; i.quality_rep_plus = None; }
        }
        let bytes = build_synthetic_save(&SyntheticSaveSpec::default());
        let save = parse_save_bytes(&bytes, SaveSource::ExternalImported, &Default::default()).unwrap();

        let report = analyze_save(&save, &catalog, GameVersion::RepentancePlus);
        // C723 倒转骰子 / C651 伯列恒之星 / C669 香肠 当前待核实
        let spindown = report.items.iter().find(|i| i.id == 723).unwrap();
        assert_eq!(spindown.state, ItemState::PendingVerification);
        assert!(report.pending_verification_count >= 3);
        assert!(report.unknown_quality_count >= 1);

        // 确定缺项推荐不包含待核实道具
        let q4_recs = &report.recommendations[&RouteStrategy::Quality4First];
        assert!(!q4_recs.iter().any(|r| r.targets.iter().any(|t| t.reward_item_id == Some(723))));

        // 分品质统计总数不包含品质未知或待核实项
        let counted: usize = report
            .quality_stats
            .values()
            .map(|b| b.total_verified_known_quality)
            .sum();
        assert_eq!(
            counted,
            report
                .items
                .iter()
                .filter(|i| i.state != ItemState::PendingVerification && i.quality.is_some())
                .count()
        );
    }

    #[test]
    fn multi_target_never_mixes_incompatible_endings() {
        let catalog = load_embedded_catalog().unwrap();
        let bytes = build_synthetic_save(&SyntheticSaveSpec::default());
        let save = parse_save_bytes(&bytes, SaveSource::ExternalImported, &Default::default()).unwrap();
        let report = analyze_save(&save, &catalog, GameVersion::RepentancePlus);

        for rec in &report.recommendations[&RouteStrategy::MultiTargetSingleRun] {
            let has_mother = rec.targets.iter().any(|t| t.mark_kind == Some(MarkKind::Mother));
            let has_beast = rec.targets.iter().any(|t| t.mark_kind == Some(MarkKind::Beast));
            let has_greed = rec.targets.iter().any(|t| t.mark_kind == Some(MarkKind::Greedier));
            assert!(
                !(has_mother && has_beast),
                "单局多目标不可混搭母亲与祸兽: {:?}",
                rec.title
            );
            assert!(
                !(has_greed && (has_mother || has_beast)),
                "单局多目标不可混搭贪婪与主线: {:?}",
                rec.title
            );
        }
    }
}
