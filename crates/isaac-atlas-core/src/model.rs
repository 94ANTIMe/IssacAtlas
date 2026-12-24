use serde::{Deserialize, Serialize};

/// 游戏版本枚举：用于按版本读取品质与资料差异（例如谷底石在忏悔为 3、在忏悔+ 为 4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameVersion {
    Repentance,
    RepentancePlus,
}

impl GameVersion {
    pub fn display_zh(self) -> &'static str {
        match self {
            GameVersion::Repentance => "忏悔 (Repentance)",
            GameVersion::RepentancePlus => "忏悔+ (Repentance+)",
        }
    }

    pub fn from_flag(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "rep" | "repentance" => Some(GameVersion::Repentance),
            "rep+" | "rep_plus" | "repentance+" | "repentance_plus" => {
                Some(GameVersion::RepentancePlus)
            }
            _ => None,
        }
    }
}

/// 存档来源类型（按 isaac.libido.cc/en/guides/save-file-location 区分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveSource {
    /// Steam 云存档的本机副本：`userdata\<steam_id>\250900\remote\`
    SteamCloudLocalCopy,
    /// 关闭云同步时的本地存档：`Documents\My Games\Binding of Isaac Repentance(+)\`
    LocalNoCloud,
    /// 用户通过文件选择器或拖拽单独分析的外部存档（如朋友的 DAT 文件）
    ExternalImported,
}

impl SaveSource {
    pub fn display_zh(self) -> &'static str {
        match self {
            SaveSource::SteamCloudLocalCopy => "Steam 云存档本机副本",
            SaveSource::LocalNoCloud => "本地存档（未启用云同步）",
            SaveSource::ExternalImported => "外部导入（独立分析）",
        }
    }
}

/// 资料核实状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Verified,
    PendingVerification,
}

impl VerificationStatus {
    pub fn display_zh(self) -> &'static str {
        match self {
            VerificationStatus::Verified => "已核实",
            VerificationStatus::PendingVerification => "待核实",
        }
    }
}

/// 资料来源引用，用于交叉验证与溯源展示。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRef {
    pub kind: String,
    pub label: String,
    pub url: String,
}

/// 道具分析后的五态分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemState {
    /// 已解锁且已收集（图鉴已点亮）
    UnlockedCollected,
    /// 已解锁但未收集
    UnlockedUncollected,
    /// 确定未解锁
    Locked,
    /// 初始可用（另行展示收集状态 `collected`）
    DefaultUnlocked,
    /// 解锁依据缺失或存在冲突，排除在确定缺项与路线推荐之外
    PendingVerification,
}

impl ItemState {
    pub fn display_zh(self) -> &'static str {
        match self {
            ItemState::UnlockedCollected => "已解锁已收集",
            ItemState::UnlockedUncollected => "已解锁未收集",
            ItemState::Locked => "未解锁",
            ItemState::DefaultUnlocked => "初始可用",
            ItemState::PendingVerification => "待核实",
        }
    }
}

/// 通关标记种类（共 12 项独立标记 + `AllHard` 综合成就标识）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    MomsHeart,
    Isaac,
    Satan,
    BossRush,
    BlueBaby,
    Lamb,
    MegaSatan,
    Greedier,
    Hush,
    Delirium,
    Mother,
    Beast,
    AllHard,
}

impl MarkKind {
    pub const ALL_POST_IT: [MarkKind; 12] = [
        MarkKind::MomsHeart,
        MarkKind::Isaac,
        MarkKind::Satan,
        MarkKind::BossRush,
        MarkKind::BlueBaby,
        MarkKind::Lamb,
        MarkKind::MegaSatan,
        MarkKind::Greedier,
        MarkKind::Hush,
        MarkKind::Delirium,
        MarkKind::Mother,
        MarkKind::Beast,
    ];

    pub fn display_zh(self) -> &'static str {
        match self {
            MarkKind::MomsHeart => "妈妈的心脏 / 它还活着！",
            MarkKind::Isaac => "以撒（教堂）",
            MarkKind::Satan => "撒但（阴间）",
            MarkKind::BossRush => "头目车轮战",
            MarkKind::BlueBaby => "???（宝箱）",
            MarkKind::Lamb => "羔羊（黑暗房间）",
            MarkKind::MegaSatan => "超级撒但",
            MarkKind::Greedier => "贪婪 / 困难贪婪",
            MarkKind::Hush => "死寂",
            MarkKind::Delirium => "精神错乱",
            MarkKind::Mother => "母亲",
            MarkKind::Beast => "祸兽",
            MarkKind::AllHard => "全困难通关标记",
        }
    }

    /// 路线标签：用于单局多目标兼容性检查，禁止把互斥终点强行凑成一局。
    pub fn route_group(self) -> RouteGroup {
        match self {
            MarkKind::Greedier => RouteGroup::Greed,
            MarkKind::Mother => RouteGroup::CorpseMother,
            MarkKind::Beast => RouteGroup::HomeBeast,
            MarkKind::Isaac | MarkKind::BlueBaby => RouteGroup::Chest,
            MarkKind::Satan | MarkKind::Lamb => RouteGroup::DarkRoom,
            MarkKind::MomsHeart
            | MarkKind::BossRush
            | MarkKind::Hush
            | MarkKind::MegaSatan
            | MarkKind::Delirium => RouteGroup::FlexibleMain,
            MarkKind::AllHard => RouteGroup::Meta,
        }
    }

    /// 标注限时与随机入口条件。
    pub fn conditions_zh(self) -> &'static [&'static str] {
        match self {
            MarkKind::BossRush => &["限时条件：20 分钟内击败妈妈"],
            MarkKind::Hush => &["限时条件：30 分钟内击败妈妈的心脏"],
            MarkKind::Delirium => &["随机入口：死寂后必进虚空；其他终点门概率开启"],
            MarkKind::MegaSatan => &["钥匙条件：需集齐天使雕像两块钥匙碎片（或爸爸的钥匙/豁免卡等）"],
            MarkKind::Mother => &["支线条件：需在备选层收集两块刀碎片"],
            MarkKind::Beast => &["回溯条件：深牢 II 需携带全家福/底片进入逆行门"],
            _ => &[],
        }
    }
}

/// 路线互斥分组。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RouteGroup {
    /// 贪婪模式（独立模式）
    Greed,
    /// 宝箱路线（教堂 -> 宝箱）
    Chest,
    /// 黑暗房间路线（阴间 -> 黑暗房间）
    DarkRoom,
    /// 备选支线（下水道/矿洞/陵墓 -> 腐尸母亲）
    CorpseMother,
    /// 回溯真结局路线（家 -> 教条/祸兽）
    HomeBeast,
    /// 可依附主线的节点（妈心/Boss Rush/Hush/超级撒但/精神错乱）
    FlexibleMain,
    /// 跨多局的汇总目标
    Meta,
}

/// 五种下一局推荐策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteStrategy {
    Quality4First,
    Quality3PlusFirst,
    CharacterUnlockFirst,
    MultiTargetSingleRun,
    AllAchievementsFirst,
}

impl RouteStrategy {
    pub const ALL: [RouteStrategy; 5] = [
        RouteStrategy::Quality4First,
        RouteStrategy::Quality3PlusFirst,
        RouteStrategy::CharacterUnlockFirst,
        RouteStrategy::MultiTargetSingleRun,
        RouteStrategy::AllAchievementsFirst,
    ];

    pub fn display_zh(self) -> &'static str {
        match self {
            RouteStrategy::Quality4First => "四级道具优先",
            RouteStrategy::Quality3PlusFirst => "三级及以上道具优先",
            RouteStrategy::CharacterUnlockFirst => "角色解锁优先",
            RouteStrategy::MultiTargetSingleRun => "单局多目标",
            RouteStrategy::AllAchievementsFirst => "全成就优先",
        }
    }

    pub fn from_flag(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "q4" | "quality4" | "quality_4_first" => Some(RouteStrategy::Quality4First),
            "q3+" | "q3plus" | "quality3plus" | "quality_3_plus_first" => {
                Some(RouteStrategy::Quality3PlusFirst)
            }
            "char" | "character" | "character_unlock_first" => {
                Some(RouteStrategy::CharacterUnlockFirst)
            }
            "multi" | "single" | "multi_target_single_run" => {
                Some(RouteStrategy::MultiTargetSingleRun)
            }
            "all" | "ach" | "all_achievements_first" => Some(RouteStrategy::AllAchievementsFirst),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogMeta {
    pub schema_version: u32,
    pub game_version: GameVersion,
    pub data_version: String,
    pub completeness: String,
    pub source_summary: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: u32,
    pub name_zh: String,
    pub name_en: String,
    pub item_type: String,
    pub quality_rep: Option<u8>,
    pub quality_rep_plus: Option<u8>,
    pub effect_zh: String,
    pub pools: Vec<String>,
    pub achievement_id: Option<u32>,
    pub default_unlocked: bool,
    pub unlock_method_zh: String,
    pub unlock_category: String,
    pub icon_filename: Option<String>,
    pub huiji_page: Option<String>,
    pub verification_status: VerificationStatus,
    pub verification_note: String,
    pub sources: Vec<SourceRef>,
}

impl ItemDef {
    /// 按所选游戏版本返回品质；未知时返回 `None`（不计入分级统计）。
    pub fn quality_for(&self, version: GameVersion) -> Option<u8> {
        match version {
            GameVersion::Repentance => self.quality_rep,
            GameVersion::RepentancePlus => self.quality_rep_plus.or(self.quality_rep),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementDef {
    pub id: u32,
    pub name_zh: String,
    pub name_en: Option<String>,
    pub unlock_method_zh: String,
    pub reward_kind: String,
    pub reward_ref_id: Option<u32>,
    pub character_id: Option<u32>,
    pub mark_kind: Option<MarkKind>,
    pub is_hard_only: bool,
    pub verification_status: VerificationStatus,
    pub sources: Vec<SourceRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterDef {
    pub id: u32,
    pub name_zh: String,
    pub name_en: String,
    pub is_tainted: bool,
    pub unlock_achievement_id: Option<u32>,
    pub unlock_method_zh: String,
    pub verification_status: VerificationStatus,
    pub sources: Vec<SourceRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkRewardDef {
    pub character_id: u32,
    pub mark_kind: MarkKind,
    pub achievement_id: Option<u32>,
    pub reward_item_id: Option<u32>,
    pub reward_name_zh: String,
    pub reward_kind: String,
    pub verification_status: VerificationStatus,
    pub sources: Vec<SourceRef>,
}

/// 需解锁的非道具掉落物分类（饰品 / 胶囊 / 塔罗与卡牌 / 符文与魂石 / 特殊掉落物与箱子）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnlockableCategory {
    Trinket,
    Pill,
    CardTarot,
    RuneSoul,
    PickupOther,
}

impl UnlockableCategory {
    pub const ALL: [UnlockableCategory; 5] = [
        UnlockableCategory::Trinket,
        UnlockableCategory::Pill,
        UnlockableCategory::CardTarot,
        UnlockableCategory::RuneSoul,
        UnlockableCategory::PickupOther,
    ];

    pub fn display_zh(self) -> &'static str {
        match self {
            UnlockableCategory::Trinket => "饰品",
            UnlockableCategory::Pill => "胶囊",
            UnlockableCategory::CardTarot => "塔罗与卡牌",
            UnlockableCategory::RuneSoul => "符文与魂石",
            UnlockableCategory::PickupOther => "掉落物与箱子",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockableDef {
    pub id: String,
    pub numeric_id: u32,
    pub category: UnlockableCategory,
    pub name_zh: String,
    pub name_en: String,
    pub effect_zh: String,
    pub achievement_id: Option<u32>,
    pub default_unlocked: bool,
    pub unlock_method_zh: String,
    pub character_id: Option<u32>,
    pub mark_kind: Option<MarkKind>,
    pub icon_filename: Option<String>,
    pub huiji_page: Option<String>,
    pub verification_status: VerificationStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub meta: CatalogMeta,
    pub items: Vec<ItemDef>,
    #[serde(default)]
    pub unlockables: Vec<UnlockableDef>,
    pub achievements: Vec<AchievementDef>,
    pub characters: Vec<CharacterDef>,
    pub mark_rewards: Vec<MarkRewardDef>,
}
