//! 进度卡片 / 本局战报本地 PNG 导出器（默认开启隐私脱敏：裁掉 Steam ID、文件名与本机路径）。
//!
//! 基于 Windows 内置 `.NET System.Drawing`（GDI+ + 原生微软雅黑抗锯齿排版），零额外联网依赖，
//! 同步复用当前房间主题色板与本机已缓存的真实道具/角色/首领图标。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use isaac_atlas_core::{AnalysisReport, MarkCompletion, RunRecapDiff};
use serde::Serialize;

use crate::app_state::AtlasDesktopState;
use crate::style::AppTheme;
use crate::ui::mark_short_zh;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
pub struct RecapCardIconItem {
    pub label: String,
    pub icon_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecapCardPayload {
    pub theme: String,
    pub mode_badge: String,
    pub title: String,
    pub subtitle: String,
    pub captured_label: String,
    pub privacy_masked: bool,
    pub save_label: String,
    pub overall_percent: f32,
    pub ach_unlocked: usize,
    pub ach_total: usize,
    pub items_collected: usize,
    pub items_total: usize,
    pub hard_marks: usize,
    pub hard_marks_total: usize,
    pub challenges_done: usize,
    pub challenges_total: usize,
    pub unlockables_unlocked: usize,
    pub unlockables_total: usize,
    pub shop_donation: u32,
    pub greed_donation: u32,
    pub eden_tokens: u32,
    pub win_streak: i32,
    pub recap_headline: Option<String>,
    pub recap_tags: Vec<String>,
    pub highlight_items: Vec<RecapCardIconItem>,
}

/// 根据当前应用状态组装战绩/进度卡数据（`privacy_mask=true` 时严格移除 Steam ID 与文件路径）。
pub fn build_recap_card_payload(
    state: &AtlasDesktopState,
    report: &AnalysisReport,
    recap: Option<&RunRecapDiff>,
    privacy_mask: bool,
) -> RecapCardPayload {
    let dg = &report.dead_god;
    let st = &report.stats;
    let unl_total = report.unlockables.len();
    let unl_unlocked = report.unlockables.iter().filter(|u| u.unlocked).count();

    let save_label = if privacy_mask {
        "忏悔+ 进度快照 · 已开启隐私脱敏".to_string()
    } else {
        state
            .active_save_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .map(|n| format!("存档：{n} · {}", report.save_source_zh))
            .unwrap_or_else(|| "忏悔+ 本地存档".to_string())
    };

    let mut recap_tags = Vec::new();
    let mut highlight_items = Vec::new();

    let (mode_badge, title, subtitle, captured_label, recap_headline) = match recap {
        Some(r) if !r.is_empty() => {
            for (_, ch_name, mk, status) in r.new_marks.iter().take(6) {
                let suffix = if *status == MarkCompletion::Hard {
                    " (红标)"
                } else {
                    ""
                };
                recap_tags.push(format!("{ch_name} · {}{suffix}", mark_short_zh(*mk)));
            }
            for (_, name) in r.new_challenges.iter().take(4) {
                recap_tags.push(format!("挑战 {name}"));
            }
            for (_, name) in r.new_achievements.iter().take(6) {
                recap_tags.push(format!("成就：{name}"));
            }
            if r.shop_donation_delta != 0 {
                recap_tags.push(format!("商店捐款 {:+}", r.shop_donation_delta));
            }
            if r.greed_donation_delta != 0 {
                recap_tags.push(format!("贪婪捐款 {:+}", r.greed_donation_delta));
            }
            for &(iid, ref name, _) in r.new_collected_items.iter().take(8) {
                highlight_items.push(RecapCardIconItem {
                    label: name.clone(),
                    icon_path: state
                        .icon_path_for(iid)
                        .map(|p| p.to_string_lossy().to_string()),
                });
            }
            (
                "本局收获战报".to_string(),
                "以撒的结合：忏悔+ · 本局战绩卡".to_string(),
                r.headline_zh(),
                r.captured_label.clone(),
                Some(r.headline_zh()),
            )
        }
        _ => {
            // 总进度名片卡：展示若干已收集的 Q4 代表道具图标
            for it in report
                .items
                .iter()
                .filter(|i| i.collected && i.quality == Some(4))
                .take(8)
            {
                highlight_items.push(RecapCardIconItem {
                    label: it.name_zh.clone(),
                    icon_path: state
                        .icon_path_for(it.id)
                        .map(|p| p.to_string_lossy().to_string()),
                });
            }
            let q4_locked = report
                .quality_stats
                .get(&4)
                .map(|b| b.locked)
                .unwrap_or(0);
            let q3_locked = report
                .quality_stats
                .get(&3)
                .map(|b| b.locked)
                .unwrap_or(0);
            recap_tags.push(format!("Q4 未解锁：{q4_locked} 件"));
            recap_tags.push(format!("Q3 未解锁：{q3_locked} 件"));
            recap_tags.push(format!("饰品/卡牌/胶囊等解锁：{unl_unlocked}/{unl_total}"));
            recap_tags.push(format!("当前连胜：{}", st.win_streak));
            (
                "死神总进度名片".to_string(),
                "以撒的结合：忏悔+ · 进度战绩卡".to_string(),
                format!("死神总进度 {:.1}% · 成就 {}/{} · 图鉴 {}/{}", dg.overall_percent, dg.achievements_unlocked, dg.achievements_total, dg.items_collected, dg.items_total),
                state
                    .timeline
                    .first()
                    .map(|t| t.timestamp_label.clone())
                    .unwrap_or_else(|| "本地实时快照".into()),
                None,
            )
        }
    };

    RecapCardPayload {
        theme: match state.theme {
            AppTheme::Parchment => "parchment".into(),
            AppTheme::AngelRoom => "angel_room".into(),
            AppTheme::DevilRoom | AppTheme::VektorObsidian => "devil_room".into(),
        },
        mode_badge,
        title,
        subtitle,
        captured_label,
        privacy_masked: privacy_mask,
        save_label,
        overall_percent: dg.overall_percent,
        ach_unlocked: dg.achievements_unlocked,
        ach_total: dg.achievements_total,
        items_collected: dg.items_collected,
        items_total: dg.items_total,
        hard_marks: dg.hard_marks,
        hard_marks_total: dg.hard_marks_total,
        challenges_done: dg.challenges_completed,
        challenges_total: dg.challenges_total,
        unlockables_unlocked: unl_unlocked,
        unlockables_total: unl_total,
        shop_donation: st.shop_donation_coins,
        greed_donation: st.greed_donation_coins,
        eden_tokens: st.eden_tokens,
        win_streak: st.win_streak,
        recap_headline,
        recap_tags,
        highlight_items,
    }
}

/// 在本地渲染并导出 PNG 战绩卡（支持 3 套房间主题配色与清晰微软雅黑排版）。
pub fn render_recap_card_png(payload: &RecapCardPayload, out_path: &Path) -> Result<PathBuf, String> {
    #[cfg(not(windows))]
    {
        let _ = (payload, out_path);
        return Err("PNG 战绩卡导出目前仅支持 Windows。".into());
    }

    #[cfg(windows)]
    {
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建目标目录失败：{e}"))?;
        }

        let tmp_dir = std::env::temp_dir().join("isaac_atlas_recap_export");
        fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建临时导出目录失败：{e}"))?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let json_path = tmp_dir.join(format!("payload_{stamp}.json"));
        let ps_path = tmp_dir.join(format!("render_{stamp}.ps1"));

        let json_body = serde_json::to_string_pretty(payload)
            .map_err(|e| format!("序列化战绩卡数据失败：{e}"))?;
        fs::write(&json_path, json_body.as_bytes())
            .map_err(|e| format!("写入临时战绩卡数据失败：{e}"))?;

        let ps_script = r#"
param([string]$JsonPath, [string]$OutPath)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$data = [System.IO.File]::ReadAllText($JsonPath, [System.Text.Encoding]::UTF8) | ConvertFrom-Json

$W = 1080
$H = 680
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
    $d = $r * 2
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

switch ($data.theme) {
    'angel_room' {
        $bgTop = HexCol 'DDE6EE'; $bgBot = HexCol 'DDE6EE'
        $cardBg = HexCol 'F2F7FB'; $cardAlt = HexCol 'D7E3EE'
        $borderCol = HexCol 'A9C0D4'; $accentCol = HexCol '1E4E70'; $goldCol = HexCol 'C69224'
        $textCol = HexCol '142534'; $subCol = HexCol '33526A'; $mutedCol = HexCol '567187'
        $barSuccess = HexCol '247D5B'; $barInfo = HexCol '235D96'; $barDanger = HexCol 'B2383A'; $barWarn = HexCol 'A87312'
        $badgeText = HexCol 'F8FBFE'
    }
    'devil_room' {
        $bgTop = HexCol '130E10'; $bgBot = HexCol '130E10'
        $cardBg = HexCol '1C1418'; $cardAlt = HexCol '261B20'
        $borderCol = HexCol '3F2C33'; $accentCol = HexCol 'D94242'; $goldCol = HexCol 'D99B43'
        $textCol = HexCol 'F3EAE8'; $subCol = HexCol 'C0ACA9'; $mutedCol = HexCol '8D777A'
        $barSuccess = HexCol '44C082'; $barInfo = HexCol '67A4EE'; $barDanger = HexCol 'EE5A5A'; $barWarn = HexCol 'E8AE44'
        $badgeText = HexCol 'FFFDFC'
    }
    'vektor_obsidian' {
        $bgTop = HexCol '0C1016'; $bgBot = HexCol '0C1016'
        $cardBg = HexCol '131A23'; $cardAlt = HexCol '1A2330'
        $borderCol = HexCol '263445'; $accentCol = HexCol '2FA8E8'; $goldCol = HexCol '2AB8A8'
        $textCol = HexCol 'EBF2FA'; $subCol = HexCol '9FB2C5'; $mutedCol = HexCol '6D8196'
        $barSuccess = HexCol '32C991'; $barInfo = HexCol '5DA4F5'; $barDanger = HexCol 'F06A6A'; $barWarn = HexCol 'F0B62B'
        $badgeText = HexCol '07121B'
    }
    default {
        $bgTop = HexCol 'E8E0CE'; $bgBot = HexCol 'E8E0CE'
        $cardBg = HexCol 'F5F0E5'; $cardAlt = HexCol 'DDD3BE'
        $borderCol = HexCol 'C2B69F'; $accentCol = HexCol 'B84F1F'; $goldCol = HexCol 'D5A56E'
        $textCol = HexCol '292722'; $subCol = HexCol '575045'; $mutedCol = HexCol '6E6352'
        $barSuccess = HexCol '34835C'; $barInfo = HexCol '315F91'; $barDanger = HexCol 'B54343'; $barWarn = HexCol 'B27A22'
        $badgeText = HexCol 'FAF6EE'
    }
}

# 背景渐变
$bgBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    (New-Object System.Drawing.Point(0, 0)),
    (New-Object System.Drawing.Point($W, $H)),
    $bgTop, $bgBot
)
$g.FillRectangle($bgBrush, 0, 0, $W, $H)
$bgBrush.Dispose()

# 外框装饰线
$outerPen = New-Object System.Drawing.Pen($borderCol, 2)
Draw-RoundedRect $g $outerPen 18 18 ($W - 36) ($H - 36) 22
$outerPen.Dispose()

$fontFamily = 'Microsoft YaHei UI'
$fTitle = New-Object System.Drawing.Font($fontFamily, 22, [System.Drawing.FontStyle]::Bold)
$fSub   = New-Object System.Drawing.Font($fontFamily, 11.5, [System.Drawing.FontStyle]::Regular)
$fBadge = New-Object System.Drawing.Font($fontFamily, 10, [System.Drawing.FontStyle]::Bold)
$fSec   = New-Object System.Drawing.Font($fontFamily, 12.5, [System.Drawing.FontStyle]::Bold)
$fPct   = New-Object System.Drawing.Font($fontFamily, 30, [System.Drawing.FontStyle]::Bold)
$fStat  = New-Object System.Drawing.Font($fontFamily, 15, [System.Drawing.FontStyle]::Bold)
$fSmall = New-Object System.Drawing.Font($fontFamily, 9.5, [System.Drawing.FontStyle]::Regular)
$fTiny  = New-Object System.Drawing.Font($fontFamily, 8.5, [System.Drawing.FontStyle]::Regular)

$brText  = New-Object System.Drawing.SolidBrush($textCol)
$brSub   = New-Object System.Drawing.SolidBrush($subCol)
$brMuted = New-Object System.Drawing.SolidBrush($mutedCol)
$brCard  = New-Object System.Drawing.SolidBrush($cardBg)
$brAlt   = New-Object System.Drawing.SolidBrush($cardAlt)
$brAcc   = New-Object System.Drawing.SolidBrush($accentCol)
$brBadge = New-Object System.Drawing.SolidBrush($badgeText)
$penCard = New-Object System.Drawing.Pen($borderCol, 1.5)

# 顶部模式胶囊 + 隐私徽章
Fill-RoundedRect $g $brAcc 44 40 132 30 15
$g.DrawString([string]$data.mode_badge, $fBadge, $brBadge, 58, 46)

if ($data.privacy_masked) {
    $privBrush = New-Object System.Drawing.SolidBrush((HexCol '1E8758' 38))
    $privText = New-Object System.Drawing.SolidBrush($barSuccess)
    Fill-RoundedRect $g $privBrush 188 40 162 30 15
    $g.DrawString('隐私脱敏 · 零账号信息', $fSmall, $privText, 200, 46)
    $privBrush.Dispose(); $privText.Dispose()
}

$g.DrawString("IsaacAtlas · " + [string]$data.captured_label, $fSmall, $brMuted, 770, 46)
$g.DrawString([string]$data.title, $fTitle, $brText, 42, 82)
$g.DrawString([string]$data.subtitle, $fSub, $brSub, 44, 124)

# 左侧大卡片：死神四维总进度
Fill-RoundedRect $g $brCard 42 164 500 282 18
Draw-RoundedRect $g $penCard 42 164 500 282 18
$g.DrawString('死神总完成度 (Dead God)', $fSec, $brText, 64, 184)
$pctStr = ("{0:N1}%" -f [double]$data.overall_percent)
$g.DrawString($pctStr, $fPct, $brAcc, 368, 174)

$bars = @(
    @{ Label='全成就解锁'; Cur=[int]$data.ach_unlocked; Tot=[int]$data.ach_total; Col=$barInfo },
    @{ Label='图鉴已收集'; Cur=[int]$data.items_collected; Tot=[int]$data.items_total; Col=$barSuccess },
    @{ Label='全角色困难红标'; Cur=[int]$data.hard_marks; Tot=[int]$data.hard_marks_total; Col=$barDanger },
    @{ Label='45 项挑战完成'; Cur=[int]$data.challenges_done; Tot=[int]$data.challenges_total; Col=$barWarn },
    @{ Label='饰品/胶囊/卡牌等解锁'; Cur=[int]$data.unlockables_unlocked; Tot=[int]$data.unlockables_total; Col=$goldCol }
)
$by = 236
foreach ($b in $bars) {
    $g.DrawString($b.Label, $fSmall, $brSub, 64, $by)
    $valTxt = "$($b.Cur) / $($b.Tot)"
    $g.DrawString($valTxt, $fSmall, $brText, 446, $by)
    Fill-RoundedRect $g $brAlt 64 ($by + 20) 456 10 5
    $ratio = if ($b.Tot -gt 0) { [Math]::Min(1.0, [Math]::Max(0.0, [double]$b.Cur / [double]$b.Tot)) } else { 0.0 }
    $fw = [Math]::Max(8.0, 456.0 * $ratio)
    if ($b.Cur -gt 0) {
        $fb = New-Object System.Drawing.SolidBrush($b.Col)
        Fill-RoundedRect $g $fb 64 ($by + 20) $fw 10 5
        $fb.Dispose()
    }
    $by += 40
}

# 右侧大卡片：核心计数 + 本局/进度亮点标签
Fill-RoundedRect $g $brCard 560 164 478 282 18
Draw-RoundedRect $g $penCard 560 164 478 282 18
$g.DrawString('核心档案与本局亮点', $fSec, $brText, 582, 184)

$kpis = @(
    @{ Name='商店捐款'; Val="$($data.shop_donation)" },
    @{ Name='贪婪捐款'; Val="$($data.greed_donation)" },
    @{ Name='伊甸代币'; Val="$($data.eden_tokens)" },
    @{ Name='当前连胜'; Val="$($data.win_streak)" }
)
for ($i = 0; $i -lt 4; $i++) {
    $kx = 582 + $i * 110
    Fill-RoundedRect $g $brAlt $kx 218 100 66 12
    $g.DrawString($kpis[$i].Name, $fTiny, $brMuted, ($kx + 12), 228)
    $g.DrawString($kpis[$i].Val, $fStat, $brText, ($kx + 12), 248)
}

$ty = 302
$tx = 582
foreach ($tag in $data.recap_tags) {
    $tStr = [string]$tag
    if ($tStr.Length -gt 24) { $tStr = $tStr.Substring(0, 23) + '…' }
    $sz = $g.MeasureString($tStr, $fSmall)
    $pw = [Math]::Min(434, [Math]::Ceiling($sz.Width) + 22)
    if (($tx + $pw) -gt 1020) { $tx = 582; $ty += 34 }
    if ($ty -gt 410) { break }
    Fill-RoundedRect $g $brAlt $tx $ty $pw 26 13
    $g.DrawString($tStr, $fSmall, $brText, ($tx + 10), ($ty + 4))
    $tx += ($pw + 8)
}

# 底部卡片：代表道具 / 本局新收集图鉴图标条
Fill-RoundedRect $g $brCard 42 464 996 152 18
Draw-RoundedRect $g $penCard 42 464 996 152 18
$secBot = if ($data.recap_headline) { '本局新增图鉴收集' } else { '已收集代表高品道具' }
$g.DrawString($secBot, $fSec, $brText, 64, 482)

$ix = 64
$countDrawn = 0
foreach ($hi in $data.highlight_items) {
    if ($countDrawn -ge 8) { break }
    Fill-RoundedRect $g $brAlt $ix 516 112 84 12
    $pStr = [string]$hi.icon_path
    if (-not [string]::IsNullOrWhiteSpace($pStr) -and (Test-Path -LiteralPath $pStr)) {
        try {
            $iconImg = [System.Drawing.Image]::FromFile($pStr)
            $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
            $g.DrawImage($iconImg, ($ix + 34), 524, 44, 44)
            $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $iconImg.Dispose()
        } catch {}
    }
    $lbl = [string]$hi.label
    if ($lbl.Length -gt 7) { $lbl = $lbl.Substring(0, 6) + '…' }
    $g.DrawString($lbl, $fTiny, $brText, ($ix + 10), 574)
    $ix += 120
    $countDrawn++
}
if ($countDrawn -eq 0) {
    $g.DrawString('本次记录暂无新增图鉴道具，继续下一局冲刺死神吧！', $fSmall, $brMuted, 64, 544)
}

# 页脚
$g.DrawString([string]$data.save_label, $fTiny, $brMuted, 44, 632)
$g.DrawString('Generated locally by IsaacAtlas · github.com/94ANTIMe/IssacAtlas', $fTiny, $brMuted, 670, 632)

$bmp.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
$fTitle.Dispose(); $fSub.Dispose(); $fBadge.Dispose(); $fSec.Dispose(); $fPct.Dispose(); $fStat.Dispose(); $fSmall.Dispose(); $fTiny.Dispose()
$brText.Dispose(); $brSub.Dispose(); $brMuted.Dispose(); $brCard.Dispose(); $brAlt.Dispose(); $brAcc.Dispose(); $brBadge.Dispose(); $penCard.Dispose()
"#;

        // Windows PowerShell 5.1 要求含中文的 .ps1 文件必须携带 UTF-8 BOM，否则会按系统 ANSI/GBK 误解析。
        let mut ps_bytes = Vec::with_capacity(3 + ps_script.len());
        ps_bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        ps_bytes.extend_from_slice(ps_script.as_bytes());
        fs::write(&ps_path, &ps_bytes)
            .map_err(|e| format!("写入渲染脚本失败：{e}"))?;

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
            .map_err(|e| format!("无法启动战绩卡 PNG 渲染器：{e}"))?;

        let _ = fs::remove_file(&json_path);
        let _ = fs::remove_file(&ps_path);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                format!("战绩卡渲染失败（退出码 {:?}）", output.status.code())
            } else {
                format!("战绩卡渲染失败：{stderr}")
            });
        }

        if !out_path.is_file() {
            return Err("渲染脚本执行完成但未生成目标 PNG 文件。".into());
        }
        Ok(out_path.to_path_buf())
    }
}
