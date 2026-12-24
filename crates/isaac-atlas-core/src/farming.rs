//! 「差最后几件拿死神」未收集道具按道具池 + 效果标签 + 解锁状态聚合与同局组合速刷建议引擎。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::analyzer::{AnalysisReport, AnalyzedItem};
use crate::effect_tags::EffectTag;
use crate::model::ItemState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FarmingItemEntry {
    pub id: u32,
    pub name_zh: String,
    pub name_en: String,
    pub quality: Option<u8>,
    pub default_unlocked: bool,
    pub unlocked: bool,
    pub effect_summary_zh: String,
    pub effect_tags: Vec<EffectTag>,
    pub unlock_method_zh: String,
    pub all_pools: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolFarmingGroup {
    pub pool_name_zh: String,
    pub scarcity_rank: u8,
    pub strategy_tip_zh: String,
    pub combo_advice_zh: String,
    pub unlocked_count: usize,
    pub locked_count: usize,
    /// 当前已解锁/初始可用、可直接同局刷出的未收集道具
    pub items: Vec<FarmingItemEntry>,
    /// 同池尚未解锁的道具（便于先解锁再同局一并收尾）
    pub locked_items: Vec<FarmingItemEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FarmingGuideReport {
    pub total_uncollected: usize,
    pub unlocked_uncollected: usize,
    pub default_uncollected: usize,
    pub locked_uncollected: usize,
    pub active_effect_tag: Option<EffectTag>,
    pub groups: Vec<PoolFarmingGroup>,
}

/// 根据道具池名称返回稀缺度排序权重（越小越难刷、越应优先关注）与针对性速刷技巧。
fn pool_scarcity_and_tip(pool: &str) -> (u8, &'static str, &'static str) {
    let lower = pool.to_ascii_lowercase();
    if pool.contains("超隐") || lower.contains("ultra") {
        (
            2,
            "超级隐藏房池：借助【红钥匙 / 碎裂的钥匙 / 堕化该隐魂石】开红房直达超隐，或留给【死亡证明】直接收尾。",
            "红钥匙 / 死亡证明",
        )
    } else if pool.contains("隐藏") || lower.contains("secret") {
        (
            1,
            "隐藏房池最稀缺：推荐用【以撒+D6 / 移动盒子+重随】在隐藏房生成底座狂刷，或带【审判？/ 星星？】倒转塔罗牌在隐藏房生底座。",
            "以撒+D6 / 倒转审判？同局重随",
        )
    } else if pool.contains("星象") || lower.contains("planetarium") {
        (
            3,
            "星象房池：前两层跳过宝箱房把星象房概率堆至 41%+，配合【水晶球 / 望远镜片 / 魔法八号球】高效补全。",
            "跳宝箱房 + 望远镜片 / 重随",
        )
    } else if pool.contains("天使") || lower.contains("angel") {
        (
            4,
            "天使房池：推荐【抹大拉】一层献祭房第 6/7 次直接拿天使池道具，或用【以撒 / 堕化以撒】跳恶魔房走天使路线配重随。",
            "抹大拉献祭房 / 以撒+D6 走天使线",
        )
    } else if pool.contains("恶魔") || lower.contains("devil") {
        (
            5,
            "恶魔房池：用【阿撒泻勒 / 游魂（免费拿）】或【堕化以撒】速推二层进恶魔房，搭配【D6 / 永恒D6 / 羊头】高频刷池。",
            "游魂 / 堕化以撒 + D6 刷恶魔池",
        )
    } else if pool.contains("贪婪") || lower.contains("greed") {
        (
            6,
            "贪婪模式池：进入贪婪模式凑【D20 破局 / 商店补货+折扣 / 混沌】可单局横扫大量贪婪专属道具。",
            "贪婪模式 D20 / 补货破局",
        )
    } else if pool.contains("诅咒") || lower.contains("curse") {
        (
            7,
            "诅咒房池：用【游魂 / 飞行角色】无伤进出每层诅咒房，或配合【红箱子】刷出底座再重随。",
            "游魂无伤进诅咒房 + 重随",
        )
    } else if pool.contains("商店") || lower.contains("shop") {
        (
            8,
            "商店池：用【堕化店主】或【店主 / 该隐】配合补货与商店刷新机，一局即可点亮大量商店未收集道具。",
            "堕化店主 / 补货刷商店",
        )
    } else if pool.contains("头目") || pool.contains("首领") || lower.contains("boss") {
        (
            9,
            "头目房池：正常推图自然产出最多，也可搭配【堕化以撒】二选一快速收尾。",
            "堕化以撒双底座快速过池",
        )
    } else if pool.contains("宝箱") || lower.contains("treasure") {
        (
            10,
            "宝箱房池（道具总数最大）：推荐用【伊甸 / 堕化以撒 / 以撒(D6)】刷一层开局，或用【R 键】长局循环扫池。",
            "以撒(D6) / 堕化以撒 / R 键扫池",
        )
    } else {
        (
            11,
            "特殊/混合池：可借助【混沌】打乱池子、或用【死亡证明 / 底座重随】快速点亮图鉴。",
            "混沌 / 死亡证明收尾",
        )
    }
}

fn short_effect_preview(effect: &str) -> String {
    let clean = effect.trim();
    if clean.chars().count() <= 38 {
        clean.to_string()
    } else {
        let s: String = clean.chars().take(36).collect();
        format!("{s}…")
    }
}

fn make_entry(item: &AnalyzedItem, unlocked: bool) -> FarmingItemEntry {
    FarmingItemEntry {
        id: item.id,
        name_zh: item.name_zh.clone(),
        name_en: item.name_en.clone(),
        quality: item.quality,
        default_unlocked: item.state == ItemState::DefaultUnlocked,
        unlocked,
        effect_summary_zh: short_effect_preview(&item.effect_zh),
        effect_tags: item.effect_tags.clone(),
        unlock_method_zh: item.unlock_method_zh.clone(),
        all_pools: item.pools.clone(),
    }
}

/// 聚合所有未收集道具（同时区分「已解锁可立刻刷」与「同池仍未解锁」），支持按效果标签过滤并生成组合建议。
pub fn build_uncollected_farming_plan_filtered(
    report: &AnalysisReport,
    tag_filter: Option<EffectTag>,
) -> FarmingGuideReport {
    let mut unlocked_uncollected = 0usize;
    let mut default_uncollected = 0usize;
    let mut locked_uncollected = 0usize;

    let mut by_pool_unlocked: BTreeMap<String, Vec<FarmingItemEntry>> = BTreeMap::new();
    let mut by_pool_locked: BTreeMap<String, Vec<FarmingItemEntry>> = BTreeMap::new();

    for item in &report.items {
        if let Some(tag) = tag_filter {
            if !item.effect_tags.contains(&tag) {
                continue;
            }
        }

        let (is_target, is_unlocked) = match item.state {
            ItemState::UnlockedUncollected => {
                unlocked_uncollected += 1;
                (true, true)
            }
            ItemState::DefaultUnlocked if !item.collected => {
                default_uncollected += 1;
                (true, true)
            }
            ItemState::Locked => {
                locked_uncollected += 1;
                (true, false)
            }
            _ => (false, false),
        };
        if !is_target {
            continue;
        }

        let entry = make_entry(item, is_unlocked);
        let target_map = if is_unlocked {
            &mut by_pool_unlocked
        } else {
            &mut by_pool_locked
        };
        if item.pools.is_empty() {
            target_map
                .entry("其他 / 特殊道具池".to_string())
                .or_default()
                .push(entry);
        } else {
            for pool in &item.pools {
                target_map
                    .entry(pool.clone())
                    .or_default()
                    .push(entry.clone());
            }
        }
    }

    let mut all_pools: Vec<String> = by_pool_unlocked
        .keys()
        .chain(by_pool_locked.keys())
        .cloned()
        .collect();
    all_pools.sort();
    all_pools.dedup();

    let mut groups: Vec<PoolFarmingGroup> = all_pools
        .into_iter()
        .map(|pool_name_zh| {
            let mut items = by_pool_unlocked.remove(&pool_name_zh).unwrap_or_default();
            let mut locked_items = by_pool_locked.remove(&pool_name_zh).unwrap_or_default();

            let sorter = |a: &FarmingItemEntry, b: &FarmingItemEntry| {
                b.quality
                    .unwrap_or(0)
                    .cmp(&a.quality.unwrap_or(0))
                    .then_with(|| a.id.cmp(&b.id))
            };
            items.sort_by(sorter);
            locked_items.sort_by(sorter);

            let unlocked_count = items.len();
            let locked_count = locked_items.len();
            let total_pool_gap = unlocked_count + locked_count;
            let (scarcity_rank, tip, combo_method) = pool_scarcity_and_tip(&pool_name_zh);

            let tag_prefix = tag_filter
                .map(|t| format!("含【{}】效果的", t.label_zh()))
                .unwrap_or_default();
            let combo_advice_zh = if unlocked_count > 0 && locked_count > 0 {
                let first_locked = locked_items
                    .first()
                    .map(|x| x.name_zh.as_str())
                    .unwrap_or("");
                format!(
                    "想补{tag_prefix}{pool_name_zh}池：共差 {total_pool_gap} 件，其中 {unlocked_count} 件已解锁可立即用「{combo_method}」同局刷；另 {locked_count} 件待解锁（如 {first_locked}），可先在反查向导补前置。"
                )
            } else if unlocked_count > 0 {
                format!(
                    "想补{tag_prefix}{pool_name_zh}池：所缺 {unlocked_count} 件均已解锁！推荐直接用「{combo_method}」集中收尾。"
                )
            } else {
                format!(
                    "想补{tag_prefix}{pool_name_zh}池：当前缺失的 {locked_count} 件均尚未解锁，建议先点击条目反查解锁前置。"
                )
            };

            PoolFarmingGroup {
                pool_name_zh,
                scarcity_rank,
                strategy_tip_zh: tip.to_string(),
                combo_advice_zh,
                unlocked_count,
                locked_count,
                items,
                locked_items,
            }
        })
        .collect();

    groups.sort_by(|a, b| {
        a.scarcity_rank
            .cmp(&b.scarcity_rank)
            .then_with(|| b.unlocked_count.cmp(&a.unlocked_count))
            .then_with(|| b.locked_count.cmp(&a.locked_count))
    });

    FarmingGuideReport {
        total_uncollected: unlocked_uncollected + default_uncollected,
        unlocked_uncollected,
        default_uncollected,
        locked_uncollected,
        active_effect_tag: tag_filter,
        groups,
    }
}

/// 兼容旧调用签名：不带效果标签过滤的未收集道具池聚合。
pub fn build_uncollected_farming_plan(report: &AnalysisReport) -> FarmingGuideReport {
    build_uncollected_farming_plan_filtered(report, None)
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
    fn farming_plan_groups_unlocked_uncollected_by_pool() {
        let catalog = load_embedded_catalog().unwrap();
        let mut spec = SyntheticSaveSpec::default();
        spec.unlocked_achievements = vec![491];
        let snap = parse_save_bytes(
            &build_synthetic_save(&spec),
            SaveSource::ExternalImported,
            &ChecklistLayout::default(),
        )
        .unwrap();
        let report = analyze_save(&snap, &catalog, GameVersion::RepentancePlus);
        let guide = build_uncollected_farming_plan(&report);
        assert!(guide.total_uncollected > 0);
        assert!(guide.unlocked_uncollected >= 1);
        assert!(!guide.groups.is_empty());
        assert!(guide
            .groups
            .windows(2)
            .all(|w| w[0].scarcity_rank <= w[1].scarcity_rank));

        // 效果标签过滤测试：按「复活」过滤后所有返回条目都应包含 Revive 标签
        let revive_guide =
            build_uncollected_farming_plan_filtered(&report, Some(EffectTag::Revive));
        assert!(!revive_guide.groups.is_empty());
        for g in &revive_guide.groups {
            assert!(g.combo_advice_zh.contains("复活"));
            for it in g.items.iter().chain(g.locked_items.iter()) {
                assert!(it.effect_tags.contains(&EffectTag::Revive));
            }
        }
    }
}
