//! 道具效果语义标签提取、中文民间别名归一与自然语言意图检索解析器。

use serde::{Deserialize, Serialize};

use crate::model::ItemDef;

/// 玩家高频关心的道具效果语义标签。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectTag {
    Revive,
    TearsUp,
    DamageUp,
    Flight,
    SecretRoom,
    Reroll,
    HealShield,
    TearMod,
    Familiar,
    Economy,
    StatsAll,
}

impl EffectTag {
    pub const ALL: [EffectTag; 11] = [
        EffectTag::Revive,
        EffectTag::TearsUp,
        EffectTag::DamageUp,
        EffectTag::Flight,
        EffectTag::SecretRoom,
        EffectTag::Reroll,
        EffectTag::HealShield,
        EffectTag::TearMod,
        EffectTag::Familiar,
        EffectTag::Economy,
        EffectTag::StatsAll,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            EffectTag::Revive => "复活",
            EffectTag::TearsUp => "加射速",
            EffectTag::DamageUp => "加伤害",
            EffectTag::Flight => "飞行",
            EffectTag::SecretRoom => "隐藏房/开墙",
            EffectTag::Reroll => "重随/骰子",
            EffectTag::HealShield => "回血/护盾",
            EffectTag::TearMod => "眼泪特效",
            EffectTag::Familiar => "跟班/召唤",
            EffectTag::Economy => "经济/掉落",
            EffectTag::StatsAll => "全属性",
        }
    }

    pub fn query_hints(self) -> &'static [&'static str] {
        match self {
            EffectTag::Revive => &["复活", "额外生命", "多一条命", "免死", "死后", "重生", "1up"],
            EffectTag::TearsUp => &["射速", "攻速", "眼泪延迟", "射速上限", "tears"],
            EffectTag::DamageUp => &["伤害", "攻击", "倍率", "输出", "damage", "dmg"],
            EffectTag::Flight => &["飞行", "飞起来", "翅膀", "无视地形", "flight"],
            EffectTag::SecretRoom => &["隐藏房", "超隐", "红房", "红门", "透视", "开墙", "炸墙", "地图", "secret"],
            EffectTag::Reroll => &["重随", "骰子", "刷新底座", "reroll", "d6", "d100", "d20"],
            EffectTag::HealShield => &["回血", "治疗", "回复", "护盾", "无敌", "神圣斗篷", "魂心", "黑心", "红心容器", "血量"],
            EffectTag::TearMod => &["追踪", "穿透", "硫磺火", "激光", "分裂", "爆炸", "毒", "燃烧", "冰冻", "科技", "妈刀", "反弹"],
            EffectTag::Familiar => &["跟班", "环绕", "召唤", "苍蝇", "蜘蛛", "宝宝", "魂火", "familiar"],
            EffectTag::Economy => &["硬币", "金钱", "商店", "折扣", "打折", "钥匙", "炸弹", "电池", "掉落", "胶囊", "卡牌"],
            EffectTag::StatsAll => &["全属性", "所有属性", "多项属性", "all stats"],
        }
    }
}

/// 将玩家输入的民间旧称与灰机官方译名归一化，保证搜“里以撒”“药丸”“撒旦”“Boss房”都能命中。
pub fn normalize_search_aliases(input: &str) -> String {
    let mut s = input.trim().to_ascii_lowercase();
    for (from, to) in [
        ("撒旦", "撒但"),
        ("药丸", "胶囊"),
        ("首领房", "头目房"),
        ("boss房", "头目房"),
        ("boss 房", "头目房"),
        ("bossrush", "头目车轮战"),
        ("boss rush", "头目车轮战"),
        ("里以撒", "堕化以撒"),
        ("里抹大拉", "堕化抹大拉"),
        ("里该隐", "堕化该隐"),
        ("里犹大", "堕化犹大"),
        ("里???", "堕化???"),
        ("里夏娃", "堕化夏娃"),
        ("里参孙", "堕化参孙"),
        ("里阿撒泻勒", "堕化阿撒泻勒"),
        ("里拉撒路", "堕化拉撒路"),
        ("里伊甸", "堕化伊甸"),
        ("里游魂", "堕化游魂"),
        ("里莉莉丝", "堕化莉莉丝"),
        ("里店主", "堕化店主"),
        ("里亚玻伦", "堕化亚玻伦"),
        ("里遗骸", "堕化遗骸"),
        ("里伯大尼", "堕化伯大尼"),
        ("里雅各", "堕化雅各"),
        ("里角色", "堕化角色"),
        ("店长", "店主"),
        ("失落", "游魂"),
        ("蓝人", "???"),
        ("缄默", "死寂"),
        ("狂乱", "精神错乱"),
        ("野兽", "祸兽"),
        ("妈心", "妈妈的心"),
    ] {
        if s.contains(from) {
            s = s.replace(from, to);
        }
    }
    s
}

/// 从道具的中文效果、类型与道具池自动提取语义标签。
pub fn extract_item_tags_from_parts(
    name_zh: &str,
    name_en: &str,
    effect_zh: &str,
    item_type: &str,
    pools: &[String],
) -> Vec<EffectTag> {
    let text = format!(
        "{} {} {} {}",
        name_zh.to_ascii_lowercase(),
        name_en.to_ascii_lowercase(),
        effect_zh.to_ascii_lowercase(),
        pools.join(" ").to_ascii_lowercase()
    );
    let mut tags = Vec::new();

    let has_any = |words: &[&str]| words.iter().any(|w| text.contains(w));

    if has_any(&["复活", "重生", "额外生命", "死亡时", "死后变为", "1up", "1-up", "dead cat", "nine lives", "九命", "犹大之影", "拉撒路的破布", "安卡"]) {
        tags.push(EffectTag::Revive);
    }
    if has_any(&["射速", "眼泪延迟", "发射速度", "tears up", "+射速", "射速+"])
        && !text.contains("射速降低")
        && !text.contains("射速-")
    {
        tags.push(EffectTag::TearsUp);
    }
    if has_any(&["伤害+", "+伤害", "伤害提升", "伤害翻倍", "伤害倍率", "攻击力", "造成双倍伤害", "×1.5", "x1.5", "x2", "×2", "damage up"]) {
        tags.push(EffectTag::DamageUp);
    }
    if has_any(&["飞行", "获得飞行", "可以飞行", "翅膀", "flight"]) {
        tags.push(EffectTag::Flight);
    }
    if has_any(&["隐藏房", "超级隐藏", "红房间", "红钥匙", "显示地图", "显示所有房间", "显示隐藏", "透视", "炸开", "通往隐藏", "打开隐藏", "蓝色地图", "x光", "x-ray", "红门"]) {
        tags.push(EffectTag::SecretRoom);
    }
    if has_any(&["重随", "reroll", "重置房间内", "替换当前房间", "骰子", "d6", "d100", "d20", "d4", "永久重随"]) {
        tags.push(EffectTag::Reroll);
    }
    if has_any(&["回复", "恢复", "治疗", "护盾", "无敌", "抵挡一次伤害", "魂心", "黑心", "骨心", "红心容器", "心之容器", "神圣斗篷", "满血"]) {
        tags.push(EffectTag::HealShield);
    }
    if has_any(&["追踪", "穿透", "硫磺火", "激光", "分裂", "爆炸", "毒性", "中毒", "燃烧", "冰冻", "石化", "魅惑", "恐惧", "反弹", "光环", "科技", "蓄力"]) {
        tags.push(EffectTag::TearMod);
    }
    if item_type.eq_ignore_ascii_case("familiar")
        || has_any(&["跟班", "环绕物", "召唤", "蓝苍蝇", "蓝蜘蛛", "魂火", "轨道"])
    {
        tags.push(EffectTag::Familiar);
    }
    if has_any(&["硬币", "金钱", "商店打折", "半价", "掉落钥匙", "掉落炸弹", "掉落硬币", "掉落胶囊", "掉落卡牌", "生成硬币", "免费购买", "充能", "电池"]) {
        tags.push(EffectTag::Economy);
    }
    if has_any(&["全属性", "所有属性", "伤害、射速", "移速、射速"]) {
        tags.push(EffectTag::StatsAll);
    }

    tags
}

pub fn extract_item_tags(item: &ItemDef) -> Vec<EffectTag> {
    extract_item_tags_from_parts(
        &item.name_zh,
        &item.name_en,
        &item.effect_zh,
        &item.item_type,
        &item.pools,
    )
}

/// 解析自然语言效果检索意图，例如：
/// - “能复活的道具” -> tags=[Revive]
/// - “加射速的被动” -> tags=[TearsUp], item_type=Some("passive")
/// - “解锁后能进隐藏房” -> tags=[SecretRoom], prefer_locked=true
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedEffectQuery {
    pub tags: Vec<EffectTag>,
    pub item_type: Option<&'static str>,
    pub prefer_locked: bool,
    pub prefer_uncollected: bool,
    pub residual_keywords: Vec<String>,
}

impl ParsedEffectQuery {
    pub fn has_structured_intent(&self) -> bool {
        !self.tags.is_empty()
            || self.item_type.is_some()
            || self.prefer_locked
            || self.prefer_uncollected
    }
}

pub fn parse_effect_query(raw: &str) -> ParsedEffectQuery {
    let norm = normalize_search_aliases(raw);
    if norm.is_empty() {
        return ParsedEffectQuery::default();
    }

    let mut out = ParsedEffectQuery::default();

    // 1. 解析道具类型意图
    if norm.contains("被动") {
        out.item_type = Some("passive");
    } else if norm.contains("主动") {
        out.item_type = Some("active");
    } else if norm.contains("跟班") && !norm.contains("主动") {
        out.tags.push(EffectTag::Familiar);
    }

    // 2. 解析解锁/收集状态意图
    if norm.contains("解锁后") || norm.contains("未解锁") || norm.contains("还没解锁") {
        out.prefer_locked = true;
    }
    if norm.contains("未收集") || norm.contains("没捡过") || norm.contains("没拿过") {
        out.prefer_uncollected = true;
    }

    // 3. 解析语义标签
    for tag in EffectTag::ALL {
        if tag.query_hints().iter().any(|kw| norm.contains(kw)) && !out.tags.contains(&tag) {
            out.tags.push(tag);
        }
    }

    // 4. 若没有识别出结构化自然语言意图，保留原始分词用于常规文本匹配；
    //    若已有结构化意图，仅保留未被意图词覆盖的额外关键词（如具体池子或道具名片段）。
    let stop_phrases = [
        "能复活的道具",
        "复活的道具",
        "加射速的被动",
        "加伤害的被动",
        "解锁后能进隐藏房",
        "能进隐藏房",
        "进隐藏房",
        "解锁后",
        "未解锁",
        "还没解锁",
        "未收集",
        "的道具",
        "道具",
        "被动",
        "主动",
        "能",
        "可以",
        "带",
        "有",
        "的",
    ];
    if !out.has_structured_intent() {
        out.residual_keywords = norm
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect();
    } else {
        let mut stripped = norm.clone();
        for sp in stop_phrases {
            stripped = stripped.replace(sp, " ");
        }
        for tag in &out.tags {
            for kw in tag.query_hints() {
                stripped = stripped.replace(kw, " ");
            }
        }
        out.residual_keywords = stripped
            .split_whitespace()
            .filter(|t| t.chars().count() >= 2)
            .map(str::to_string)
            .collect();
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_natural_chinese_effect_queries() {
        let q1 = parse_effect_query("能复活的道具");
        assert!(q1.tags.contains(&EffectTag::Revive));
        assert!(q1.residual_keywords.is_empty());

        let q2 = parse_effect_query("加射速的被动");
        assert!(q2.tags.contains(&EffectTag::TearsUp));
        assert_eq!(q2.item_type, Some("passive"));

        let q3 = parse_effect_query("解锁后能进隐藏房");
        assert!(q3.tags.contains(&EffectTag::SecretRoom));
        assert!(q3.prefer_locked);
    }

    #[test]
    fn normalizes_community_aliases_to_huiji_standard() {
        assert_eq!(normalize_search_aliases("里以撒 药丸 撒旦"), "堕化以撒 胶囊 撒但");
    }
}
