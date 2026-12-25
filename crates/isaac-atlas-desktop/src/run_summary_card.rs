//! 单局汇总战绩卡（Run Summary Card）本地 PNG 导出器（1280 × 动态高度，自动适配大量道具与多楼层）。
//!
//! 视觉采用出版级编辑数据表格美学（清晰 1px 网格线、等宽数值矩阵、紧凑构筑墙与楼层首领时间轴），
//! 同步适配当前房间主题（羊皮纸 / 天使房 / 恶魔房），基于 Windows `.NET System.Drawing`（GDI+），
//! 零额外联网依赖，脚本文件强制写入 UTF-8 BOM (`0xEF 0xBB 0xBF`) 兼容 Windows PowerShell 5.1。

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

/// 单局结束时的面板属性与资源快照（2 行 × 6 列等宽指标矩阵）。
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
    /// 血量展示文本，例如 `"3红 + 4魂"`、`"6/6 ♥"` 或 `"12 魂心"`。
    pub hearts_label: String,
    pub coins: u32,
    pub bombs: u32,
    pub keys: u32,
}

/// 构筑墙中的单件收集道具。
#[derive(Debug, Clone)]
pub struct RunSummaryItem {
    pub id: u32,
    pub name_zh: String,
    pub quality: Option<u8>,
    pub icon_path: Option<PathBuf>,
    /// 本局首次点亮图鉴标记（渲染金色描边与 `✨ 首亮` 徽章）。
    pub first_time_collected: bool,
}

/// 构筑墙中的饰品条目。
#[derive(Debug, Clone)]
pub struct RunSummaryTrinket {
    pub id: u32,
    pub name_zh: String,
    pub icon_path: Option<PathBuf>,
}

/// 单层内的首领击杀记录。
#[derive(Debug, Clone)]
pub struct RunSummaryBossKill {
    pub name_zh: String,
    pub timestamp_label: String,
    pub icon_path: Option<PathBuf>,
}

/// 楼层推进与首领击杀时间轴条目。
#[derive(Debug, Clone)]
pub struct RunSummaryFloorVisit {
    pub floor_name_zh: String,
    pub entered_at_label: String,
    pub curse_zh: Option<String>,
    pub bosses: Vec<RunSummaryBossKill>,
}

/// 渲染单局汇总 PNG 战绩卡所需的完整输入（自包含结构体，不耦合外部模块细节）。
#[derive(Debug, Clone)]
pub struct RunSummaryCardInput {
    pub outcome: RunSummaryOutcome,
    pub character_name: String,
    pub character_icon_path: Option<PathBuf>,
    pub seed: String,
    pub difficulty: String,
    pub duration_secs: u64,
    pub recorded_at: String,
    pub final_destination_zh: Option<String>,
    pub stats: RunStatsSnapshot,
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
            seed: "---- ----".into(),
            difficulty: "困难".into(),
            duration_secs: 0,
            recorded_at: "未知时间".into(),
            final_destination_zh: None,
            stats: RunStatsSnapshot {
                hearts_label: "—".into(),
                ..Default::default()
            },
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

/// 与 PowerShell GDI+ 渲染器完全一致的布局常量与动态高度计算（宽固定 1280，最小高 860）。
const CARD_WIDTH: u32 = 1280;
const CARD_MIN_HEIGHT: u32 = 860;
const ITEM_COLS: usize = 12;
const ITEM_CELL_H: u32 = 88;
const ITEM_ROW_GAP: u32 = 8;
const FLOOR_ROW_H: u32 = 42;

#[derive(Debug, Clone, Serialize)]
struct PayloadStatTile {
    label: String,
    value: String,
    tone: String,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadItem {
    id: u32,
    name: String,
    quality: i32,
    icon_path: Option<String>,
    first_time: bool,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadTrinket {
    id: u32,
    name: String,
    icon_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadBoss {
    name: String,
    time: String,
    icon_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PayloadFloor {
    floor_name: String,
    entered_at: String,
    curse: String,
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
    subtitle: String,
    seed: String,
    difficulty: String,
    duration: String,
    recorded_at: String,
    privacy_masked: bool,
    footer_left: String,
    first_time_count: usize,
    total_items_count: usize,
    stats_row1: Vec<PayloadStatTile>,
    stats_row2: Vec<PayloadStatTile>,
    items: Vec<PayloadItem>,
    trinkets: Vec<PayloadTrinket>,
    pockets: Vec<String>,
    floors: Vec<PayloadFloor>,
    // 预计算布局坐标，确保宽/高与区块间距零重叠
    build_y: u32,
    build_h: u32,
    timeline_y: u32,
    timeline_h: u32,
}

/// 估算渲染后 PNG 的动态高度（单位 px，至少 `860`）。
pub fn estimate_run_summary_card_height(input: &RunSummaryCardInput) -> u32 {
    build_payload(input).height
}

fn format_pct(val: f32) -> String {
    let clamped = val.clamp(0.0, 100.0);
    format!("{clamped:.1}%")
}

fn build_payload(input: &RunSummaryCardInput) -> RunSummaryCardPayload {
    let first_time_count = input
        .items
        .iter()
        .filter(|i| i.first_time_collected)
        .count();

    let item_rows = if input.items.is_empty() {
        1
    } else {
        input.items.len().div_ceil(ITEM_COLS)
    };
    let items_grid_h = if input.items.is_empty() {
        54u32
    } else {
        (item_rows as u32) * ITEM_CELL_H + ((item_rows.saturating_sub(1)) as u32) * ITEM_ROW_GAP
    };
    let has_trinkets_or_pockets = !input.trinkets.is_empty() || !input.pockets.is_empty();
    let accessories_h = if has_trinkets_or_pockets { 58u32 } else { 0u32 };

    // 布局纵向坐标（固定外边距 36px）：
    // Header: y = 36, h = 118 -> ends 154
    // Stats Matrix: y = 172, h = 166 -> ends 338
    // Build Wall: y = 356
    let build_y: u32 = 356;
    let build_header_h: u32 = 52;
    let build_padding_bottom: u32 = 20;
    let build_h = build_header_h + items_grid_h + accessories_h + build_padding_bottom;

    let timeline_y = build_y + build_h + 18;
    let floor_rows = input.floors.len().max(1) as u32;
    let timeline_header_h: u32 = 82; // 标题栏 + 表头行
    let timeline_h = timeline_header_h + floor_rows * FLOOR_ROW_H + 18;

    let footer_h: u32 = 52;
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
        Some(dest) => format!("终局节点：{dest} · 共计 {} 件道具 / {} 层推进", input.items.len(), input.floors.len()),
        None => format!("单局完整归档 · 共计 {} 件道具 / {} 层推进", input.items.len(), input.floors.len()),
    };

    let footer_left = if input.privacy_mask {
        "隐私脱敏已开启 · 已移除本地路径与账号标识（仅保留本局可分享种子与构筑）".to_string()
    } else {
        input
            .save_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("存档来源：{s}"))
            .unwrap_or_else(|| "以撒的结合：忏悔+ · 本地单局归档".to_string())
    };

    let s = &input.stats;
    let hearts_val = if s.hearts_label.trim().is_empty() {
        "—".to_string()
    } else {
        s.hearts_label.trim().to_string()
    };

    let stats_row1 = vec![
        PayloadStatTile {
            label: "移速 SPD".into(),
            value: format!("{:.2}", s.speed),
            tone: "neutral".into(),
        },
        PayloadStatTile {
            label: "射速 TEARS".into(),
            value: format!("{:.2}", s.tears),
            tone: "info".into(),
        },
        PayloadStatTile {
            label: "伤害 DMG".into(),
            value: format!("{:.2}", s.damage),
            tone: "danger".into(),
        },
        PayloadStatTile {
            label: "射程 RNG".into(),
            value: format!("{:.2}", s.range),
            tone: "neutral".into(),
        },
        PayloadStatTile {
            label: "弹速 SHOT".into(),
            value: format!("{:.2}", s.shot_speed),
            tone: "neutral".into(),
        },
        PayloadStatTile {
            label: "幸运 LUCK".into(),
            value: format!("{:+.2}", s.luck),
            tone: if s.luck >= 0.0 { "success" } else { "warning" }.into(),
        },
    ];

    let stats_row2 = vec![
        PayloadStatTile {
            label: "恶魔房 DEVIL".into(),
            value: format_pct(s.devil_chance),
            tone: "danger".into(),
        },
        PayloadStatTile {
            label: "天使房 ANGEL".into(),
            value: format_pct(s.angel_chance),
            tone: "info".into(),
        },
        PayloadStatTile {
            label: "血量 HP".into(),
            value: hearts_val,
            tone: "danger".into(),
        },
        PayloadStatTile {
            label: "金币 COINS".into(),
            value: format!("{:02}", s.coins),
            tone: "warning".into(),
        },
        PayloadStatTile {
            label: "炸弹 BOMBS".into(),
            value: format!("{:02}", s.bombs),
            tone: "neutral".into(),
        },
        PayloadStatTile {
            label: "钥匙 KEYS".into(),
            value: format!("{:02}", s.keys),
            tone: "warning".into(),
        },
    ];

    let items = input
        .items
        .iter()
        .map(|it| PayloadItem {
            id: it.id,
            name: it.name_zh.clone(),
            quality: it.quality.map(i32::from).unwrap_or(-1),
            icon_path: it
                .icon_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            first_time: it.first_time_collected,
        })
        .collect();

    let trinkets = input
        .trinkets
        .iter()
        .map(|t| PayloadTrinket {
            id: t.id,
            name: t.name_zh.clone(),
            icon_path: t
                .icon_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
        })
        .collect();

    let floors = input
        .floors
        .iter()
        .map(|f| PayloadFloor {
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
                .unwrap_or("无")
                .to_string(),
            bosses: f
                .bosses
                .iter()
                .map(|b| PayloadBoss {
                    name: b.name_zh.clone(),
                    time: b.timestamp_label.clone(),
                    icon_path: b
                        .icon_path
                        .as_ref()
                        .map(|p| p.to_string_lossy().to_string()),
                })
                .collect(),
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
        stats_row1,
        stats_row2,
        items,
        trinkets,
        pockets: input.pockets.clone(),
        floors,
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

/// 在本地渲染并导出单局汇总 PNG 战绩卡（1280 × 动态高度，至少 860px）。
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

function Fill-RoundedRect($graphics, $brush, [float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-RoundedRectPath $x $y $w $h $r
    $graphics.FillPath($brush, $p)
    $p.Dispose()
}

function Draw-RoundedRect($graphics, $pen, [float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-RoundedRectPath $x $y $w $h $r
    $graphics.DrawPath($pen, $p)
    $p.Dispose()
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

switch ($data.theme) {
    'angel_room' {
        $bgTop = HexCol 'DDE6EE'; $bgBot = HexCol 'DDE6EE'
        $panelBg = HexCol 'F2F7FB'; $tileBg = HexCol 'D7E3EE'; $stripeBg = HexCol 'E4EEF6'
        $borderCol = HexCol 'A9C0D4'; $hairlineCol = HexCol 'C3D4E3'
        $accentCol = HexCol '1E4E70'; $goldCol = HexCol 'C69224'; $goldSoft = HexCol 'C69224' 44
        $textCol = HexCol '142534'; $subCol = HexCol '33526A'; $mutedCol = HexCol '567187'
        $colSuccess = HexCol '247D5B'; $colInfo = HexCol '235D96'; $colDanger = HexCol 'B2383A'; $colWarn = HexCol 'A87312'
        $badgeFg = HexCol 'F8FBFE'
    }
    'devil_room' {
        $bgTop = HexCol '130E10'; $bgBot = HexCol '130E10'
        $panelBg = HexCol '1C1418'; $tileBg = HexCol '261B20'; $stripeBg = HexCol '21181C'
        $borderCol = HexCol '3F2C33'; $hairlineCol = HexCol '302127'
        $accentCol = HexCol 'D94242'; $goldCol = HexCol 'D99B43'; $goldSoft = HexCol 'D99B43' 38
        $textCol = HexCol 'F3EAE8'; $subCol = HexCol 'C0ACA9'; $mutedCol = HexCol '8D777A'
        $colSuccess = HexCol '44C082'; $colInfo = HexCol '67A4EE'; $colDanger = HexCol 'EE5A5A'; $colWarn = HexCol 'E8AE44'
        $badgeFg = HexCol 'FFFDFC'
    }
    'vektor_obsidian' {
        $bgTop = HexCol '0C1016'; $bgBot = HexCol '0C1016'
        $panelBg = HexCol '131A23'; $tileBg = HexCol '1A2330'; $stripeBg = HexCol '17202B'
        $borderCol = HexCol '263445'; $hairlineCol = HexCol '1E2A38'
        $accentCol = HexCol '2FA8E8'; $goldCol = HexCol '2AB8A8'; $goldSoft = HexCol '2FA8E8' 38
        $textCol = HexCol 'EBF2FA'; $subCol = HexCol '9FB2C5'; $mutedCol = HexCol '6D8196'
        $colSuccess = HexCol '32C991'; $colInfo = HexCol '5DA4F5'; $colDanger = HexCol 'F06A6A'; $colWarn = HexCol 'F0B62B'
        $badgeFg = HexCol '07121B'
    }
    default {
        $bgTop = HexCol 'E8E0CE'; $bgBot = HexCol 'E8E0CE'
        $panelBg = HexCol 'F5F0E5'; $tileBg = HexCol 'DDD3BE'; $stripeBg = HexCol 'ECE4D3'
        $borderCol = HexCol 'C2B69F'; $hairlineCol = HexCol 'D2C7B2'
        $accentCol = HexCol 'B84F1F'; $goldCol = HexCol 'D5A56E'; $goldSoft = HexCol 'D5A56E' 48
        $textCol = HexCol '292722'; $subCol = HexCol '575045'; $mutedCol = HexCol '6E6352'
        $colSuccess = HexCol '34835C'; $colInfo = HexCol '315F91'; $colDanger = HexCol 'B54343'; $colWarn = HexCol 'B27A22'
        $badgeFg = HexCol 'FAF6EE'
    }
}

$bgBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    (New-Object System.Drawing.Point(0, 0)),
    (New-Object System.Drawing.Point($W, $H)),
    $bgTop, $bgBot
)
$g.FillRectangle($bgBrush, 0, 0, $W, $H)
$bgBrush.Dispose()

# 外框（出版级双层细线）
$penOuter = New-Object System.Drawing.Pen($borderCol, 1.5)
Draw-RoundedRect $g $penOuter 16 16 ($W - 32) ($H - 32) 14
$penOuter.Dispose()

$uiFont = 'Microsoft YaHei UI'
$monoFont = 'Consolas'

$fCharTitle = New-Object System.Drawing.Font($uiFont, 21, [System.Drawing.FontStyle]::Bold)
$fSubtitle  = New-Object System.Drawing.Font($uiFont, 10.5, [System.Drawing.FontStyle]::Regular)
$fSection   = New-Object System.Drawing.Font($uiFont, 12, [System.Drawing.FontStyle]::Bold)
$fBadge     = New-Object System.Drawing.Font($uiFont, 10.5, [System.Drawing.FontStyle]::Bold)
$fMetaLbl   = New-Object System.Drawing.Font($monoFont, 8.5, [System.Drawing.FontStyle]::Bold)
$fMetaVal   = New-Object System.Drawing.Font($monoFont, 11.5, [System.Drawing.FontStyle]::Bold)
$fStatLbl   = New-Object System.Drawing.Font($uiFont, 8.5, [System.Drawing.FontStyle]::Bold)
$fStatVal   = New-Object System.Drawing.Font($monoFont, 15.5, [System.Drawing.FontStyle]::Bold)
$fItemName  = New-Object System.Drawing.Font($uiFont, 8, [System.Drawing.FontStyle]::Regular)
$fStar      = New-Object System.Drawing.Font($uiFont, 7.5, [System.Drawing.FontStyle]::Bold)
$fTblHdr    = New-Object System.Drawing.Font($uiFont, 9.5, [System.Drawing.FontStyle]::Bold)
$fTblCell   = New-Object System.Drawing.Font($uiFont, 9.5, [System.Drawing.FontStyle]::Regular)
$fTblMono   = New-Object System.Drawing.Font($monoFont, 9.5, [System.Drawing.FontStyle]::Bold)
$fTiny      = New-Object System.Drawing.Font($uiFont, 8.5, [System.Drawing.FontStyle]::Regular)
$fTinyMono  = New-Object System.Drawing.Font($monoFont, 8.5, [System.Drawing.FontStyle]::Regular)

$brText    = New-Object System.Drawing.SolidBrush($textCol)
$brSub     = New-Object System.Drawing.SolidBrush($subCol)
$brMuted   = New-Object System.Drawing.SolidBrush($mutedCol)
$brPanel   = New-Object System.Drawing.SolidBrush($panelBg)
$brTile    = New-Object System.Drawing.SolidBrush($tileBg)
$brStripe  = New-Object System.Drawing.SolidBrush($stripeBg)
$brAcc     = New-Object System.Drawing.SolidBrush($accentCol)
$brGold    = New-Object System.Drawing.SolidBrush($goldCol)
$brGoldSft = New-Object System.Drawing.SolidBrush($goldSoft)
$brBadgeFg = New-Object System.Drawing.SolidBrush($badgeFg)

$penBorder = New-Object System.Drawing.Pen($borderCol, 1.2)
$penHair   = New-Object System.Drawing.Pen($hairlineCol, 1.0)
$penGold   = New-Object System.Drawing.Pen($goldCol, 1.8)

$sfEllipsis = New-Object System.Drawing.StringFormat
$sfEllipsis.Trimming = [System.Drawing.StringTrimming]::EllipsisCharacter
$sfEllipsis.FormatFlags = [System.Drawing.StringFormatFlags]::NoWrap
$sfEllipsis.LineAlignment = [System.Drawing.StringAlignment]::Center

$sfCenter = New-Object System.Drawing.StringFormat
$sfCenter.Alignment = [System.Drawing.StringAlignment]::Center
$sfCenter.LineAlignment = [System.Drawing.StringAlignment]::Center
$sfCenter.Trimming = [System.Drawing.StringTrimming]::EllipsisCharacter
$sfCenter.FormatFlags = [System.Drawing.StringFormatFlags]::NoWrap

$MX = 36
$CW = $W - ($MX * 2) # 1208

# ==============================================================================
# 1. HEADER BAND (y = 36, h = 118)
# ==============================================================================
$hy = 36; $hh = 118
Fill-RoundedRect $g $brPanel $MX $hy $CW $hh 10
Draw-RoundedRect $g $penBorder $MX $hy $CW $hh 10

# 顶部结果色条
$outcomeCol = switch ($data.outcome_code) {
    'victory' { $colSuccess }
    'defeat'  { $colDanger }
    'restart' { $colWarn }
    default   { $colInfo }
}
$brOutcome = New-Object System.Drawing.SolidBrush($outcomeCol)
Fill-RoundedRect $g $brOutcome ($MX + 1) ($hy + 1) 7 ($hh - 2) 3

# 角色头像框 (76x76)
$avX = $MX + 22; $avY = $hy + 21; $avS = 76
Fill-RoundedRect $g $brTile $avX $avY $avS $avS 8
Draw-RoundedRect $g $penBorder $avX $avY $avS $avS 8
$drewChar = Draw-PixelIcon $g ([string]$data.character_icon_path) ($avX + 10) ($avY + 10) 56
if (-not $drewChar) {
    $initChar = if ([string]$data.character_name) { ([string]$data.character_name).Substring(0, 1) } else { 'I' }
    $g.DrawString($initChar, $fCharTitle, $brAcc, (New-Object System.Drawing.RectangleF($avX, $avY, $avS, $avS)), $sfCenter)
}

# 角色名 + 结局徽章 + 副标题
$titleX = $avX + $avS + 18
$g.DrawString([string]$data.character_name, $fCharTitle, $brText, (New-Object System.Drawing.RectangleF($titleX, ($hy + 18), 420, 38)), $sfEllipsis)

$nameMeasure = $g.MeasureString([string]$data.character_name, $fCharTitle)
$badgeX = [Math]::Min($titleX + [Math]::Ceiling($nameMeasure.Width) + 14, $titleX + 430)
$badgeW = 94
Fill-RoundedRect $g $brOutcome $badgeX ($hy + 24) $badgeW 28 6
$g.DrawString([string]$data.outcome_label, $fBadge, $brBadgeFg, (New-Object System.Drawing.RectangleF($badgeX, ($hy + 24), $badgeW, 28)), $sfCenter)

if ($data.privacy_masked) {
    $privX = $badgeX + $badgeW + 8
    $brPrivBg = New-Object System.Drawing.SolidBrush((HexCol '1B8254' 32))
    $brPrivFg = New-Object System.Drawing.SolidBrush($colSuccess)
    Fill-RoundedRect $g $brPrivBg $privX ($hy + 26) 84 24 5
    $g.DrawString('隐私脱敏', $fTiny, $brPrivFg, (New-Object System.Drawing.RectangleF($privX, ($hy + 26), 84, 24)), $sfCenter)
    $brPrivBg.Dispose(); $brPrivFg.Dispose()
}

$g.DrawString([string]$data.subtitle, $fSubtitle, $brSub, (New-Object System.Drawing.RectangleF($titleX, ($hy + 64), 560, 28)), $sfEllipsis)
$g.DrawString('ISAACATLAS RUN ARCHIVE // REPENTANCE+', $fMetaLbl, $brMuted, ($titleX + 1), ($hy + 92))

# 右侧 4 格等宽元数据条（SEED / 难度 / 用时 / 日期）
$metaX = $MX + $CW - 492
$metaY = $hy + 18
$metaCells = @(
    @{ L='SEED'; V=[string]$data.seed; W=132 },
    @{ L='难度'; V=[string]$data.difficulty; W=88 },
    @{ L='用时'; V=[string]$data.duration; W=96 },
    @{ L='日期'; V=[string]$data.recorded_at; W=158 }
)
$cx = $metaX
foreach ($mc in $metaCells) {
    Fill-RoundedRect $g $brTile $cx $metaY $mc.W 82 6
    Draw-RoundedRect $g $penHair $cx $metaY $mc.W 82 6
    $g.DrawString($mc.L, $fMetaLbl, $brMuted, ($cx + 10), ($metaY + 12))
    $g.DrawString($mc.V, $fMetaVal, $brText, (New-Object System.Drawing.RectangleF(($cx + 8), ($metaY + 34), ($mc.W - 14), 34)), $sfEllipsis)
    $cx += ($mc.W + 6)
}

$brOutcome.Dispose()

# ==============================================================================
# 2. STATS MATRIX (y = 172, h = 166) — 2 rows × 6 columns crisp bordered tiles
# ==============================================================================
$sy = 172; $sh = 166
Fill-RoundedRect $g $brPanel $MX $sy $CW $sh 10
Draw-RoundedRect $g $penBorder $MX $sy $CW $sh 10

$g.DrawString('终局属性与资源矩阵  //  STATS MATRIX', $fSection, $brText, ($MX + 18), ($sy + 12))
$g.DrawLine($penHair, $MX, ($sy + 42), ($MX + $CW), ($sy + 42))

function ToneColor([string]$tone) {
    switch ($tone) {
        'success' { return $colSuccess }
        'info'    { return $colInfo }
        'danger'  { return $colDanger }
        'warning' { return $colWarn }
        default   { return $textCol }
    }
}

$gridX = $MX + 14
$gridW = $CW - 28
$tileGap = 8
$tileW = [int][Math]::Floor(($gridW - ($tileGap * 5)) / 6)
$tileH = 52

$rows = @(@($data.stats_row1), @($data.stats_row2))
for ($r = 0; $r -lt 2; $r++) {
    $ry = $sy + 50 + ($r * ($tileH + 8))
    $rowItems = $rows[$r]
    for ($c = 0; $c -lt 6; $c++) {
        if ($c -ge $rowItems.Count) { break }
        $st = $rowItems[$c]
        $tx = $gridX + ($c * ($tileW + $tileGap))
        Fill-RoundedRect $g $brTile $tx $ry $tileW $tileH 6
        Draw-RoundedRect $g $penHair $tx $ry $tileW $tileH 6
        $tCol = ToneColor ([string]$st.tone)
        $brVal = New-Object System.Drawing.SolidBrush($tCol)
        $g.DrawString([string]$st.label, $fStatLbl, $brMuted, ($tx + 10), ($ry + 7))
        $g.DrawString([string]$st.value, $fStatVal, $brVal, (New-Object System.Drawing.RectangleF(($tx + 10), ($ry + 23), ($tileW - 16), 26)), $sfEllipsis)
        $brVal.Dispose()
    }
}

# ==============================================================================
# 3. BUILD WALL (构筑墙：道具网格 + ✨首亮徽章 + 饰品与口袋物品)
# ==============================================================================
$by = [int]$data.build_y
$bh = [int]$data.build_h
Fill-RoundedRect $g $brPanel $MX $by $CW $bh 10
Draw-RoundedRect $g $penBorder $MX $by $CW $bh 10

$buildTitle = "构筑墙  //  收集道具 $($data.total_items_count) 件"
if ([int]$data.first_time_count -gt 0) {
    $buildTitle += "  ·  ★ 首亮 $($data.first_time_count) 件"
}
$g.DrawString($buildTitle, $fSection, $brText, ($MX + 18), ($by + 13))
$g.DrawLine($penHair, $MX, ($by + 44), ($MX + $CW), ($by + 44))

$itemsArr = @($data.items)
$itemStartX = $MX + 16
$itemStartY = $by + 52
$itemCols = 12
$itemGapX = 8
$itemGapY = 8
$itemCellW = [int][Math]::Floor(($CW - 32 - ($itemGapX * ($itemCols - 1))) / $itemCols)
$itemCellH = 88

if ($itemsArr.Count -eq 0) {
    $g.DrawString('本局尚未记录到被动/主动道具。', $fSubtitle, $brMuted, $itemStartX, ($itemStartY + 14))
    $afterItemsY = $itemStartY + 54
} else {
    for ($i = 0; $i -lt $itemsArr.Count; $i++) {
        $it = $itemsArr[$i]
        $col = $i % $itemCols
        $row = [int][Math]::Floor($i / $itemCols)
        $ix = $itemStartX + ($col * ($itemCellW + $itemGapX))
        $iy = $itemStartY + ($row * ($itemCellH + $itemGapY))

        if ($it.first_time) {
            Fill-RoundedRect $g $brGoldSft $ix $iy $itemCellW $itemCellH 6
            Draw-RoundedRect $g $penGold $ix $iy $itemCellW $itemCellH 6
        } else {
            Fill-RoundedRect $g $brTile $ix $iy $itemCellW $itemCellH 6
            Draw-RoundedRect $g $penHair $ix $iy $itemCellW $itemCellH 6
        }

        $iconSize = 44
        $iconX = $ix + [int][Math]::Floor(($itemCellW - $iconSize) / 2)
        $iconY = $iy + 12
        $okIcon = Draw-PixelIcon $g ([string]$it.icon_path) $iconX $iconY $iconSize
        if (-not $okIcon) {
            $g.DrawString("#$($it.id)", $fTblMono, $brMuted, (New-Object System.Drawing.RectangleF($ix, $iconY, $itemCellW, $iconSize)), $sfCenter)
        }

        # Q4 / Q3 右上角小圆点
        if ([int]$it.quality -ge 3) {
            $qCol = if ([int]$it.quality -eq 4) { $goldCol } else { HexCol '9B6CF2' }
            $brQ = New-Object System.Drawing.SolidBrush($qCol)
            $g.FillEllipse($brQ, ($ix + $itemCellW - 12), ($iy + 6), 6, 6)
            $brQ.Dispose()
        }

        # 首亮金色星标徽章
        if ($it.first_time) {
            Fill-RoundedRect $g $brGold ($ix + 4) ($iy + 4) 40 15 4
            $g.DrawString('★首亮', $fStar, $brBadgeFg, (New-Object System.Drawing.RectangleF(($ix + 4), ($iy + 4), 40, 15)), $sfCenter)
        }

        $g.DrawString([string]$it.name, $fItemName, $brText, (New-Object System.Drawing.RectangleF(($ix + 3), ($iy + 62), ($itemCellW - 6), 22)), $sfCenter)
    }
    $totalRows = [int][Math]::Ceiling($itemsArr.Count / [double]$itemCols)
    $afterItemsY = [int]($itemStartY + ($totalRows * $itemCellH) + (($totalRows - 1) * $itemGapY))
}

$trinketsArr = @($data.trinkets)
$pocketsArr  = @($data.pockets)
if ($trinketsArr.Count -gt 0 -or $pocketsArr.Count -gt 0) {
    $accY = $afterItemsY + 12
    $g.DrawLine($penHair, ($MX + 16), $accY, ($MX + $CW - 16), $accY)
    $accX = $MX + 16
    $chipY = $accY + 10

    if ($trinketsArr.Count -gt 0) {
        $g.DrawString('饰品', $fStatLbl, $brMuted, $accX, ($chipY + 8))
        $accX += 42
        foreach ($tk in $trinketsArr) {
            $tName = [string]$tk.name
            $tw = [Math]::Min(180, [Math]::Ceiling($g.MeasureString($tName, $fTiny).Width) + 42)
            if (($accX + $tw) -gt ($MX + $CW - 16)) { break }
            Fill-RoundedRect $g $brTile $accX $chipY $tw 30 6
            Draw-RoundedRect $g $penHair $accX $chipY $tw 30 6
            $okTk = Draw-PixelIcon $g ([string]$tk.icon_path) ($accX + 6) ($chipY + 3) 24
            $txtOffset = if ($okTk) { 34 } else { 10 }
            $g.DrawString($tName, $fTiny, $brText, (New-Object System.Drawing.RectangleF(($accX + $txtOffset), $chipY, ($tw - $txtOffset - 6), 30)), $sfEllipsis)
            $accX += ($tw + 8)
        }
        $accX += 10
    }

    if ($pocketsArr.Count -gt 0) {
        if (($accX + 50) -lt ($MX + $CW - 16)) {
            $g.DrawString('口袋', $fStatLbl, $brMuted, $accX, ($chipY + 8))
            $accX += 42
            foreach ($pk in $pocketsArr) {
                $pStr = [string]$pk
                $pw = [Math]::Min(160, [Math]::Ceiling($g.MeasureString($pStr, $fTiny).Width) + 22)
                if (($accX + $pw) -gt ($MX + $CW - 16)) { break }
                Fill-RoundedRect $g $brTile $accX $chipY $pw 30 6
                Draw-RoundedRect $g $penHair $accX $chipY $pw 30 6
                $g.DrawString($pStr, $fTiny, $brText, (New-Object System.Drawing.RectangleF(($accX + 8), $chipY, ($pw - 16), 30)), $sfEllipsis)
                $accX += ($pw + 8)
            }
        }
    }
}

# ==============================================================================
# 4. FLOOR & BOSS TIMELINE TABLE (楼层与首领时间轴)
# ==============================================================================
$ty = [int]$data.timeline_y
$th = [int]$data.timeline_h
Fill-RoundedRect $g $brPanel $MX $ty $CW $th 10
Draw-RoundedRect $g $penBorder $MX $ty $CW $th 10

$floorsArr = @($data.floors)
$g.DrawString("楼层推进与首领时间轴  //  FLOOR TIMELINE ($($floorsArr.Count) 层)", $fSection, $brText, ($MX + 18), ($ty + 13))
$g.DrawLine($penHair, $MX, ($ty + 44), ($MX + $CW), ($ty + 44))

# 表头行
$hdrY = $ty + 45
$g.FillRectangle($brTile, ($MX + 1), $hdrY, ($CW - 2), 34)
$g.DrawLine($penHair, $MX, ($hdrY + 34), ($MX + $CW), ($hdrY + 34))

$cFloorX = $MX + 18;  $cFloorW = 280
$cTimeX  = $MX + 306; $cTimeW  = 110
$cCurseX = $MX + 424; $cCurseW = 210
$cBossX  = $MX + 644; $cBossW  = $CW - 660

$g.DrawString('楼层 STAGE', $fTblHdr, $brMuted, $cFloorX, ($hdrY + 8))
$g.DrawString('入层时间', $fTblHdr, $brMuted, $cTimeX, ($hdrY + 8))
$g.DrawString('诅咒 CURSE', $fTblHdr, $brMuted, $cCurseX, ($hdrY + 8))
$g.DrawString('击败首领与时间戳 BOSS KILLS', $fTblHdr, $brMuted, $cBossX, ($hdrY + 8))

$rowY = $hdrY + 35
$rowH = 42

if ($floorsArr.Count -eq 0) {
    $g.DrawString('本局暂无楼层推进记录。', $fTblCell, $brMuted, $cFloorX, ($rowY + 11))
} else {
    for ($fi = 0; $fi -lt $floorsArr.Count; $fi++) {
        $fl = $floorsArr[$fi]
        if (($fi % 2) -eq 1) {
            $g.FillRectangle($brStripe, ($MX + 1), $rowY, ($CW - 2), $rowH)
        }
        $g.DrawLine($penHair, $MX, ($rowY + $rowH), ($MX + $CW), ($rowY + $rowH))

        # 序号 + 楼层名
        $idxTxt = ("{0:D2}" -f ($fi + 1))
        $g.DrawString($idxTxt, $fTblMono, $brMuted, $cFloorX, ($rowY + 12))
        $g.DrawString([string]$fl.floor_name, $fTblCell, $brText, (New-Object System.Drawing.RectangleF(($cFloorX + 30), $rowY, ($cFloorW - 34), $rowH)), $sfEllipsis)
        $g.DrawString([string]$fl.entered_at, $fTblMono, $brSub, (New-Object System.Drawing.RectangleF($cTimeX, $rowY, $cTimeW, $rowH)), $sfEllipsis)

        $curseStr = [string]$fl.curse
        if ($curseStr -and $curseStr -ne '无') {
            $brCurseBg = New-Object System.Drawing.SolidBrush((HexCol 'B83333' 26))
            $brCurseFg = New-Object System.Drawing.SolidBrush($colDanger)
            $cw = [Math]::Min($cCurseW - 10, [Math]::Ceiling($g.MeasureString($curseStr, $fTiny).Width) + 18)
            Fill-RoundedRect $g $brCurseBg $cCurseX ($rowY + 9) $cw 24 5
            $g.DrawString($curseStr, $fTiny, $brCurseFg, (New-Object System.Drawing.RectangleF(($cCurseX + 8), ($rowY + 9), ($cw - 14), 24)), $sfEllipsis)
            $brCurseBg.Dispose(); $brCurseFg.Dispose()
        } else {
            $g.DrawString('—', $fTblCell, $brMuted, $cCurseX, ($rowY + 11))
        }

        $bossesArr = @($fl.bosses)
        if ($bossesArr.Count -eq 0) {
            $g.DrawString('—', $fTblCell, $brMuted, $cBossX, ($rowY + 11))
        } else {
            $bx = $cBossX
            foreach ($bs in $bossesArr) {
                $bLabel = if ([string]::IsNullOrWhiteSpace([string]$bs.time)) { [string]$bs.name } else { "$($bs.name) [$($bs.time)]" }
                $hasIcon = -not [string]::IsNullOrWhiteSpace([string]$bs.icon_path) -and (Test-Path -LiteralPath ([string]$bs.icon_path))
                $padL = if ($hasIcon) { 30 } else { 10 }
                $bw = [Math]::Min(260, [Math]::Ceiling($g.MeasureString($bLabel, $fTiny).Width) + $padL + 12)
                if (($bx + $bw) -gt ($MX + $CW - 14)) { break }
                Fill-RoundedRect $g $brTile $bx ($rowY + 7) $bw 28 5
                Draw-RoundedRect $g $penHair $bx ($rowY + 7) $bw 28 5
                if ($hasIcon) {
                    $null = Draw-PixelIcon $g ([string]$bs.icon_path) ($bx + 5) ($rowY + 10) 22
                }
                $g.DrawString($bLabel, $fTiny, $brText, (New-Object System.Drawing.RectangleF(($bx + $padL), ($rowY + 7), ($bw - $padL - 6), 28)), $sfEllipsis)
                $bx += ($bw + 8)
            }
        }

        $rowY += $rowH
    }
}

# ==============================================================================
# 5. FOOTER
# ==============================================================================
$fy = $H - 40
$g.DrawString([string]$data.footer_left, $fTiny, $brMuted, $MX, $fy)
$g.DrawString('ISAACATLAS v0.4.0  ·  RUN SUMMARY CARD  ·  LOCAL RENDER', $fTinyMono, $brMuted, ($MX + $CW - 408), ($fy + 1))

$bmp.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)

$g.Dispose(); $bmp.Dispose()
$fCharTitle.Dispose(); $fSubtitle.Dispose(); $fSection.Dispose(); $fBadge.Dispose()
$fMetaLbl.Dispose(); $fMetaVal.Dispose(); $fStatLbl.Dispose(); $fStatVal.Dispose()
$fItemName.Dispose(); $fStar.Dispose(); $fTblHdr.Dispose(); $fTblCell.Dispose()
$fTblMono.Dispose(); $fTiny.Dispose(); $fTinyMono.Dispose()
$brText.Dispose(); $brSub.Dispose(); $brMuted.Dispose(); $brPanel.Dispose()
$brTile.Dispose(); $brStripe.Dispose(); $brAcc.Dispose(); $brGold.Dispose()
$brGoldSft.Dispose(); $brBadgeFg.Dispose()
$penBorder.Dispose(); $penHair.Dispose(); $penGold.Dispose()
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
    fn dynamic_height_respects_minimum_and_expands_for_long_runs() {
        let short_run = RunSummaryCardInput::default();
        assert_eq!(estimate_run_summary_card_height(&short_run), 860);

        let mut big_run = RunSummaryCardInput {
            outcome: RunSummaryOutcome::Victory,
            character_name: "堕化以撒".into(),
            seed: "abcd1234".into(),
            difficulty: "困难".into(),
            duration_secs: 2450,
            recorded_at: "2026-12-24 21:30".into(),
            privacy_mask: true,
            ..Default::default()
        };
        for id in 1..=48u32 {
            big_run.items.push(RunSummaryItem {
                id,
                name_zh: format!("道具 {id}"),
                quality: Some((id % 5) as u8),
                icon_path: None,
                first_time_collected: id % 7 == 0,
            });
        }
        for i in 1..=12u32 {
            big_run.floors.push(RunSummaryFloorVisit {
                floor_name_zh: format!("第 {i} 层"),
                entered_at_label: format!("{:02}:00", i * 2),
                curse_zh: if i % 3 == 0 {
                    Some("迷失诅咒".into())
                } else {
                    None
                },
                bosses: vec![RunSummaryBossKill {
                    name_zh: "首领".into(),
                    timestamp_label: format!("{:02}:45", i * 2),
                    icon_path: None,
                }],
            });
        }

        let payload = build_payload(&big_run);
        assert_eq!(payload.width, 1280);
        assert!(payload.height > 1200);
        assert_eq!(payload.seed, "ABCD1234");
        assert!(payload.footer_left.contains("隐私脱敏"));
        assert!(payload.timeline_y > payload.build_y + payload.build_h);
    }

    #[test]
    fn encodes_ps1_with_utf8_bom_prefix() {
        let encoded = encode_ps1_with_utf8_bom("中文测试");
        assert_eq!(&encoded[0..3], &[0xEF, 0xBB, 0xBF]);
        assert_eq!(std::str::from_utf8(&encoded[3..]).unwrap(), "中文测试");
    }
}
