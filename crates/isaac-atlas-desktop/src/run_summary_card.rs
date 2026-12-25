//! 单局汇总战绩卡（Run Summary Card）本地 PNG 导出器（1440 × 动态高度，mRqvnHgY 瑞士动态海报骨架 × 四套游戏主题）。
//!
//! 视觉融合 MotionHarness `mRqvnHgY` 瑞士海报骨架与 IsaacAtlas 四套主题（羊皮纸 / 天使房 / 恶魔房 / 深色）：
//! - 封面英雄区：像素矩阵底纹 + L 型取景器角标 + 大幅角色立绘 + 纯净巨型用时数字（无干扰叠字）+ 精确贝塞尔波浪动态飘带；
//! - 双角色遥测区：支持表雅各和以扫 P1/P2 独立 6 维终局面板与共享资源横条；
//! - 极简大图标构筑流：8 列大像素图标流（只留高清图标 + 中文名 + ★首亮高光），双角色局自动按「雅各构筑 / 以扫构筑」分组；
//! - 关键楼层时间轴：仅保留含首领击杀 / 恶魔或天使房经过 / 终局层的核心楼层，配合高辨识彩色房间徽标与首领像素立绘。
//!
//! 基于 Windows `.NET System.Drawing`（GDI+），零额外联网依赖，脚本文件强制写入 UTF-8 BOM
//! (`0xEF 0xBB 0xBF`) 兼容 Windows PowerShell 5.1。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use serde::Serialize;

use crate::style::AppTheme;

/// 房间主题类型别名（与 `AppTheme` 等价，便于调用方使用）。
pub type RoomTheme = AppTheme;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 单局结算结果枚举。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RunSummaryOutcome {
    #[default]
    Victory,
    Defeat,
    Restart,
    InProgress,
}

impl RunSummaryOutcome {
    pub fn label_zh(self) -> &'static str {
        match self {
            RunSummaryOutcome::Victory => "通关胜利",
            RunSummaryOutcome::Defeat => "阵亡",
            RunSummaryOutcome::Restart => "重开",
            RunSummaryOutcome::InProgress => "进行中",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            RunSummaryOutcome::Victory => "victory",
            RunSummaryOutcome::Defeat => "defeat",
            RunSummaryOutcome::Restart => "restart",
            RunSummaryOutcome::InProgress => "in_progress",
        }
    }
}

/// 单局结束时的面板属性与资源快照。
#[derive(Debug, Clone, Default)]
pub struct RunStatsSnapshot {
    pub speed: f32,
    pub tears: f32,
    pub damage: f32,
    pub range: f32,
    pub shot_speed: f32,
    pub luck: f32,
    pub devil_chance: f32,
    pub angel_chance: f32,
    pub planetarium_chance: Option<f32>,
    /// 血量展示文本，例如 `"3/4红 + 3魂"`、`"6/6 ♥"` 或 `"12 魂心"`。
    pub hearts_label: String,
    pub coins: u32,
    pub bombs: u32,
    pub keys: u32,
}

/// 双角色 / 副角色（如表雅各和以扫中的以扫）独立终局面板快照。
#[derive(Debug, Clone, Default)]
pub struct RunSummarySecondaryPlayer {
    pub player_index: u8,
    pub name_zh: String,
    pub stats: RunStatsSnapshot,
}

/// 构筑墙中的单件收集道具。
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct RunSummaryItem {
    pub id: u32,
    pub name_zh: String,
    pub quality: Option<u8>,
    pub icon_path: Option<PathBuf>,
    /// 本局首次点亮图鉴标记（渲染高光描边与 `★首亮` 徽章）。
    pub first_time_collected: bool,
    /// 双角色归属（如 `"雅各"` / `"以扫"`，单角色留空）。
    pub owner_name_zh: String,
    pub owner_is_secondary: bool,
    /// 拾取房间类型枚举。
    pub room_type: u8,
    pub room_name_zh: String,
}

/// 构筑墙中的饰品条目。
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct RunSummaryTrinket {
    pub id: u32,
    pub name_zh: String,
    pub icon_path: Option<PathBuf>,
    pub owner_name_zh: String,
    pub owner_is_secondary: bool,
    pub golden: bool,
}

/// 单层内的首领击杀记录。
#[derive(Debug, Clone)]
pub struct RunSummaryBossKill {
    pub name_zh: String,
    pub timestamp_label: String,
    pub icon_path: Option<PathBuf>,
    pub is_major_mark: bool,
}

/// 楼层推进、彩色房间与首领击杀时间轴条目。
#[derive(Debug, Clone)]
pub struct RunSummaryFloorVisit {
    pub stage: u8,
    pub stage_type: u8,
    pub floor_name_zh: String,
    pub entered_at_label: String,
    pub curse_zh: Option<String>,
    pub bosses: Vec<RunSummaryBossKill>,
    pub visited_rooms: Vec<(u8, String)>,
    pub devil_spawned: bool,
    pub devil_visited: bool,
    pub angel_spawned: bool,
    pub angel_visited: bool,
}

/// 渲染单局汇总 PNG 战绩卡所需的完整输入（自包含结构体，不耦合外部模块细节）。
#[derive(Debug, Clone)]
pub struct RunSummaryCardInput {
    pub outcome: RunSummaryOutcome,
    pub character_name: String,
    pub character_icon_path: Option<PathBuf>,
    pub is_dual_character: bool,
    pub seed: String,
    pub difficulty: String,
    pub duration_secs: u64,
    pub recorded_at: String,
    pub final_destination_zh: Option<String>,
    pub stats: RunStatsSnapshot,
    pub secondary_players: Vec<RunSummarySecondaryPlayer>,
    pub items: Vec<RunSummaryItem>,
    pub trinkets: Vec<RunSummaryTrinket>,
    pub pockets: Vec<String>,
    pub floors: Vec<RunSummaryFloorVisit>,
    pub theme: RoomTheme,
    /// 开启后隐藏存档文件名/本机路径等隐私信息（Seed 本身可公开分享，予以保留）。
    pub privacy_mask: bool,
    pub save_label: Option<String>,
}

impl Default for RunSummaryCardInput {
    fn default() -> Self {
        Self {
            outcome: RunSummaryOutcome::Victory,
            character_name: "以撒 (Isaac)".into(),
            character_icon_path: None,
            is_dual_character: false,
            seed: "---- ----".into(),
            difficulty: "困难".into(),
            duration_secs: 0,
            recorded_at: "未知时间".into(),
            final_destination_zh: None,
            stats: RunStatsSnapshot {
                hearts_label: "—".into(),
                ..Default::default()
            },
            secondary_players: Vec::new(),
            items: Vec::new(),
            trinkets: Vec::new(),
            pockets: Vec::new(),
            floors: Vec::new(),
            theme: AppTheme::Parchment,
            privacy_mask: true,
            save_label: None,
        }
    }
}

/// 将秒数格式化为 `MM:SS` 或 `H:MM:SS`。
pub fn format_run_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// 瑞士海报画板布局常量（宽固定 1440，8 列大图标极简构筑流，动态高度至少 980）。
const CARD_WIDTH: u32 = 1440;
const CARD_MIN_HEIGHT: u32 = 980;
const ITEM_COLS: usize = 8;
const ITEM_CELL_H: u32 = 104;
const ITEM_ROW_GAP: u32 = 12;
const ITEM_GROUP_HDR_H: u32 = 34;
const ITEM_GROUP_GAP: u32 = 16;
const FLOOR_ROW_H: u32 = 48;

#[derive(Debug, Clone, Serialize)]
struct PayloadStatTile {
    code: String,
    label: String,
    value: String,
    tone: String,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadSecondaryPlayer {
    badge: String,
    name: String,
    hearts: String,
    stats_row: Vec<PayloadStatTile>,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadItem {
    id: u32,
    name: String,
    icon_path: Option<String>,
    first_time: bool,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadItemGroup {
    label: String,
    badge: String,
    secondary: bool,
    items: Vec<PayloadItem>,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadTrinket {
    id: u32,
    name: String,
    icon_path: Option<String>,
    owner_name: String,
    golden: bool,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadBoss {
    name: String,
    time: String,
    icon_path: Option<String>,
    major: bool,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadRoomChip {
    room_type: u8,
    label: String,
    muted: bool,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadFloor {
    index_no: usize,
    stage: u8,
    stage_type: u8,
    floor_name: String,
    entered_at: String,
    curse: String,
    rooms: Vec<PayloadRoomChip>,
    bosses: Vec<PayloadBoss>,
}

#[derive(Debug, Clone, Serialize)]
struct RunSummaryCardPayload {
    width: u32,
    height: u32,
    theme: String,
    outcome_code: String,
    outcome_label: String,
    character_name: String,
    character_icon_path: Option<String>,
    is_dual: bool,
    primary_tag: String,
    subtitle: String,
    seed: String,
    difficulty: String,
    duration: String,
    recorded_at: String,
    privacy_masked: bool,
    footer_left: String,
    first_time_count: usize,
    total_items_count: usize,
    total_floors_count: usize,
    key_floors_count: usize,
    total_bosses_count: usize,
    has_room_tracking: bool,
    devil_summary: String,
    angel_summary: String,
    planetarium_label: String,
    stats_row1: Vec<PayloadStatTile>,
    stats_row2: Vec<PayloadStatTile>,
    secondary_players: Vec<PayloadSecondaryPlayer>,
    item_groups: Vec<PayloadItemGroup>,
    trinkets: Vec<PayloadTrinket>,
    pockets: Vec<String>,
    floors: Vec<PayloadFloor>,
    // 预计算精确纵坐标，确保各画板间距均衡零重叠
    hero_y: u32,
    hero_h: u32,
    stats_y: u32,
    stats_h: u32,
    build_y: u32,
    build_h: u32,
    timeline_y: u32,
    timeline_h: u32,
}

/// 估算渲染后 PNG 的动态高度（单位 px，至少 `980`）。
pub fn estimate_run_summary_card_height(input: &RunSummaryCardInput) -> u32 {
    build_payload(input).height
}

fn format_pct(val: f32) -> String {
    let clamped = val.clamp(0.0, 100.0);
    format!("{clamped:.1}%")
}

fn build_combat_row(s: &RunStatsSnapshot) -> Vec<PayloadStatTile> {
    vec![
        PayloadStatTile {
            code: "SPD".into(),
            label: "移速".into(),
            value: format!("{:.2}", s.speed),
            tone: "neutral".into(),
        },
        PayloadStatTile {
            code: "TEARS".into(),
            label: "射速".into(),
            value: format!("{:.2}/s", s.tears),
            tone: "info".into(),
        },
        PayloadStatTile {
            code: "DMG".into(),
            label: "伤害".into(),
            value: format!("{:.2}", s.damage),
            tone: "danger".into(),
        },
        PayloadStatTile {
            code: "RNG".into(),
            label: "射程".into(),
            value: format!("{:.2}", s.range),
            tone: "neutral".into(),
        },
        PayloadStatTile {
            code: "SHOT".into(),
            label: "弹速".into(),
            value: format!("{:.2}", s.shot_speed),
            tone: "neutral".into(),
        },
        PayloadStatTile {
            code: "LUCK".into(),
            label: "幸运".into(),
            value: format!("{:+.2}", s.luck),
            tone: if s.luck > 0.0 {
                "success"
            } else if s.luck < 0.0 {
                "warning"
            } else {
                "neutral"
            }
            .into(),
        },
    ]
}

fn build_payload(input: &RunSummaryCardInput) -> RunSummaryCardPayload {
    let first_time_count = input.items.iter().filter(|i| i.first_time_collected).count();
    let total_bosses_count: usize = input.floors.iter().map(|f| f.bosses.len()).sum();
    let total_floors_count = input.floors.len();

    // 汇总恶魔房 / 天使房经过情况（统计全部楼层）
    let mut devil_vis = 0usize;
    let mut devil_skip = 0usize;
    let mut angel_vis = 0usize;
    let mut angel_skip = 0usize;
    let mut has_room_tracking = false;
    for fl in &input.floors {
        if !fl.visited_rooms.is_empty()
            || fl.devil_spawned
            || fl.devil_visited
            || fl.angel_spawned
            || fl.angel_visited
        {
            has_room_tracking = true;
        }
        if fl.devil_visited {
            devil_vis += 1;
        } else if fl.devil_spawned {
            devil_skip += 1;
        }
        if fl.angel_visited {
            angel_vis += 1;
        } else if fl.angel_spawned {
            angel_skip += 1;
        }
    }

    let devil_summary = if !has_room_tracking {
        "恶魔房 · 未采集".into()
    } else if devil_skip > 0 {
        format!("恶魔房 · 进 {devil_vis} / 跳过 {devil_skip}")
    } else {
        format!("恶魔房 · 进 {devil_vis} 次")
    };
    let angel_summary = if !has_room_tracking {
        "天使房 · 未采集".into()
    } else if angel_skip > 0 {
        format!("天使房 · 进 {angel_vis} / 跳过 {angel_skip}")
    } else {
        format!("天使房 · 进 {angel_vis} 次")
    };
    let planetarium_label = input
        .stats
        .planetarium_chance
        .map(|v| format!("星象房 {}", format_pct(v)))
        .unwrap_or_default();

    let is_dual = input.is_dual_character || !input.secondary_players.is_empty();
    let primary_name = if input.character_name.contains("雅各") {
        "雅各".to_string()
    } else {
        input.character_name.clone()
    };
    let secondary_name = input
        .secondary_players
        .first()
        .map(|s| s.name_zh.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "以扫".to_string());
    let primary_tag = if is_dual {
        format!("P1 · {primary_name}")
    } else {
        String::new()
    };

    // 双角色构筑分组：仅在双角色局且两方都有道具时拆分为「雅各构筑 / 以扫构筑」两组；否则保持一整片极简大图标流
    let has_secondary_items = input.items.iter().any(|it| it.owner_is_secondary);
    let item_groups: Vec<PayloadItemGroup> = if is_dual && has_secondary_items {
        let p1_items: Vec<PayloadItem> = input
            .items
            .iter()
            .filter(|it| !it.owner_is_secondary)
            .map(|it| PayloadItem {
                id: it.id,
                name: it.name_zh.clone(),
                icon_path: it.icon_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                first_time: it.first_time_collected,
            })
            .collect();
        let p2_items: Vec<PayloadItem> = input
            .items
            .iter()
            .filter(|it| it.owner_is_secondary)
            .map(|it| PayloadItem {
                id: it.id,
                name: it.name_zh.clone(),
                icon_path: it.icon_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                first_time: it.first_time_collected,
            })
            .collect();
        let mut groups = Vec::new();
        if !p1_items.is_empty() {
            groups.push(PayloadItemGroup {
                label: format!("{primary_name}构筑 · {} 件", p1_items.len()),
                badge: format!("P1 · {primary_name}"),
                secondary: false,
                items: p1_items,
            });
        }
        if !p2_items.is_empty() {
            groups.push(PayloadItemGroup {
                label: format!("{secondary_name}构筑 · {} 件", p2_items.len()),
                badge: format!("P2 · {secondary_name}"),
                secondary: true,
                items: p2_items,
            });
        }
        groups
    } else if !input.items.is_empty() {
        vec![PayloadItemGroup {
            label: String::new(),
            badge: String::new(),
            secondary: false,
            items: input
                .items
                .iter()
                .map(|it| PayloadItem {
                    id: it.id,
                    name: it.name_zh.clone(),
                    icon_path: it.icon_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                    first_time: it.first_time_collected,
                })
                .collect(),
        }]
    } else {
        Vec::new()
    };

    // 仅保留关键楼层：击杀过首领 / 恶魔或天使房开启或进入 / 终局最后一层
    let mut floors: Vec<PayloadFloor> = Vec::new();
    for (idx, f) in input.floors.iter().enumerate() {
        let is_last = idx + 1 == total_floors_count;
        let is_key = !f.bosses.is_empty()
            || f.devil_spawned
            || f.devil_visited
            || f.angel_spawned
            || f.angel_visited
            || is_last;
        if !is_key {
            continue;
        }
        let mut rooms = Vec::new();
        if f.devil_visited {
            rooms.push(PayloadRoomChip {
                room_type: 14,
                label: "恶魔房·进".into(),
                muted: false,
            });
        } else if f.devil_spawned {
            rooms.push(PayloadRoomChip {
                room_type: 14,
                label: "恶魔房·跳过".into(),
                muted: true,
            });
        }
        if f.angel_visited {
            rooms.push(PayloadRoomChip {
                room_type: 15,
                label: "天使房·进".into(),
                muted: false,
            });
        } else if f.angel_spawned {
            rooms.push(PayloadRoomChip {
                room_type: 15,
                label: "天使房·跳过".into(),
                muted: true,
            });
        }
        // 关键特殊房间（星象 / 隐藏 / 超级隐藏 / 究极隐藏 / 宝箱 / 诅咒 / 献祭 / 图书馆 / 商店 / 首领房）
        for (rt, rname) in &f.visited_rooms {
            if *rt <= 1 || *rt == 14 || *rt == 15 {
                continue;
            }
            rooms.push(PayloadRoomChip {
                room_type: *rt,
                label: rname.clone(),
                muted: false,
            });
        }
        floors.push(PayloadFloor {
            index_no: idx + 1,
            stage: f.stage,
            stage_type: f.stage_type,
            floor_name: f.floor_name_zh.clone(),
            entered_at: if f.entered_at_label.trim().is_empty() {
                "—".into()
            } else {
                f.entered_at_label.clone()
            },
            curse: f
                .curse_zh
                .as_deref()
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .unwrap_or("")
                .to_string(),
            rooms,
            bosses: f
                .bosses
                .iter()
                .map(|b| PayloadBoss {
                    name: b.name_zh.clone(),
                    time: b.timestamp_label.clone(),
                    icon_path: b.icon_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                    major: b.is_major_mark,
                })
                .collect(),
        });
    }
    let key_floors_count = floors.len();

    // 纵坐标精密布局（更具海报呼吸感）：
    // 顶部 Swiss 信息栏: y = 0..42
    // 1. 封面海报区 (更大占比: 322px): y = 42..364
    let hero_y: u32 = 42;
    let hero_h: u32 = 322;

    // 2. 双角色遥测区:
    let stats_y: u32 = hero_y + hero_h + 20;
    let secondary_count = input.secondary_players.len() as u32;
    let stats_base_h: u32 = 204;
    let secondary_block_h: u32 = secondary_count * 112;
    let stats_h: u32 = stats_base_h + secondary_block_h;

    // 3. 极简大图标构筑流区（支持单流或双角色分组）:
    let build_y: u32 = stats_y + stats_h + 20;
    let items_content_h: u32 = if item_groups.is_empty() {
        60
    } else {
        let mut acc = 0u32;
        for (gi, grp) in item_groups.iter().enumerate() {
            if gi > 0 {
                acc += ITEM_GROUP_GAP;
            }
            if !grp.label.is_empty() {
                acc += ITEM_GROUP_HDR_H;
            }
            let rows = grp.items.len().div_ceil(ITEM_COLS).max(1) as u32;
            acc += rows * ITEM_CELL_H + rows.saturating_sub(1) * ITEM_ROW_GAP;
        }
        acc
    };
    let has_trinkets_or_pockets = !input.trinkets.is_empty() || !input.pockets.is_empty();
    let accessories_h = if has_trinkets_or_pockets { 62u32 } else { 0u32 };
    let build_header_h: u32 = 62;
    let build_h: u32 = build_header_h + items_content_h + accessories_h + 24;

    // 4. 关键楼层与首领时间轴区:
    let timeline_y: u32 = build_y + build_h + 20;
    let floor_rows = floors.len().max(1) as u32;
    let legend_h: u32 = if has_room_tracking { 36 } else { 0 };
    let timeline_header_h: u32 = 90 + legend_h;
    let timeline_h: u32 = timeline_header_h + floor_rows * FLOOR_ROW_H + 18;

    let footer_h: u32 = 60;
    let raw_height = timeline_y + timeline_h + footer_h;
    let height = raw_height.max(CARD_MIN_HEIGHT);

    let seed_display = if input.seed.trim().is_empty() {
        "---- ----".to_string()
    } else {
        input.seed.trim().to_ascii_uppercase()
    };

    let difficulty_display = if input.difficulty.trim().is_empty() {
        "普通".to_string()
    } else {
        input.difficulty.trim().to_string()
    };

    let subtitle = match input
        .final_destination_zh
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(dest) => format!(
            "{dest}  ·  {total_floors_count} 层探索  ·  {} 件构筑  ·  首领 {total_bosses_count} 杀",
            input.items.len()
        ),
        None => format!(
            "单局完整归档  ·  {total_floors_count} 层探索  ·  {} 件构筑  ·  首领 {total_bosses_count} 杀",
            input.items.len()
        ),
    };

    let footer_left = if input.privacy_mask {
        "PRIVACY SAFE · 已隐藏本机路径与账号标识（仅保留种子、双角色构筑与关键探索轨迹）".to_string()
    } else {
        input
            .save_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("ARCHIVE SOURCE · {s}"))
            .unwrap_or_else(|| "THE BINDING OF ISAAC: REPENTANCE+ · LOCAL ARCHIVE".to_string())
    };

    let s = &input.stats;
    let hearts_val = if s.hearts_label.trim().is_empty() {
        "—".to_string()
    } else {
        s.hearts_label.trim().to_string()
    };

    let stats_row1 = build_combat_row(s);
    let stats_row2 = vec![
        PayloadStatTile {
            code: "DEVIL".into(),
            label: "恶魔房率".into(),
            value: format_pct(s.devil_chance),
            tone: "danger".into(),
        },
        PayloadStatTile {
            code: "ANGEL".into(),
            label: "天使房率".into(),
            value: format_pct(s.angel_chance),
            tone: "info".into(),
        },
        PayloadStatTile {
            code: "VITALS".into(),
            label: "血量结构".into(),
            value: hearts_val,
            tone: "danger".into(),
        },
        PayloadStatTile {
            code: "COINS".into(),
            label: "金币".into(),
            value: format!("{:02}", s.coins),
            tone: "warning".into(),
        },
        PayloadStatTile {
            code: "BOMBS".into(),
            label: "炸弹".into(),
            value: format!("{:02}", s.bombs),
            tone: "neutral".into(),
        },
        PayloadStatTile {
            code: "KEYS".into(),
            label: "钥匙".into(),
            value: format!("{:02}", s.keys),
            tone: "warning".into(),
        },
    ];

    let secondary_players = input
        .secondary_players
        .iter()
        .map(|sp| {
            let hp = if sp.stats.hearts_label.trim().is_empty() {
                "—".to_string()
            } else {
                sp.stats.hearts_label.trim().to_string()
            };
            PayloadSecondaryPlayer {
                badge: format!("P{} · {}", sp.player_index + 1, sp.name_zh),
                name: sp.name_zh.clone(),
                hearts: hp,
                stats_row: build_combat_row(&sp.stats),
            }
        })
        .collect();

    let trinkets = input
        .trinkets
        .iter()
        .map(|t| PayloadTrinket {
            id: t.id,
            name: t.name_zh.clone(),
            icon_path: t.icon_path.as_ref().map(|p| p.to_string_lossy().to_string()),
            owner_name: if is_dual {
                t.owner_name_zh.clone()
            } else {
                String::new()
            },
            golden: t.golden,
        })
        .collect();

    RunSummaryCardPayload {
        width: CARD_WIDTH,
        height,
        theme: input.theme.as_str().to_string(),
        outcome_code: input.outcome.code().to_string(),
        outcome_label: input.outcome.label_zh().to_string(),
        character_name: input.character_name.clone(),
        character_icon_path: input
            .character_icon_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        is_dual,
        primary_tag,
        subtitle,
        seed: seed_display,
        difficulty: difficulty_display,
        duration: format_run_duration(input.duration_secs),
        recorded_at: if input.recorded_at.trim().is_empty() {
            "本地归档".into()
        } else {
            input.recorded_at.clone()
        },
        privacy_masked: input.privacy_mask,
        footer_left,
        first_time_count,
        total_items_count: input.items.len(),
        total_floors_count,
        key_floors_count,
        total_bosses_count,
        has_room_tracking,
        devil_summary,
        angel_summary,
        planetarium_label,
        stats_row1,
        stats_row2,
        secondary_players,
        item_groups,
        trinkets,
        pockets: input.pockets.clone(),
        floors,
        hero_y,
        hero_h,
        stats_y,
        stats_h,
        build_y,
        build_h,
        timeline_y,
        timeline_h,
    }
}

/// 为 PowerShell 5.1 构造带 UTF-8 BOM (`0xEF 0xBB 0xBF`) 的脚本字节缓冲。
fn encode_ps1_with_utf8_bom(script: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(3 + script.len());
    bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    bytes.extend_from_slice(script.as_bytes());
    bytes
}

/// 在本地渲染并导出单局汇总 PNG 战绩卡（1440 × 动态高度，四主题瑞士动态海报）。
pub fn render_run_summary_card_png(
    input: &RunSummaryCardInput,
    out_path: &Path,
) -> Result<PathBuf, String> {
    #[cfg(not(windows))]
    {
        let _ = (input, out_path);
        return Err("单局汇总 PNG 战绩卡导出目前仅支持 Windows。".into());
    }

    #[cfg(windows)]
    {
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建目标目录失败：{e}"))?;
        }

        let payload = build_payload(input);

        let tmp_dir = std::env::temp_dir().join("isaac_atlas_run_summary_export");
        fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建临时导出目录失败：{e}"))?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let pid = std::process::id();
        let json_path = tmp_dir.join(format!("run_summary_{pid}_{stamp}.json"));
        let ps_path = tmp_dir.join(format!("render_run_summary_{pid}_{stamp}.ps1"));

        let json_body = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("序列化单局战报数据失败：{e}"))?;
        fs::write(&json_path, json_body.as_bytes())
            .map_err(|e| format!("写入临时单局战报数据失败：{e}"))?;

        let ps_bytes = encode_ps1_with_utf8_bom(RENDER_RUN_SUMMARY_PS1);
        fs::write(&ps_path, &ps_bytes).map_err(|e| format!("写入单局汇总渲染脚本失败：{e}"))?;

        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ]);
        cmd.arg(&ps_path);
        cmd.arg("-JsonPath");
        cmd.arg(&json_path);
        cmd.arg("-OutPath");
        cmd.arg(out_path);
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd
            .output()
            .map_err(|e| format!("无法启动单局汇总 PNG 渲染器：{e}"))?;

        let _ = fs::remove_file(&json_path);
        let _ = fs::remove_file(&ps_path);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                format!("单局战绩卡渲染失败（退出码 {:?}）", output.status.code())
            } else {
                format!("单局战绩卡渲染失败：{stderr}")
            });
        }

        if !out_path.is_file() {
            return Err("单局战绩卡渲染脚本执行完成但未生成目标 PNG 文件。".into());
        }
        Ok(out_path.to_path_buf())
    }
}

#[cfg(windows)]
const RENDER_RUN_SUMMARY_PS1: &str = r##"
param([string]$JsonPath, [string]$OutPath)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$data = [System.IO.File]::ReadAllText($JsonPath, [System.Text.Encoding]::UTF8) | ConvertFrom-Json

$W = [int]$data.width
$H = [int]$data.height
$bmp = New-Object System.Drawing.Bitmap($W, $H, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic

function HexCol([string]$hex, [int]$alpha = 255) {
    $h = $hex.TrimStart('#')
    $r = [Convert]::ToInt32($h.Substring(0,2), 16)
    $gr = [Convert]::ToInt32($h.Substring(2,2), 16)
    $b = [Convert]::ToInt32($h.Substring(4,2), 16)
    return [System.Drawing.Color]::FromArgb($alpha, $r, $gr, $b)
}

function New-RoundedRectPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    if ($r -le 0.5) {
        $path.AddRectangle((New-Object System.Drawing.RectangleF($x, $y, $w, $h)))
        return $path
    }
    $d = [Math]::Min($r * 2.0, [Math]::Min($w, $h))
    $path.AddArc($x, $y, $d, $d, 180, 90)
    $path.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $path.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $path.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function Fill-Box($graphics, $brush, [float]$x, [float]$y, [float]$w, [float]$h, [float]$r = 0.0) {
    $p = New-RoundedRectPath $x $y $w $h $r
    $graphics.FillPath($brush, $p)
    $p.Dispose()
}

function Draw-Box($graphics, $pen, [float]$x, [float]$y, [float]$w, [float]$h, [float]$r = 0.0) {
    $p = New-RoundedRectPath $x $y $w $h $r
    $graphics.DrawPath($pen, $p)
    $p.Dispose()
}

function Draw-ViewfinderCorners($graphics, $pen, [float]$x, [float]$y, [float]$w, [float]$h, [float]$arm = 18.0) {
    $x2 = $x + $w; $y2 = $y + $h
    $graphics.DrawLine($pen, $x, $y, ($x + $arm), $y);     $graphics.DrawLine($pen, $x, $y, $x, ($y + $arm))
    $graphics.DrawLine($pen, $x2, $y, ($x2 - $arm), $y);   $graphics.DrawLine($pen, $x2, $y, $x2, ($y + $arm))
    $graphics.DrawLine($pen, $x, $y2, ($x + $arm), $y2);   $graphics.DrawLine($pen, $x, $y2, $x, ($y2 - $arm))
    $graphics.DrawLine($pen, $x2, $y2, ($x2 - $arm), $y2); $graphics.DrawLine($pen, $x2, $y2, $x2, ($y2 - $arm))
}

function Draw-PixelIcon($graphics, [string]$path, [float]$x, [float]$y, [float]$size) {
    if ([string]::IsNullOrWhiteSpace($path) -or -not (Test-Path -LiteralPath $path)) { return $false }
    try {
        $img = [System.Drawing.Image]::FromFile($path)
        $prevInterp = $graphics.InterpolationMode
        $prevOffset = $graphics.PixelOffsetMode
        $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
        $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
        $graphics.DrawImage($img, $x, $y, $size, $size)
        $graphics.InterpolationMode = $prevInterp
        $graphics.PixelOffsetMode = $prevOffset
        $img.Dispose()
        return $true
    } catch {
        return $false
    }
}

# ==============================================================================
# 四套主题动态映射到 mRqvnHgY 瑞士动态海报骨架（浅色走纯净瑞士海报 / 深色走霓虹海报）
# ==============================================================================
$isDark = $false
switch ($data.theme) {
    'angel_room' {
        # 天使房：冷云浅底 + 圣蓝像素矩阵 + 圣金波浪飘带 + 深圣蓝巨型用时数字
        $colCanvas    = HexCol 'DDE6F0'
        $colBoard     = HexCol 'F4F8FC'
        $colCell      = HexCol 'E9F1F8'
        $colStripe    = HexCol 'EDF4FA'
        $colGrid      = HexCol 'CBD9E6'
        $colBorder    = HexCol 'AFC4D8'
        $colRule      = HexCol '225A8A'
        $colHeroAcc   = HexCol '1A486E'     # 主标题与 L 角标色
        $colGiantNum  = HexCol '1E527D'     # 右侧巨型用时数字色
        $colRibbon    = HexCol 'C99424'     # 圣金波浪飘带
        $colRibbonTxt = HexCol '102030'     # 飘带内字色
        $colRibbonSh  = HexCol '16324B' 55
        $colIndexBg   = HexCol '1E4E70'     # 01/02/03 编号实心块
        $colIndexFg   = HexCol 'F8FBFE'
        $colStampBg   = HexCol '1E4E70'     # SEED 与胜利实心印章
        $colStampFg   = HexCol 'F8FBFE'
        $colP2Bg      = HexCol 'C99424'     # P2 以扫徽标底
        $colP2Fg      = HexCol '102030'
        $colStarRim   = HexCol 'C99424'     # ★首亮边框与徽章
        $colStarBg    = HexCol 'C99424' 34
        $colStarTxt   = HexCol '102030'
        $colMat0      = HexCol 'D4E0EC'
        $colMat1      = HexCol 'BDD0E3'
        $colMat2      = HexCol '84AED4' 135
        $colMat3      = HexCol '2B6CB0' 145
        $colScrimL    = HexCol 'DDE6F0' 232
        $colScrimR    = HexCol 'DDE6F0' 135
        $colText      = HexCol '132433'
        $colSub       = HexCol '36536C'
        $colMuted     = HexCol '5D768C'
        $colSuccess   = HexCol '1E7B57'
        $colInfo      = HexCol '1D5D9B'
        $colDanger    = HexCol 'B6373B'
        $colWarn      = HexCol 'A67010'
        $colThemeTag  = 'ANGEL ARCHIVE'
    }
    'devil_room' {
        # 恶魔房：深曜石暗底 + 猩红像素矩阵 + 炽红波浪飘带 + 猩红巨型数字 + 暗金首亮
        $isDark = $true
        $colCanvas    = HexCol '0D090B'
        $colBoard     = HexCol '150F13'
        $colCell      = HexCol '1E151A'
        $colStripe    = HexCol '1A1216'
        $colGrid      = HexCol '322129'
        $colBorder    = HexCol '4A2E39'
        $colRule      = HexCol 'DC3A4B'
        $colHeroAcc   = HexCol 'F5EAE7'
        $colGiantNum  = HexCol 'E0384A'
        $colRibbon    = HexCol 'E0384A'
        $colRibbonTxt = HexCol '0D090B'
        $colRibbonSh  = HexCol '050204' 225
        $colIndexBg   = HexCol 'E0384A'
        $colIndexFg   = HexCol 'FFF7F7'
        $colStampBg   = HexCol 'E0384A'
        $colStampFg   = HexCol 'FFF7F7'
        $colP2Bg      = HexCol 'E8A443'
        $colP2Fg      = HexCol '120A0D'
        $colStarRim   = HexCol 'E8A443'
        $colStarBg    = HexCol 'E8A443' 38
        $colStarTxt   = HexCol '120A0D'
        $colMat0      = HexCol '160E12'
        $colMat1      = HexCol '2B141D'
        $colMat2      = HexCol '962033' 125
        $colMat3      = HexCol 'E0384A' 140
        $colScrimL    = HexCol '0D090B' 228
        $colScrimR    = HexCol '0D090B' 120
        $colText      = HexCol 'F5ECEA'
        $colSub       = HexCol 'C4AEAC'
        $colMuted     = HexCol '8A7276'
        $colSuccess   = HexCol '44C988'
        $colInfo      = HexCol '68A8F5'
        $colDanger    = HexCol 'FF5266'
        $colWarn      = HexCol 'F0B348'
        $colThemeTag  = 'DEVIL ARCHIVE'
    }
    'vektor_obsidian' {
        # 深色（mRqvnHgY 原版霓虹海报）：午夜黑 + 钴蓝像素矩阵 + 酸橙绿波浪飘带 + 钴蓝巨型数字
        $isDark = $true
        $colCanvas    = HexCol '070A12'
        $colBoard     = HexCol '0B101E'
        $colCell      = HexCol '10182C'
        $colStripe    = HexCol '0E1526'
        $colGrid      = HexCol '182442'
        $colBorder    = HexCol '223560'
        $colRule      = HexCol '2952FF'
        $colHeroAcc   = HexCol 'D8FF00'
        $colGiantNum  = HexCol '2952FF'
        $colRibbon    = HexCol 'D8FF00'
        $colRibbonTxt = HexCol '070A12'
        $colRibbonSh  = HexCol '03050A' 225
        $colIndexBg   = HexCol 'D8FF00'
        $colIndexFg   = HexCol '070A12'
        $colStampBg   = HexCol '2952FF'
        $colStampFg   = HexCol 'F3F5FA'
        $colP2Bg      = HexCol 'FF6E2E'
        $colP2Fg      = HexCol '070A12'
        $colStarRim   = HexCol 'D8FF00'
        $colStarBg    = HexCol 'D8FF00' 32
        $colStarTxt   = HexCol '070A12'
        $colMat0      = HexCol '0B1226'
        $colMat1      = HexCol '152A63'
        $colMat2      = HexCol '2952FF' 112
        $colMat3      = HexCol '6B92FF' 142
        $colScrimL    = HexCol '070A12' 222
        $colScrimR    = HexCol '070A12' 112
        $colText      = HexCol 'F3F5FA'
        $colSub       = HexCol 'B2C1DE'
        $colMuted     = HexCol '6E82A8'
        $colSuccess   = HexCol 'D8FF00'
        $colInfo      = HexCol '52A8FF'
        $colDanger    = HexCol 'FF4262'
        $colWarn      = HexCol 'FFC933'
        $colThemeTag  = 'KINETIC ARCHIVE'
    }
    default {
        # 羊皮纸：暖纸浅底 + 淡沙像素矩阵 + 焦橙波浪飘带 + 墨黑巨型数字
        $colCanvas    = HexCol 'E8E0CE'
        $colBoard     = HexCol 'F5F0E4'
        $colCell      = HexCol 'ECE4D2'
        $colStripe    = HexCol 'EFE8D8'
        $colGrid      = HexCol 'D7CCB6'
        $colBorder    = HexCol 'C2B49A'
        $colRule      = HexCol 'B84F1F'
        $colHeroAcc   = HexCol '26231E'
        $colGiantNum  = HexCol '23201B'
        $colRibbon    = HexCol 'B84F1F'
        $colRibbonTxt = HexCol 'FAF6EE'
        $colRibbonSh  = HexCol '4A2412' 58
        $colIndexBg   = HexCol 'B84F1F'
        $colIndexFg   = HexCol 'FAF6EE'
        $colStampBg   = HexCol '292722'
        $colStampFg   = HexCol 'FAF6EE'
        $colP2Bg      = HexCol 'B84F1F'
        $colP2Fg      = HexCol 'FAF6EE'
        $colStarRim   = HexCol 'B87D1E'
        $colStarBg    = HexCol 'D5A56E' 52
        $colStarTxt   = HexCol '26231E'
        $colMat0      = HexCol 'DFD5BF'
        $colMat1      = HexCol 'D1C2A4'
        $colMat2      = HexCol 'C99C6B' 125
        $colMat3      = HexCol 'B84F1F' 92
        $colScrimL    = HexCol 'E8E0CE' 235
        $colScrimR    = HexCol 'E8E0CE' 145
        $colText      = HexCol '26231E'
        $colSub       = HexCol '564D40'
        $colMuted     = HexCol '786C5A'
        $colSuccess   = HexCol '2C7D55'
        $colInfo      = HexCol '2D5D92'
        $colDanger    = HexCol 'B53B3B'
        $colWarn      = HexCol 'A66F15'
        $colThemeTag  = 'PARCHMENT ARCHIVE'
    }
}

function Get-RoomColors([int]$rt) {
    $aBg = if ($isDark) { 42 } else { 30 }
    $aBd = if ($isDark) { 148 } else { 125 }
    switch ($rt) {
        14 { $c = if ($isDark) { HexCol 'FF3B5C' } else { HexCol 'B6323B' } } # 恶魔房
        15 { $c = if ($isDark) { HexCol '48A8FF' } else { HexCol '1E5E9E' } } # 天使房
        4  { $c = if ($isDark) { HexCol 'FFD43B' } else { HexCol '9E660C' } } # 宝箱房
        20 { $c = if ($isDark) { HexCol 'FFD43B' } else { HexCol '9E660C' } }
        2  { $c = if ($isDark) { HexCol 'FFA94D' } else { HexCol '875220' } } # 商店
        22 { $c = if ($isDark) { HexCol 'FFA94D' } else { HexCol '875220' } }
        24 { $c = if ($isDark) { HexCol 'B182FF' } else { HexCol '563EB0' } } # 星象房
        7  { $c = if ($isDark) { HexCol '38E0D6' } else { HexCol '2E6774' } } # 隐藏房
        8  { $c = if ($isDark) { HexCol '38E0D6' } else { HexCol '2E6774' } }
        29 { $c = if ($isDark) { HexCol 'FF548A' } else { HexCol 'AC244E' } } # 究极隐藏房
        10 { $c = if ($isDark) { HexCol 'F06595' } else { HexCol '8A2247' } } # 诅咒/献祭
        13 { $c = if ($isDark) { HexCol 'F06595' } else { HexCol '8A2247' } }
        5  { $c = if ($isDark) { HexCol 'FF7A3D' } else { HexCol 'BA4B1B' } } # 首领房
        6  { $c = if ($isDark) { HexCol 'FF7A3D' } else { HexCol 'BA4B1B' } }
        17 { $c = if ($isDark) { HexCol 'FF7A3D' } else { HexCol 'BA4B1B' } }
        12 { $c = if ($isDark) { HexCol '44E890' } else { HexCol '247B53' } } # 图书馆/骰子
        21 { $c = if ($isDark) { HexCol '44E890' } else { HexCol '247B53' } }
        default { $c = $colSub }
    }
    return @{
        Fg = $c
        Bg = [System.Drawing.Color]::FromArgb($aBg, $c.R, $c.G, $c.B)
        Bd = [System.Drawing.Color]::FromArgb($aBd, $c.R, $c.G, $c.B)
    }
}

function Get-ChapterColor([int]$stage, [int]$stageType, [string]$fname) {
    if ($fname -match '虚空' -or $stage -eq 12) { return HexCol '7D5CE0' }
    if ($fname -match '家' -or $stage -eq 13) { return $colStarRim }
    if ($fname -match '教堂|宝箱') { return $colInfo }
    if ($fname -match '阴间|黑暗|子宫|尸') { return $colDanger }
    if ($stageType -eq 4 -or $stageType -eq 5) { return HexCol '36808E' }
    if ($stage -le 2) { return HexCol 'B2773C' }
    if ($stage -le 4) { return HexCol '4E758A' }
    if ($stage -le 6) { return HexCol '686578' }
    return $colRule
}

function ToneColor([string]$tone) {
    switch ($tone) {
        'success' { return $colSuccess }
        'info'    { return $colInfo }
        'danger'  { return $colDanger }
        'warning' { return $colWarn }
        default   { return $colText }
    }
}

# 填充底色
$brCanvas = New-Object System.Drawing.SolidBrush($colCanvas)
$g.FillRectangle($brCanvas, 0, 0, $W, $H)
$brCanvas.Dispose()

# 字体层级
$uiFont   = 'Microsoft YaHei UI'
$monoFont = 'Consolas'
$dispFont = 'Arial Black'

$fTopMono   = New-Object System.Drawing.Font($monoFont, 9.5, [System.Drawing.FontStyle]::Bold)
$fKicker    = New-Object System.Drawing.Font($monoFont, 8.5, [System.Drawing.FontStyle]::Bold)
$fHeroTitle = New-Object System.Drawing.Font($uiFont, 34, [System.Drawing.FontStyle]::Bold)
$fGiantNum  = New-Object System.Drawing.Font($dispFont, 70, [System.Drawing.FontStyle]::Bold)
$fRibbon    = New-Object System.Drawing.Font($uiFont, 12.5, [System.Drawing.FontStyle]::Bold)
$fSubtitle  = New-Object System.Drawing.Font($uiFont, 11, [System.Drawing.FontStyle]::Bold)
$fSection   = New-Object System.Drawing.Font($uiFont, 12.5, [System.Drawing.FontStyle]::Bold)
$fBadge     = New-Object System.Drawing.Font($uiFont, 10, [System.Drawing.FontStyle]::Bold)
$fStatLbl   = New-Object System.Drawing.Font($uiFont, 8.5, [System.Drawing.FontStyle]::Bold)
$fStatVal   = New-Object System.Drawing.Font($monoFont, 20, [System.Drawing.FontStyle]::Bold)
$fResVal    = New-Object System.Drawing.Font($monoFont, 13.5, [System.Drawing.FontStyle]::Bold)
$fItemName  = New-Object System.Drawing.Font($uiFont, 9, [System.Drawing.FontStyle]::Bold)
$fMicro     = New-Object System.Drawing.Font($uiFont, 7.5, [System.Drawing.FontStyle]::Bold)
$fTblHdr    = New-Object System.Drawing.Font($uiFont, 9, [System.Drawing.FontStyle]::Bold)
$fTblCell   = New-Object System.Drawing.Font($uiFont, 9.5, [System.Drawing.FontStyle]::Bold)
$fTblMono   = New-Object System.Drawing.Font($monoFont, 9.5, [System.Drawing.FontStyle]::Bold)
$fTiny      = New-Object System.Drawing.Font($uiFont, 8.5, [System.Drawing.FontStyle]::Regular)
$fTinyMono  = New-Object System.Drawing.Font($monoFont, 8.5, [System.Drawing.FontStyle]::Bold)

$brBoard     = New-Object System.Drawing.SolidBrush($colBoard)
$brCell      = New-Object System.Drawing.SolidBrush($colCell)
$brStripe    = New-Object System.Drawing.SolidBrush($colStripe)
$brText      = New-Object System.Drawing.SolidBrush($colText)
$brSub       = New-Object System.Drawing.SolidBrush($colSub)
$brMuted     = New-Object System.Drawing.SolidBrush($colMuted)
$brHeroAcc   = New-Object System.Drawing.SolidBrush($colHeroAcc)
$brGiantNum  = New-Object System.Drawing.SolidBrush($colGiantNum)
$brRibbon    = New-Object System.Drawing.SolidBrush($colRibbon)
$brRibbonTxt = New-Object System.Drawing.SolidBrush($colRibbonTxt)
$brIndexBg   = New-Object System.Drawing.SolidBrush($colIndexBg)
$brIndexFg   = New-Object System.Drawing.SolidBrush($colIndexFg)
$brStampBg   = New-Object System.Drawing.SolidBrush($colStampBg)
$brStampFg   = New-Object System.Drawing.SolidBrush($colStampFg)
$brP2Bg      = New-Object System.Drawing.SolidBrush($colP2Bg)
$brP2Fg      = New-Object System.Drawing.SolidBrush($colP2Fg)
$brStarRim   = New-Object System.Drawing.SolidBrush($colStarRim)
$brStarBg    = New-Object System.Drawing.SolidBrush($colStarBg)
$brStarTxt   = New-Object System.Drawing.SolidBrush($colStarTxt)
$brInfo      = New-Object System.Drawing.SolidBrush($colInfo)
$brInfoSft   = New-Object System.Drawing.SolidBrush(([System.Drawing.Color]::FromArgb($(if ($isDark) { 42 } else { 28 }), $colInfo.R, $colInfo.G, $colInfo.B)))
$brDang      = New-Object System.Drawing.SolidBrush($colDanger)
$brDangSft   = New-Object System.Drawing.SolidBrush(([System.Drawing.Color]::FromArgb($(if ($isDark) { 40 } else { 28 }), $colDanger.R, $colDanger.G, $colDanger.B)))
$brWarn      = New-Object System.Drawing.SolidBrush($colWarn)
$brWarnSft   = New-Object System.Drawing.SolidBrush(([System.Drawing.Color]::FromArgb($(if ($isDark) { 38 } else { 28 }), $colWarn.R, $colWarn.G, $colWarn.B)))

$penGrid     = New-Object System.Drawing.Pen($colGrid, 1.0)
$penBorder   = New-Object System.Drawing.Pen($colBorder, 1.2)
$penRule     = New-Object System.Drawing.Pen($colRule, 1.8)
$penStar     = New-Object System.Drawing.Pen($colStarRim, 1.8)
$penCorner   = New-Object System.Drawing.Pen(([System.Drawing.Color]::FromArgb(165, $colRule.R, $colRule.G, $colRule.B)), 1.6)
$penInfo     = New-Object System.Drawing.Pen($colInfo, 1.2)

$sfEllipsis = New-Object System.Drawing.StringFormat
$sfEllipsis.Trimming = [System.Drawing.StringTrimming]::EllipsisCharacter
$sfEllipsis.FormatFlags = [System.Drawing.StringFormatFlags]::NoWrap
$sfEllipsis.LineAlignment = [System.Drawing.StringAlignment]::Center

$sfCenter = New-Object System.Drawing.StringFormat
$sfCenter.Alignment = [System.Drawing.StringAlignment]::Center
$sfCenter.LineAlignment = [System.Drawing.StringAlignment]::Center
$sfCenter.Trimming = [System.Drawing.StringTrimming]::EllipsisCharacter
$sfCenter.FormatFlags = [System.Drawing.StringFormatFlags]::NoWrap

$MX = 38
$ContentW = $W - ($MX * 2) # 1364

# ==============================================================================
# 0. SWISS PERIMETER TOP BAR
# ==============================================================================
$g.DrawString("ISAACATLAS  //  $colThemeTag", $fTopMono, $brIndexBg, $MX, 13)
$topRight = "SEED $([string]$data.seed)  ·  $([string]$data.difficulty)  ·  EDITION 2.4"
$trSize = $g.MeasureString($topRight, $fTopMono)
$g.DrawString($topRight, $fTopMono, $brText, ($W - $MX - [Math]::Ceiling($trSize.Width)), 13)
$g.DrawLine($penRule, 0, 41, $W, 41)

# ==============================================================================
# 1. POSTER HERO ZONE (y = 42, h = 322)
#    主题像素矩阵底纹 + L型取景框 + 左侧主角/交易房 + 右侧纯净巨型用时 + 精确贝塞尔波浪飘带
# ==============================================================================
$hy = [int]$data.hero_y; $hh = [int]$data.hero_h
$heroRect = New-Object System.Drawing.RectangleF(0, $hy, $W, $hh)
$savedClip = $g.Clip
$g.SetClip($heroRect)

# 1A. 主题像素矩阵波纹底纹（16x16 方阵）
$cellSz = 16
$brM0 = New-Object System.Drawing.SolidBrush($colMat0)
$brM1 = New-Object System.Drawing.SolidBrush($colMat1)
$brM2 = New-Object System.Drawing.SolidBrush($colMat2)
$brM3 = New-Object System.Drawing.SolidBrush($colMat3)
$colsM = [int][Math]::Ceiling($W / [double]$cellSz)
$rowsM = [int][Math]::Ceiling($hh / [double]$cellSz)
for ($mr = 0; $mr -lt $rowsM; $mr++) {
    $py = $hy + ($mr * $cellSz)
    for ($mc = 0; $mc -lt $colsM; $mc++) {
        $px = $mc * $cellSz
        $wave = [Math]::Sin($mc * 0.14 + $mr * 0.22) + [Math]::Cos($mc * 0.07 - $mr * 0.18)
        $rightBoost = if ($mc -gt ($colsM * 0.54)) { 0.45 } else { 0.0 }
        $v = $wave + $rightBoost
        $bUse = if ($v -gt 1.45) { $brM3 } elseif ($v -gt 0.85) { $brM2 } elseif ($v -gt 0.15) { $brM1 } else { $brM0 }
        $g.FillRectangle($bUse, ($px + 1), ($py + 1), ($cellSz - 2), ($cellSz - 2))
    }
}
$brM0.Dispose(); $brM1.Dispose(); $brM2.Dispose(); $brM3.Dispose()

$brScrim = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    (New-Object System.Drawing.Point(0, $hy)),
    (New-Object System.Drawing.Point($W, $hy)),
    $colScrimL, $colScrimR
)
$g.FillRectangle($brScrim, 0, $hy, $W, $hh)
$brScrim.Dispose()

# 1B. L 型取景器角标
Draw-ViewfinderCorners $g $penCorner $MX ($hy + 16) $ContentW ($hh - 76) 20

# 1C. 左侧主角像素立绘 + 巨型主标题 + 结局印章 + 交易房总览
$avX = $MX + 26; $avY = $hy + 40; $avS = 112
Fill-Box $g $brBoard $avX $avY $avS $avS 0
Draw-Box $g $penRule $avX $avY $avS $avS 0
Draw-ViewfinderCorners $g $penStar ($avX - 5) ($avY - 5) ($avS + 10) ($avS + 10) 11
$drewChar = Draw-PixelIcon $g ([string]$data.character_icon_path) ($avX + 10) ($avY + 10) 92
if (-not $drewChar) {
    $initChar = if ([string]$data.character_name) { ([string]$data.character_name).Substring(0, 1) } else { 'I' }
    $g.DrawString($initChar, $fHeroTitle, $brHeroAcc, (New-Object System.Drawing.RectangleF($avX, $avY, $avS, $avS)), $sfCenter)
}

$tx = $avX + $avS + 26
$g.DrawString('EXPEDITION DOSSIER  //  FINAL SUMMARY', $fKicker, $brMuted, $tx, ($hy + 34))
$g.DrawString([string]$data.character_name, $fHeroTitle, $brHeroAcc, (New-Object System.Drawing.RectangleF($tx, ($hy + 54), 480, 60)), $sfEllipsis)

$nameW = [Math]::Min(480, [Math]::Ceiling($g.MeasureString([string]$data.character_name, $fHeroTitle).Width))
$stampX = $tx + $nameW + 14
$outcomeFill = switch ($data.outcome_code) {
    'victory' { $colStampBg }
    'defeat'  { $colDanger }
    'restart' { $colWarn }
    default   { $colStampBg }
}
$outcomeFg = if ($data.outcome_code -eq 'victory') { $colStampFg } else { HexCol 'FFFDFC' }
$brOutFill = New-Object System.Drawing.SolidBrush($outcomeFill)
$brOutFg   = New-Object System.Drawing.SolidBrush($outcomeFg)
Fill-Box $g $brOutFill $stampX ($hy + 66) 104 32 0
$g.DrawString([string]$data.outcome_label, $fBadge, $brOutFg, (New-Object System.Drawing.RectangleF($stampX, ($hy + 66), 104, 32)), $sfCenter)
$brOutFill.Dispose(); $brOutFg.Dispose()

if ($data.is_dual) {
    Fill-Box $g $brBoard ($stampX + 112) ($hy + 66) 86 32 0
    Draw-Box $g $penRule ($stampX + 112) ($hy + 66) 86 32 0
    $g.DrawString('DUAL 双角色', $fMicro, $brHeroAcc, (New-Object System.Drawing.RectangleF(($stampX + 112), ($hy + 66), 86, 32)), $sfCenter)
}

$g.DrawString([string]$data.subtitle, $fSubtitle, $brSub, (New-Object System.Drawing.RectangleF($tx, ($hy + 120), 700, 26)), $sfEllipsis)

# 恶魔房 / 天使房 / 星象房经过汇总徽标条
$dy = $hy + 158; $dx = $tx
foreach ($pillSpec in @(
    @{ RT=14; Txt=[string]$data.devil_summary },
    @{ RT=15; Txt=[string]$data.angel_summary },
    @{ RT=24; Txt=[string]$data.planetarium_label }
)) {
    if ([string]::IsNullOrWhiteSpace($pillSpec.Txt)) { continue }
    $rc = Get-RoomColors $pillSpec.RT
    $pw = [Math]::Ceiling($g.MeasureString($pillSpec.Txt, $fMicro).Width) + 22
    $brPBg = New-Object System.Drawing.SolidBrush($rc.Bg)
    $brPFg = New-Object System.Drawing.SolidBrush($rc.Fg)
    $penPBd = New-Object System.Drawing.Pen($rc.Bd, 1.2)
    Fill-Box $g $brPBg $dx $dy $pw 26 0
    Draw-Box $g $penPBd $dx $dy $pw 26 0
    $g.DrawString($pillSpec.Txt, $fMicro, $brPFg, (New-Object System.Drawing.RectangleF($dx, $dy, $pw, 26)), $sfCenter)
    $brPBg.Dispose(); $brPFg.Dispose(); $penPBd.Dispose()
    $dx += ($pw + 8)
}

# 1D. 右侧纯净巨型用时数字（无倾斜叠字干扰，干脆利落的海报主视觉锚点！）
$monX = $W - $MX - 460
$durStr = [string]$data.duration
$g.DrawString('RUN DURATION', $fKicker, $brMuted, ($W - $MX - 22 - 96), ($hy + 32))
$sfRight = New-Object System.Drawing.StringFormat
$sfRight.Alignment = [System.Drawing.StringAlignment]::Far
$sfRight.LineAlignment = [System.Drawing.StringAlignment]::Center
$sfRight.FormatFlags = [System.Drawing.StringFormatFlags]::NoWrap
$g.DrawString($durStr, $fGiantNum, $brGiantNum, (New-Object System.Drawing.RectangleF($monX, ($hy + 44), 438, 114)), $sfRight)
$sfRight.Dispose()

# 右下角实心 SEED 印章 + 归档时间
$seedTag = "SEED  $([string]$data.seed)"
$stW = [Math]::Max(184, [Math]::Ceiling($g.MeasureString($seedTag, $fTopMono).Width) + 28)
$stX = $W - $MX - 22 - $stW
Fill-Box $g $brStampBg $stX ($hy + 160) $stW 28 0
$g.DrawString($seedTag, $fTopMono, $brStampFg, (New-Object System.Drawing.RectangleF($stX, ($hy + 160), $stW, 28)), $sfCenter)
$recTxt = "$([string]$data.difficulty)  ·  $([string]$data.recorded_at)"
$recW = [Math]::Ceiling($g.MeasureString($recTxt, $fKicker).Width)
$g.DrawString($recTxt, $fKicker, $brMuted, ($W - $MX - 22 - $recW), ($hy + 194))

# 1E. 标志性 S-Wave 动态波浪飘带（精确三次贝塞尔中心线 + 切线倾角文字）
$ryBase = $hy + $hh - 56
$ribH = 40
$bx0 = -10.0; $by0 = $ryBase + 10.0
$bx1 = $W * 0.28; $by1 = $ryBase - 22.0
$bx2 = $W * 0.68; $by2 = $ryBase + 30.0
$bx3 = $W + 10.0; $by3 = $ryBase - 2.0

$pRibbonSh = New-Object System.Drawing.Drawing2D.GraphicsPath
$pRibbonSh.AddBezier($bx0, ($by0 + 7), $bx1, ($by1 + 7), $bx2, ($by2 + 7), $bx3, ($by3 + 7))
$pRibbonSh.AddLine($bx3, ($by3 + 7), $bx3, ($by3 + $ribH + 7))
$pRibbonSh.AddBezier($bx3, ($by3 + $ribH + 7), $bx2, ($by2 + $ribH + 7), $bx1, ($by1 + $ribH + 7), $bx0, ($by0 + $ribH + 7))
$pRibbonSh.CloseFigure()
$brRibSh = New-Object System.Drawing.SolidBrush($colRibbonSh)
$g.FillPath($brRibSh, $pRibbonSh)
$brRibSh.Dispose(); $pRibbonSh.Dispose()

$pRibbon = New-Object System.Drawing.Drawing2D.GraphicsPath
$pRibbon.AddBezier($bx0, $by0, $bx1, $by1, $bx2, $by2, $bx3, $by3)
$pRibbon.AddLine($bx3, $by3, $bx3, ($by3 + $ribH))
$pRibbon.AddBezier($bx3, ($by3 + $ribH), $bx2, ($by2 + $ribH), $bx1, ($by1 + $ribH), $bx0, ($by0 + $ribH))
$pRibbon.CloseFigure()
$g.FillPath($brRibbon, $pRibbon)
$penRibEdge = New-Object System.Drawing.Pen($colRibbonTxt, 1.4)
$g.DrawPath($penRibEdge, $pRibbon)
$penRibEdge.Dispose(); $pRibbon.Dispose()

$ribItems = @(
    @{ T=0.11; Txt="★  $([string]$data.outcome_label)" },
    @{ T=0.31; Txt="■  SEED $([string]$data.seed)" },
    @{ T=0.53; Txt="■  $([string]$data.duration)  ·  $($data.total_items_count) ITEMS" },
    @{ T=0.75; Txt="■  $($data.total_floors_count) FLOORS  ·  $($data.total_bosses_count) BOSSES" },
    @{ T=0.92; Txt="■  ISAACATLAS" }
)
foreach ($seg in $ribItems) {
    $t = [double]$seg.T; $u = 1.0 - $t
    $px = ($u*$u*$u*$bx0) + (3*$u*$u*$t*$bx1) + (3*$u*$t*$t*$bx2) + ($t*$t*$t*$bx3)
    $pyTop = ($u*$u*$u*$by0) + (3*$u*$u*$t*$by1) + (3*$u*$t*$t*$by2) + ($t*$t*$t*$by3)
    $pyMid = $pyTop + ($ribH * 0.5)
    $dxDt = 3*$u*$u*($bx1 - $bx0) + 6*$u*$t*($bx2 - $bx1) + 3*$t*$t*($bx3 - $bx2)
    $dyDt = 3*$u*$u*($by1 - $by0) + 6*$u*$t*($by2 - $by1) + 3*$t*$t*($by3 - $by2)
    $ang = [Math]::Atan2($dyDt, $dxDt) * (180.0 / [Math]::PI)
    $stR = $g.Save()
    $g.TranslateTransform([float]$px, [float]$pyMid)
    $g.RotateTransform([float]$ang)
    $g.DrawString($seg.Txt, $fRibbon, $brRibbonTxt, (New-Object System.Drawing.RectangleF(-150, -14, 300, 28)), $sfCenter)
    $g.Restore($stR)
}

$g.Clip = $savedClip
$g.DrawLine($penRule, 0, ($hy + $hh), $W, ($hy + $hh))

# ==============================================================================
# 2. SECTION 01 // DUAL TELEMETRY (双角色终局面板 + 共享资源条)
# ==============================================================================
$sy = [int]$data.stats_y; $sh = [int]$data.stats_h
Fill-Box $g $brBoard $MX $sy $ContentW $sh 0
Draw-Box $g $penBorder $MX $sy $ContentW $sh 0

Fill-Box $g $brIndexBg ($MX + 18) ($sy + 14) 30 22 0
$g.DrawString('01', $fKicker, $brIndexFg, (New-Object System.Drawing.RectangleF(($MX + 18), ($sy + 14), 30, 22)), $sfCenter)
$statsTitle = if ($data.is_dual) { '终局属性与双角色遥测  //  DUAL TELEMETRY' } else { '终局属性与资源遥测  //  TELEMETRY MATRIX' }
$g.DrawString($statsTitle, $fSection, $brText, ($MX + 58), ($sy + 13))

if (-not [string]::IsNullOrWhiteSpace([string]$data.primary_tag)) {
    $ptStr = [string]$data.primary_tag
    $titleW = [Math]::Ceiling($g.MeasureString($statsTitle, $fSection).Width)
    $ptX = $MX + 58 + $titleW + 14
    $ptW = [Math]::Ceiling($g.MeasureString($ptStr, $fMicro).Width) + 18
    Fill-Box $g $brStampBg $ptX ($sy + 14) $ptW 22 0
    $g.DrawString($ptStr, $fMicro, $brStampFg, (New-Object System.Drawing.RectangleF($ptX, ($sy + 14), $ptW, 22)), $sfCenter)
}
$g.DrawLine($penGrid, $MX, ($sy + 48), ($MX + $ContentW), ($sy + 48))

function Draw-KineticStatRow($graphics, $rowItems, [int]$x0, [int]$y0, [int]$totalW, [int]$cellH) {
    $gap = 10
    $cellW = [int][Math]::Floor(($totalW - ($gap * 5)) / 6)
    for ($c = 0; $c -lt 6; $c++) {
        if ($c -ge $rowItems.Count) { break }
        $st = $rowItems[$c]
        $cx = $x0 + ($c * ($cellW + $gap))
        Fill-Box $graphics $brCell $cx $y0 $cellW $cellH 0
        Draw-Box $graphics $penGrid $cx $y0 $cellW $cellH 0
        $tCol = ToneColor ([string]$st.tone)
        $brVal = New-Object System.Drawing.SolidBrush($tCol)
        Fill-Box $graphics $brVal $cx $y0 3 $cellH 0
        $graphics.DrawString([string]$st.label, $fStatLbl, $brSub, ($cx + 12), ($y0 + 9))
        $codeSz = $graphics.MeasureString([string]$st.code, $fKicker)
        $graphics.DrawString([string]$st.code, $fKicker, $brMuted, ($cx + $cellW - [Math]::Ceiling($codeSz.Width) - 10), ($y0 + 9))
        $graphics.DrawString([string]$st.value, $fStatVal, $brVal, (New-Object System.Drawing.RectangleF(($cx + 12), ($y0 + 28), ($cellW - 18), 32)), $sfEllipsis)
        $brVal.Dispose()
    }
}

$gridX = $MX + 18
$gridW = $ContentW - 36

Draw-KineticStatRow $g @($data.stats_row1) $gridX ($sy + 58) $gridW 68

# 共享资源与交易概率横条
$resY = $sy + 136
$resItems = @($data.stats_row2)
$resGap = 10
$resW = [int][Math]::Floor(($gridW - ($resGap * 5)) / 6)
for ($c = 0; $c -lt 6; $c++) {
    if ($c -ge $resItems.Count) { break }
    $st = $resItems[$c]
    $cx = $gridX + ($c * ($resW + $resGap))
    $tCol = ToneColor ([string]$st.tone)
    $brVal = New-Object System.Drawing.SolidBrush($tCol)
    if ($c -gt 0) {
        $g.DrawLine($penGrid, ($cx - 5), ($resY + 6), ($cx - 5), ($resY + 46))
    }
    $g.DrawString("$([string]$st.label)  $([string]$st.code)", $fKicker, $brMuted, ($cx + 6), ($resY + 5))
    $g.DrawString([string]$st.value, $fResVal, $brVal, (New-Object System.Drawing.RectangleF(($cx + 6), ($resY + 23), ($resW - 10), 26)), $sfEllipsis)
    $brVal.Dispose()
}

# P2+ 副角色（以扫等）独立终局面板
$secY = $sy + 198
foreach ($sp in @($data.secondary_players)) {
    $g.DrawLine($penGrid, $MX, $secY, ($MX + $ContentW), $secY)
    $bTxt = [string]$sp.badge
    $bW = [Math]::Ceiling($g.MeasureString($bTxt, $fMicro).Width) + 20
    Fill-Box $g $brP2Bg $gridX ($secY + 11) $bW 22 0
    $g.DrawString($bTxt, $fMicro, $brP2Fg, (New-Object System.Drawing.RectangleF($gridX, ($secY + 11), $bW, 22)), $sfCenter)
    $g.DrawString("$([string]$sp.name) 独立终局面板  //  SECONDARY UNIT", $fTblHdr, $brText, ($gridX + $bW + 10), ($secY + 14))

    $hpTxt = "HP  $([string]$sp.hearts)"
    $hpW = [Math]::Ceiling($g.MeasureString($hpTxt, $fMicro).Width) + 22
    Fill-Box $g $brDangSft ($gridX + $gridW - $hpW) ($secY + 11) $hpW 22 0
    $penHp = New-Object System.Drawing.Pen($colDanger, 1.0)
    Draw-Box $g $penHp ($gridX + $gridW - $hpW) ($secY + 11) $hpW 22 0
    $penHp.Dispose()
    $g.DrawString($hpTxt, $fMicro, $brDang, (New-Object System.Drawing.RectangleF(($gridX + $gridW - $hpW), ($secY + 11), $hpW, 22)), $sfCenter)

    Draw-KineticStatRow $g @($sp.stats_row) $gridX ($secY + 40) $gridW 64
    $secY += 112
}

# ==============================================================================
# 3. SECTION 02 // MINIMAL LARGE-ICON ARTIFACT FLOW (8 列大图标流，双角色分组)
# ==============================================================================
$by = [int]$data.build_y; $bh = [int]$data.build_h
Fill-Box $g $brBoard $MX $by $ContentW $bh 0
Draw-Box $g $penBorder $MX $by $ContentW $bh 0

Fill-Box $g $brIndexBg ($MX + 18) ($by + 16) 30 22 0
$g.DrawString('02', $fKicker, $brIndexFg, (New-Object System.Drawing.RectangleF(($MX + 18), ($by + 16), 30, 22)), $sfCenter)
$g.DrawString("核心构筑画廊  //  ARTIFACTS ($($data.total_items_count) 件)", $fSection, $brText, ($MX + 58), ($by + 15))
if ([int]$data.first_time_count -gt 0) {
    $ftTxt = "★ 本局首亮 $($data.first_time_count) 件"
    $ftW = [Math]::Ceiling($g.MeasureString($ftTxt, $fMicro).Width) + 22
    Fill-Box $g $brStarRim ($MX + $ContentW - 18 - $ftW) ($by + 15) $ftW 24 0
    $g.DrawString($ftTxt, $fMicro, $brStarTxt, (New-Object System.Drawing.RectangleF(($MX + $ContentW - 18 - $ftW), ($by + 15), $ftW, 24)), $sfCenter)
}
$g.DrawLine($penGrid, $MX, ($by + 50), ($MX + $ContentW), ($by + 50))

$groupsArr = @($data.item_groups)
$itemStartX = $gridX
$curY = $by + 62
$itemCols = 8
$itemGapX = 12
$itemGapY = 12
$itemCellW = [int][Math]::Floor(($gridW - ($itemGapX * ($itemCols - 1))) / $itemCols)
$itemCellH = 104

if ($groupsArr.Count -eq 0) {
    $g.DrawString('本局尚未记录到被动或主动道具。', $fSubtitle, $brMuted, $itemStartX, ($curY + 14))
    $curY += 60
} else {
    for ($gi = 0; $gi -lt $groupsArr.Count; $gi++) {
        $grp = $groupsArr[$gi]
        if ($gi -gt 0) { $curY += 16 }

        # 双角色分组标题条（雅各构筑 / 以扫构筑）
        if (-not [string]::IsNullOrWhiteSpace([string]$grp.label)) {
            $gbTxt = [string]$grp.badge
            $gbW = [Math]::Ceiling($g.MeasureString($gbTxt, $fMicro).Width) + 18
            $gBrBg = if ($grp.secondary) { $brP2Bg } else { $brStampBg }
            $gBrFg = if ($grp.secondary) { $brP2Fg } else { $brStampFg }
            Fill-Box $g $gBrBg $itemStartX ($curY + 2) $gbW 20 0
            $g.DrawString($gbTxt, $fMicro, $gBrFg, (New-Object System.Drawing.RectangleF($itemStartX, ($curY + 2), $gbW, 20)), $sfCenter)
            $g.DrawString([string]$grp.label, $fTblHdr, $brSub, ($itemStartX + $gbW + 10), ($curY + 4))
            $curY += 34
        }

        $gItems = @($grp.items)
        for ($i = 0; $i -lt $gItems.Count; $i++) {
            $it = $gItems[$i]
            $col = $i % $itemCols
            $row = [int][Math]::Floor($i / $itemCols)
            $ix = $itemStartX + ($col * ($itemCellW + $itemGapX))
            $iy = $curY + ($row * ($itemCellH + $itemGapY))

            # 极简大图标流：非首亮仅淡淡底色无多余杂框；★首亮配清晰高光框与顶角标
            if ($it.first_time) {
                Fill-Box $g $brStarBg $ix $iy $itemCellW $itemCellH 0
                Draw-Box $g $penStar $ix $iy $itemCellW $itemCellH 0
                Fill-Box $g $brStarRim ($ix + 6) ($iy + 6) 40 16 0
                $g.DrawString('★首亮', $fMicro, $brStarTxt, (New-Object System.Drawing.RectangleF(($ix + 6), ($iy + 6), 40, 16)), $sfCenter)
            } else {
                Fill-Box $g $brCell $ix $iy $itemCellW $itemCellH 0
            }

            # 54x54 大像素图标
            $iconSize = 54
            $iconX = $ix + [int][Math]::Floor(($itemCellW - $iconSize) / 2)
            $iconY = $iy + 16
            $okIcon = Draw-PixelIcon $g ([string]$it.icon_path) $iconX $iconY $iconSize
            if (-not $okIcon) {
                $g.DrawString("C$($it.id)", $fTblMono, $brMuted, (New-Object System.Drawing.RectangleF($ix, $iconY, $itemCellW, $iconSize)), $sfCenter)
            }

            # 简洁清晰的中文道具名
            $g.DrawString([string]$it.name, $fItemName, $brText, (New-Object System.Drawing.RectangleF(($ix + 6), ($iy + 76), ($itemCellW - 12), 22)), $sfCenter)
        }
        $rowsCnt = [int][Math]::Ceiling($gItems.Count / [double]$itemCols)
        if ($rowsCnt -lt 1) { $rowsCnt = 1 }
        $curY += ($rowsCnt * $itemCellH) + (($rowsCnt - 1) * $itemGapY)
    }
}

$trinketsArr = @($data.trinkets)
$pocketsArr  = @($data.pockets)
if ($trinketsArr.Count -gt 0 -or $pocketsArr.Count -gt 0) {
    $accY = $curY + 14
    $g.DrawLine($penGrid, $itemStartX, $accY, ($itemStartX + $gridW), $accY)
    $accX = $itemStartX
    $chipY = $accY + 12

    if ($trinketsArr.Count -gt 0) {
        $g.DrawString('TRINKETS', $fKicker, $brMuted, $accX, ($chipY + 9))
        $accX += 76
        foreach ($tk in $trinketsArr) {
            $tName = if (-not [string]::IsNullOrWhiteSpace([string]$tk.owner_name)) { "$([string]$tk.owner_name)·$([string]$tk.name)" } else { [string]$tk.name }
            if ($tk.golden) { $tName = "金 $tName" }
            $tw = [Math]::Min(210, [Math]::Ceiling($g.MeasureString($tName, $fTiny).Width) + 42)
            if (($accX + $tw) -gt ($itemStartX + $gridW)) { break }
            Fill-Box $g $(if ($tk.golden) { $brStarBg } else { $brCell }) $accX $chipY $tw 30 0
            Draw-Box $g $(if ($tk.golden) { $penStar } else { $penGrid }) $accX $chipY $tw 30 0
            $okTk = Draw-PixelIcon $g ([string]$tk.icon_path) ($accX + 6) ($chipY + 3) 24
            $txtOffset = if ($okTk) { 34 } else { 10 }
            $g.DrawString($tName, $fTiny, $(if ($tk.golden) { $brWarn } else { $brText }), (New-Object System.Drawing.RectangleF(($accX + $txtOffset), $chipY, ($tw - $txtOffset - 6), 30)), $sfEllipsis)
            $accX += ($tw + 8)
        }
        $accX += 14
    }

    if ($pocketsArr.Count -gt 0 -and ($accX + 90) -lt ($itemStartX + $gridW)) {
        $g.DrawString('POCKETS', $fKicker, $brMuted, $accX, ($chipY + 9))
        $accX += 70
        foreach ($pk in $pocketsArr) {
            $pStr = [string]$pk
            $pw = [Math]::Min(185, [Math]::Ceiling($g.MeasureString($pStr, $fTiny).Width) + 22)
            if (($accX + $pw) -gt ($itemStartX + $gridW)) { break }
            Fill-Box $g $brInfoSft $accX $chipY $pw 30 0
            Draw-Box $g $penInfo $accX $chipY $pw 30 0
            $g.DrawString($pStr, $fTiny, $brInfo, (New-Object System.Drawing.RectangleF(($accX + 8), $chipY, ($pw - 16), 30)), $sfEllipsis)
            $accX += ($pw + 8)
        }
    }
}

# ==============================================================================
# 4. SECTION 03 // KEY EXPEDITION LOG (关键层与首领时间轴 + 彩色房间)
# ==============================================================================
$ty = [int]$data.timeline_y; $th = [int]$data.timeline_h
Fill-Box $g $brBoard $MX $ty $ContentW $th 0
Draw-Box $g $penBorder $MX $ty $ContentW $th 0

$floorsArr = @($data.floors)
Fill-Box $g $brIndexBg ($MX + 18) ($ty + 15) 30 22 0
$g.DrawString('03', $fKicker, $brIndexFg, (New-Object System.Drawing.RectangleF(($MX + 18), ($ty + 15), 30, 22)), $sfCenter)
$flSub = if ([int]$data.key_floors_count -lt [int]$data.total_floors_count) {
    "关键 $($data.key_floors_count) / 共 $($data.total_floors_count) 层"
} else {
    "$($data.total_floors_count) 层"
}
$g.DrawString("关键楼层、彩色房间与首领节点  //  KEY EXPEDITION ($flSub)", $fSection, $brText, ($MX + 58), ($ty + 14))
$g.DrawLine($penGrid, $MX, ($ty + 48), ($MX + $ContentW), ($ty + 48))

$hdrY = $ty + 56
if ($data.has_room_tracking) {
    $legX = $gridX
    $g.DrawString('ROOMS', $fKicker, $brMuted, $legX, ($hdrY + 5))
    $legX += 56
    $legendRooms = @(
        @(14,'恶魔房'), @(15,'天使房'), @(4,'宝箱房'), @(2,'商店'), @(5,'首领房'),
        @(7,'隐藏房'), @(24,'星象房'), @(10,'诅咒/献祭'), @(12,'图书馆/骰子')
    )
    foreach ($lr in $legendRooms) {
        $rc = Get-RoomColors $lr[0]
        $lw = [Math]::Ceiling($g.MeasureString($lr[1], $fMicro).Width) + 14
        $brLBg = New-Object System.Drawing.SolidBrush($rc.Bg); $brLFg = New-Object System.Drawing.SolidBrush($rc.Fg); $penLBd = New-Object System.Drawing.Pen($rc.Bd, 1.0)
        Fill-Box $g $brLBg $legX $hdrY $lw 20 0; Draw-Box $g $penLBd $legX $hdrY $lw 20 0
        $g.DrawString($lr[1], $fMicro, $brLFg, (New-Object System.Drawing.RectangleF($legX, $hdrY, $lw, 20)), $sfCenter)
        $brLBg.Dispose(); $brLFg.Dispose(); $penLBd.Dispose()
        $legX += ($lw + 6)
    }
    $hdrY += 34
}

# 清爽 4 列海报时间轴（楼层 | 时间 | 交易房与彩色房间 | 首领）
$cFloorX = $gridX;        $cFloorW = 280
$cTimeX  = $gridX + 288;  $cTimeW  = 96
$cRoomX  = $gridX + 392;  $cRoomW  = 576
$cBossX  = $gridX + 976;  $cBossW  = $gridW - 976

$g.DrawString('关键楼层 STAGE', $fTblHdr, $brMuted, $cFloorX, ($hdrY + 4))
$g.DrawString('入层时间', $fTblHdr, $brMuted, $cTimeX, ($hdrY + 4))
$g.DrawString('交易房与彩色经过房间 ROOMS', $fTblHdr, $brMuted, $cRoomX, ($hdrY + 4))
$g.DrawString('击杀首领 BOSS KILLS', $fTblHdr, $brMuted, $cBossX, ($hdrY + 4))
$g.DrawLine($penGrid, $MX, ($hdrY + 28), ($MX + $ContentW), ($hdrY + 28))

$rowY = $hdrY + 32
$rowH = 48

if ($floorsArr.Count -eq 0) {
    $g.DrawString('本局暂无关键楼层记录。', $fTblCell, $brMuted, $cFloorX, ($rowY + 13))
} else {
    for ($fi = 0; $fi -lt $floorsArr.Count; $fi++) {
        $fl = $floorsArr[$fi]
        if (($fi % 2) -eq 1) {
            $g.FillRectangle($brStripe, ($MX + 1), $rowY, ($ContentW - 2), $rowH)
        }
        $g.DrawLine($penGrid, $MX, ($rowY + $rowH), ($MX + $ContentW), ($rowY + $rowH))

        $chCol = Get-ChapterColor ([int]$fl.stage) ([int]$fl.stage_type) ([string]$fl.floor_name)
        $brCh = New-Object System.Drawing.SolidBrush($chCol)
        Fill-Box $g $brCh $cFloorX ($rowY + 12) 4 24 0
        $brCh.Dispose()

        $idxTxt = ("{0:D2}" -f [int]$fl.index_no)
        $g.DrawString($idxTxt, $fTblMono, $brIndexBg, ($cFloorX + 12), ($rowY + 15))
        $g.DrawString([string]$fl.floor_name, $fTblCell, $brText, (New-Object System.Drawing.RectangleF(($cFloorX + 42), $rowY, 150, $rowH)), $sfEllipsis)
        if (-not [string]::IsNullOrWhiteSpace([string]$fl.curse)) {
            $curseChipW = [Math]::Min(82, [Math]::Ceiling($g.MeasureString([string]$fl.curse, $fMicro).Width) + 12)
            Fill-Box $g $brWarnSft ($cFloorX + 194) ($rowY + 14) $curseChipW 20 0
            $g.DrawString([string]$fl.curse, $fMicro, $brWarn, (New-Object System.Drawing.RectangleF(($cFloorX + 198), ($rowY + 14), ($curseChipW - 8), 20)), $sfEllipsis)
        }

        $g.DrawString([string]$fl.entered_at, $fTblMono, $brSub, (New-Object System.Drawing.RectangleF($cTimeX, $rowY, $cTimeW, $rowH)), $sfEllipsis)

        $roomsArr = @($fl.rooms)
        if ($roomsArr.Count -eq 0) {
            $g.DrawString('—', $fTiny, $brMuted, $cRoomX, ($rowY + 15))
        } else {
            $rx = $cRoomX
            foreach ($rm in $roomsArr) {
                $rc = Get-RoomColors ([int]$rm.room_type)
                $rLbl = [string]$rm.label
                $rw = [Math]::Ceiling($g.MeasureString($rLbl, $fMicro).Width) + 14
                if (($rx + $rw) -gt ($cRoomX + $cRoomW)) { break }
                $brRBg = New-Object System.Drawing.SolidBrush($rc.Bg)
                $brRFg = New-Object System.Drawing.SolidBrush($rc.Fg)
                $penRBd = New-Object System.Drawing.Pen($(if ($rm.muted) { $colBorder } else { $rc.Bd }), 1.0)
                Fill-Box $g $brRBg $rx ($rowY + 13) $rw 22 0
                Draw-Box $g $penRBd $rx ($rowY + 13) $rw 22 0
                $g.DrawString($rLbl, $fMicro, $brRFg, (New-Object System.Drawing.RectangleF($rx, ($rowY + 13), $rw, 22)), $sfCenter)
                $brRBg.Dispose(); $brRFg.Dispose(); $penRBd.Dispose()
                $rx += ($rw + 6)
            }
        }

        $bossesArr = @($fl.bosses)
        if ($bossesArr.Count -eq 0) {
            $g.DrawString('—', $fTiny, $brMuted, $cBossX, ($rowY + 15))
        } else {
            $bx = $cBossX
            foreach ($bs in $bossesArr) {
                $bPrefix = if ($bs.major) { '★ ' } else { '' }
                $bLabel = if ([string]::IsNullOrWhiteSpace([string]$bs.time)) { "$bPrefix$($bs.name)" } else { "$bPrefix$($bs.name) · $($bs.time)" }
                $hasIcon = -not [string]::IsNullOrWhiteSpace([string]$bs.icon_path) -and (Test-Path -LiteralPath ([string]$bs.icon_path))
                $padL = if ($hasIcon) { 30 } else { 10 }
                $bw = [Math]::Min(260, [Math]::Ceiling($g.MeasureString($bLabel, $fMicro).Width) + $padL + 12)
                if (($bx + $bw) -gt ($MX + $ContentW - 14)) { break }
                Fill-Box $g $(if ($bs.major) { $brStarBg } else { $brCell }) $bx ($rowY + 10) $bw 28 0
                Draw-Box $g $(if ($bs.major) { $penStar } else { $penBorder }) $bx ($rowY + 10) $bw 28 0
                if ($hasIcon) {
                    $null = Draw-PixelIcon $g ([string]$bs.icon_path) ($bx + 5) ($rowY + 13) 22
                }
                $g.DrawString($bLabel, $fMicro, $(if ($bs.major) { $brHeroAcc } else { $brText }), (New-Object System.Drawing.RectangleF(($bx + $padL), ($rowY + 10), ($bw - $padL - 6), 28)), $sfEllipsis)
                $bx += ($bw + 6)
            }
        }

        $rowY += $rowH
    }
}

# ==============================================================================
# 5. SWISS PERIMETER FOOTER BAR
# ==============================================================================
$fy = $H - 42
$g.DrawLine($penRule, 0, ($fy - 10), $W, ($fy - 10))
$g.DrawString([string]$data.footer_left, $fTiny, $brMuted, $MX, ($fy + 2))
$footRight = "ISAACATLAS v2.4  //  $colThemeTag  ·  LOCAL RENDER"
$frSize = $g.MeasureString($footRight, $fTinyMono)
$g.DrawString($footRight, $fTinyMono, $brIndexBg, ($W - $MX - [Math]::Ceiling($frSize.Width)), ($fy + 2))

$bmp.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)

$g.Dispose(); $bmp.Dispose()
$fTopMono.Dispose(); $fKicker.Dispose(); $fHeroTitle.Dispose(); $fGiantNum.Dispose()
$fRibbon.Dispose(); $fSubtitle.Dispose(); $fSection.Dispose(); $fBadge.Dispose()
$fStatLbl.Dispose(); $fStatVal.Dispose(); $fResVal.Dispose(); $fItemName.Dispose()
$fMicro.Dispose(); $fTblHdr.Dispose(); $fTblCell.Dispose(); $fTblMono.Dispose()
$fTiny.Dispose(); $fTinyMono.Dispose()
$brBoard.Dispose(); $brCell.Dispose(); $brStripe.Dispose(); $brText.Dispose()
$brSub.Dispose(); $brMuted.Dispose(); $brHeroAcc.Dispose(); $brGiantNum.Dispose()
$brRibbon.Dispose(); $brRibbonTxt.Dispose(); $brIndexBg.Dispose(); $brIndexFg.Dispose()
$brStampBg.Dispose(); $brStampFg.Dispose(); $brP2Bg.Dispose(); $brP2Fg.Dispose()
$brStarRim.Dispose(); $brStarBg.Dispose(); $brStarTxt.Dispose()
$brInfo.Dispose(); $brInfoSft.Dispose(); $brDang.Dispose(); $brDangSft.Dispose()
$brWarn.Dispose(); $brWarnSft.Dispose()
$penGrid.Dispose(); $penBorder.Dispose(); $penRule.Dispose(); $penStar.Dispose()
$penCorner.Dispose(); $penInfo.Dispose()
$sfEllipsis.Dispose(); $sfCenter.Dispose()
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_run_duration_cleanly() {
        assert_eq!(format_run_duration(0), "00:00");
        assert_eq!(format_run_duration(65), "01:05");
        assert_eq!(format_run_duration(3661), "1:01:01");
    }

    #[test]
    fn dynamic_height_groups_dual_items_and_filters_key_floors() {
        let short_run = RunSummaryCardInput::default();
        assert!(estimate_run_summary_card_height(&short_run) >= CARD_MIN_HEIGHT);

        let mut big_run = RunSummaryCardInput {
            outcome: RunSummaryOutcome::Victory,
            character_name: "雅各和以扫".into(),
            is_dual_character: true,
            seed: "dual8899".into(),
            difficulty: "困难".into(),
            duration_secs: 2450,
            recorded_at: "2026-12-26 00:20".into(),
            privacy_mask: true,
            secondary_players: vec![RunSummarySecondaryPlayer {
                player_index: 1,
                name_zh: "以扫".into(),
                stats: RunStatsSnapshot {
                    speed: 1.32,
                    tears: 3.85,
                    damage: 18.6,
                    range: 7.4,
                    shot_speed: 1.05,
                    luck: -1.0,
                    hearts_label: "2/3红 + 4魂".into(),
                    ..Default::default()
                },
            }],
            ..Default::default()
        };
        for id in 1..=20u32 {
            big_run.items.push(RunSummaryItem {
                id,
                name_zh: format!("道具 {id}"),
                quality: Some((id % 5) as u8),
                icon_path: None,
                first_time_collected: id % 7 == 0,
                owner_name_zh: if id % 2 == 0 { "以扫" } else { "雅各" }.into(),
                owner_is_secondary: id % 2 == 0,
                room_type: if id % 3 == 0 { 14 } else { 4 },
                room_name_zh: if id % 3 == 0 { "恶魔房" } else { "宝箱房" }.into(),
            });
        }
        // 构造 6 层：其中第 1 层无首领且无交易房（应被关键层过滤跳过），其余 5 层为关键层
        for i in 1..=6u32 {
            big_run.floors.push(RunSummaryFloorVisit {
                stage: i as u8,
                stage_type: 0,
                floor_name_zh: format!("第 {i} 层"),
                entered_at_label: format!("{:02}:00", i * 2),
                curse_zh: None,
                visited_rooms: vec![(4, "宝箱房".into())],
                devil_spawned: i == 2,
                devil_visited: i == 2,
                angel_spawned: i == 4,
                angel_visited: i == 4,
                bosses: if i >= 2 {
                    vec![RunSummaryBossKill {
                        name_zh: "首领".into(),
                        timestamp_label: format!("{:02}:45", i * 2),
                        icon_path: None,
                        is_major_mark: i == 6,
                    }]
                } else {
                    Vec::new()
                },
            });
        }

        let payload = build_payload(&big_run);
        assert_eq!(payload.width, 1440);
        assert!(payload.height > 1200);
        assert_eq!(payload.seed, "DUAL8899");
        assert_eq!(payload.secondary_players.len(), 1);
        assert_eq!(payload.item_groups.len(), 2);
        assert_eq!(payload.total_floors_count, 6);
        assert_eq!(payload.key_floors_count, 5);
        assert!(payload.devil_summary.contains("进 1"));
        assert!(payload.angel_summary.contains("进 1"));
        assert!(payload.footer_left.contains("PRIVACY SAFE"));
        assert!(payload.timeline_y > payload.build_y + payload.build_h);
    }

    #[test]
    fn encodes_ps1_with_utf8_bom_prefix() {
        let encoded = encode_ps1_with_utf8_bom("中文测试");
        assert_eq!(&encoded[0..3], &[0xEF, 0xBB, 0xBF]);
        assert_eq!(std::str::from_utf8(&encoded[3..]).unwrap(), "中文测试");
    }
}
