//! 「对局战史」(Run History & Summary Table) 精密工作台视图（IsaacAtlas v0.4.0）。
//!
//! 视觉遵循 `CzC8bNie` / Vektor Precision Workstation 规范并完整适配三套游戏房间主题
//! （羊皮纸 / 天使房 / 恶魔房）：
//! - 顶部 4 列严格等高 KPI 汇总条（`items_stretch()` + `vektor_top_rim`）；
//! - 主体无死区 Master-Detail 双栏布局：左侧 330px 可筛选滚动战史索引，右侧四段式完整对局总结表
//!   （战报头部 + 自适应结束属性矩阵 + 全道具构筑墙/饰品携带物 + 楼层与首领击杀时间轴表）。

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::input::Input;
use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{
    room_type_name_zh, summarize_run_history, RunBossKill, RunFloorVisit, RunHistorySummary,
    RunItemEntry, RunOutcome, RunPlayerSnapshot, RunRecord, RunStatsSnapshot, RunTrinketEntry,
    UnlockableCategory,
};

use crate::app_state::RunOutcomeFilter;
use crate::motion;
use crate::platform::open_external;
use crate::run_summary_card::format_run_duration;
use crate::style::Palette;
use crate::ui::AtlasApp;

/// 渲染「对局战史」完整主视图（含多局并排对比视图）。
pub fn render_run_history_view(app: &AtlasApp, p: Palette, cx: &mut Context<AtlasApp>) -> Div {
    let filtered_runs = app.state.filtered_run_history();
    let filtered_owned: Vec<RunRecord> = filtered_runs.iter().map(|r| (*r).clone()).collect();
    let summary = summarize_run_history(&filtered_owned);
    let selected_run = app
        .state
        .selected_run_id
        .as_deref()
        .and_then(|id| filtered_runs.iter().find(|r| r.run_id == id).copied())
        .or_else(|| filtered_runs.first().copied());
    let active_run_id = selected_run.map(|r| r.run_id.as_str());
    let compared_runs: Vec<&RunRecord> = app
        .pages
        .compare_runs
        .iter()
        .filter_map(|id| app.state.run_history.iter().find(|r| &r.run_id == id))
        .collect();
    let showing_compare = compared_runs.len() >= 2;

    div()
        .size_full()
        .min_h_0()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(10.))
        // 1. 顶部硬边水平 4 指标带（消除四列圆角卡套路）
        .child(render_kpi_strip(app, &summary, p))
        // 2. 主体 Master-Detail 双栏（支持多局并排对比）
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .gap(px(12.))
                .child(
                    div()
                        .id("history-master")
                        .min_h_0()
                        .w(px(if app.pages.narrow { 236. } else { 334. }))
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .child(render_left_master_panel(
                            app,
                            &filtered_runs,
                            active_run_id,
                            p,
                            cx,
                        )),
                )
                .child(
                    div()
                        .id(SharedString::from(format!(
                            "history-detail-{}-cmp{}",
                            active_run_id.unwrap_or("none"),
                            compared_runs.len()
                        )))
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .overflow_y_scroll()
                        .child(if showing_compare {
                            render_multi_run_compare_panel(app, &compared_runs, p, cx)
                        } else {
                            match selected_run {
                                Some(run) => render_run_detail_panel(app, run, p, cx),
                                None => render_empty_detail_panel(app, p, cx),
                            }
                        }),
                ),
        )
}

// ============================================================================
// 1. 顶部硬边水平 4 指标带（瑞士等宽数字 + 1px 竖线分割）
// ============================================================================

fn render_kpi_strip(app: &AtlasApp, summary: &RunHistorySummary, p: Palette) -> Div {
    use crate::design::{
        editorial::index_number,
        foundation::status_badge,
        tabular_nums,
        tokens::{EditorialTokens, FONT_MONO},
    };
    let et = EditorialTokens::from_palette(p);
    let total_all = app.state.run_history.len();
    let mod_installed = app.state.mod_env.mod_installed;
    let wr_col = if summary.total_runs == 0 {
        p.text_muted
    } else if summary.win_rate >= 50.0 {
        p.success
    } else {
        p.warning
    };

    let cells = [
        (
            "R1",
            "总对局数",
            format!("{}", summary.total_runs),
            format!(
                "{} 胜 / {} 负 / {} 重开（库内 {total_all}）",
                summary.wins, summary.defeats, summary.resets
            ),
            p.text,
        ),
        (
            "R2",
            "综合胜率",
            format!("{:.1}%", summary.win_rate),
            if summary.best_streak > 0 {
                format!("最高连胜 {} 局 · 胜场 {}", summary.best_streak, summary.wins)
            } else {
                format!("当前筛选胜场 {}", summary.wins)
            },
            wr_col,
        ),
        (
            "R3",
            "平均耗时",
            format_run_duration(summary.avg_duration_secs as u64),
            if app.state.run_hide_short_resets {
                "已过滤 <2 分钟短时重开".into()
            } else {
                "包含全部短时重开对局".into()
            },
            p.info,
        ),
        (
            "R4",
            "累计图鉴首亮",
            format!("{} 件", summary.total_first_time_items),
            if mod_installed {
                "HUD Mod 自动收录战史".into()
            } else {
                "可在 08 设置安装 HUD Mod".into()
            },
            et.accent_primary,
        ),
    ];

    // 开放式无框水平 4 指标带（直接浮于连续画布之上，靠字号层级与间距分组）
    let mut strip = div()
        .w_full()
        .flex_shrink_0()
        .px(px(6.))
        .py(px(6.))
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(22.));

    for (i, (code, label_text, val, sub, val_col)) in cells.into_iter().enumerate() {
        strip = strip.child(
            div()
                .flex_1()
                .min_w(px(if app.pages.narrow { 130. } else { 180. }))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(5.))
                                .child(index_number(p, code, false))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text_secondary)
                                        .child(label_text),
                                ),
                        )
                        .when(i == 0 && !app.pages.compare_runs.is_empty(), |el| {
                            el.child(status_badge(
                                format!("对比中 {}", app.pages.compare_runs.len()),
                                et.accent_primary,
                                p.accent_soft,
                                et.accent_primary,
                            ))
                        }),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .font_features(tabular_nums())
                        .text_size(px(if app.pages.narrow { 22. } else { 28. }))
                        .font_weight(FontWeight::BOLD)
                        .text_color(val_col)
                        .child(val),
                )
                .when(!app.pages.narrow, |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .truncate()
                            .child(sub),
                    )
                }),
        );
    }
    strip
}

/// 多局并排对比视图（共享左侧属性标签列，消除重复矩形，仅强化有意义的数据差异）。
fn render_multi_run_compare_panel(
    app: &AtlasApp,
    runs: &[&RunRecord],
    p: Palette,
    cx: &mut Context<AtlasApp>,
) -> Div {
    use crate::design::{
        editorial::{index_number, section_marker},
        foundation::status_badge,
        tabular_nums,
        tokens::{space, EditorialTokens, FONT_MONO},
    };
    let et = EditorialTokens::from_palette(p);

    // 计算每项可比指标的最大/最小值，识别真实差异（全等则安静呈现，有差异则突出领先值与差额）
    let stat_specs: Vec<(&str, &str, Vec<f64>, Vec<String>, bool)> = vec![
        (
            "伤害",
            "DMG",
            runs.iter().map(|r| r.stats.damage as f64).collect(),
            runs.iter().map(|r| format!("{:.2}", r.stats.damage)).collect(),
            true,
        ),
        (
            "射速",
            "TEARS",
            runs.iter().map(|r| r.stats.tears as f64).collect(),
            runs.iter().map(|r| format!("{:.2}/s", r.stats.tears)).collect(),
            true,
        ),
        (
            "移速",
            "SPD",
            runs.iter().map(|r| r.stats.speed as f64).collect(),
            runs.iter().map(|r| format!("{:.2}", r.stats.speed)).collect(),
            true,
        ),
        (
            "射程",
            "RNG",
            runs.iter().map(|r| r.stats.range as f64).collect(),
            runs.iter().map(|r| format!("{:.2}", r.stats.range)).collect(),
            true,
        ),
        (
            "弹速",
            "SHOT",
            runs.iter().map(|r| r.stats.shot_speed as f64).collect(),
            runs.iter().map(|r| format!("{:.2}", r.stats.shot_speed)).collect(),
            true,
        ),
        (
            "幸运",
            "LUCK",
            runs.iter().map(|r| r.stats.luck as f64).collect(),
            runs.iter().map(|r| format!("{:+.2}", r.stats.luck)).collect(),
            true,
        ),
        (
            "耗时",
            "DUR",
            runs.iter().map(|r| r.duration_secs as f64).collect(),
            runs.iter()
                .map(|r| format_run_duration(r.duration_secs as u64))
                .collect(),
            false, // 耗时越短越快
        ),
        (
            "楼层",
            "FLR",
            runs.iter().map(|r| r.floors.len() as f64).collect(),
            runs.iter().map(|r| format!("{} 层", r.floors.len())).collect(),
            true,
        ),
        (
            "道具数",
            "ITEMS",
            runs.iter().map(|r| r.items.len() as f64).collect(),
            runs.iter().map(|r| format!("{} 件", r.items.len())).collect(),
            true,
        ),
    ];

    // 顶部列头：左侧留白对应共享标签列，右侧为各局角色无框头图
    let mut header_row = div()
        .w_full()
        .pb(px(12.))
        .border_b_1()
        .border_color(p.hairline)
        .flex()
        .flex_row()
        .items_end()
        .gap(space::S3)
        .child(
            div()
                .w(px(112.))
                .flex_shrink_0()
                .font_family(FONT_MONO)
                .text_size(px(10.5))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text_muted)
                .child("共享指标 // METRIC"),
        );

    for (idx, r) in runs.iter().enumerate() {
        let rid = r.run_id.clone();
        let (out_code, out_fg, out_bg, out_bd) = outcome_pill_style(&r.outcome, p);
        header_row = header_row.child(
            div()
                .flex_1()
                .min_w(px(150.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(index_number(p, format!("RUN {}", idx + 1), true))
                        .child(status_badge(out_code, out_fg, out_bg, out_bd))
                        .child(
                            div()
                                .id(SharedString::from(format!("rh-cmp-rm-{idx}")))
                                .cursor_pointer()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded(px(6.))
                                .bg(p.card_alt)
                                .text_xs()
                                .text_color(p.text_secondary)
                                .hover(move |s| s.bg(p.danger_soft).text_color(p.danger))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.pages.compare_runs.retain(|x| x != &rid);
                                    cx.notify();
                                }))
                                .child("移除"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .when_some(app.state.char_image(r.character_id as u32), |el, im| {
                            el.child(img(im).size(px(40.)).object_fit(ObjectFit::Contain))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text)
                                        .truncate()
                                        .child(r.character_name_zh.clone()),
                                )
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(r.seed.to_ascii_uppercase()),
                                ),
                        ),
                ),
        );
    }

    // 共享标签行的开放式对比矩阵（每行左侧一份标签，右侧多局对齐，仅对真实差异高亮）
    let mut matrix = div().w_full().flex().flex_col();
    for (row_idx, (zh, code, vals, formatted, higher_is_better)) in stat_specs.into_iter().enumerate() {
        let min_v = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let spread = max_v - min_v;
        let has_diff = spread > 0.05;
        let best_v = if higher_is_better { max_v } else { min_v };

        let mut row_el = div()
            .w_full()
            .py(px(8.))
            .when(row_idx > 0, |el| el.border_t_1().border_color(p.hairline))
            .flex()
            .flex_row()
            .items_center()
            .gap(space::S3)
            .child(
                div()
                    .w(px(112.))
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text_secondary)
                            .child(zh),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(10.))
                            .text_color(p.text_muted)
                            .child(code),
                    ),
            );

        for (v, text) in vals.into_iter().zip(formatted.into_iter()) {
            let is_best = has_diff && (v - best_v).abs() < 0.01;
            let delta_hint = if is_best && code != "DUR" {
                if matches!(code, "FLR" | "ITEMS") {
                    Some(format!("+{}", spread.round() as i64))
                } else {
                    Some(format!("+{spread:.2}"))
                }
            } else if is_best && code == "DUR" {
                Some("最快".to_string())
            } else {
                None
            };

            row_el = row_el.child(
                div()
                    .flex_1()
                    .min_w(px(150.))
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(10.))
                    .bg(if is_best {
                        p.success_soft
                    } else {
                        rgba(0x00000000)
                    })
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_features(tabular_nums())
                            .text_sm()
                            .font_weight(if is_best {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_best {
                                p.success
                            } else if has_diff {
                                p.text
                            } else {
                                p.text_muted
                            })
                            .child(text),
                    )
                    .when_some(delta_hint, |el, dh| {
                        el.child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.success)
                                .child(dh),
                        )
                    }),
            );
        }
        matrix = matrix.child(row_el);
    }

    // 底部核心构筑行（共享左侧标签，无框像素道具墙）
    let mut build_row = div()
        .w_full()
        .pt(px(12.))
        .border_t_1()
        .border_color(p.hairline)
        .flex()
        .flex_row()
        .items_start()
        .gap(space::S3)
        .child(
            div()
                .w(px(112.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_secondary)
                        .child("核心构筑"),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(10.))
                        .text_color(p.text_muted)
                        .child("BUILD"),
                ),
        );

    for r in runs {
        let mut item_strip = div().flex_1().min_w(px(150.)).flex().flex_row().flex_wrap().gap(px(5.));
        for it in r.items.iter().take(20) {
            if let Some(im) = app.state.item_image(it.id) {
                item_strip = item_strip.child(
                    img(im)
                        .size(px(28.))
                        .object_fit(ObjectFit::Contain),
                );
            }
        }
        build_row = build_row.child(item_strip);
    }

    div()
        .w_full()
        .p(space::S5)
        .rounded(px(20.))
        .bg(p.card)
        .flex()
        .flex_col()
        .gap(space::S3)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(space::S2)
                .child(section_marker(
                    p,
                    "CMP",
                    format!("多局差异对照 ({}/3 局)", runs.len()),
                    Some("共享指标标签 · 仅突出组内领先与真实差值".into()),
                ))
                .child(
                    div()
                        .id("rh-cmp-exit")
                        .cursor_pointer()
                        .px(px(12.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(et.accent_primary)
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.on_accent)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pages.compare_runs.clear();
                            cx.notify();
                        }))
                        .child("退出对比 · 返回单局战报"),
                ),
        )
        .child(header_row)
        .child(matrix)
        .child(build_row)
}

// ============================================================================
// 2. 左侧 330px 战史索引与筛选列表（vektor_top_rim + 独立滚动区）
// ============================================================================

fn render_left_master_panel(
    app: &AtlasApp,
    filtered_runs: &[&RunRecord],
    active_run_id: Option<&str>,
    p: Palette,
    cx: &mut Context<AtlasApp>,
) -> Div {
    let outcome_options = [
        RunOutcomeFilter::All,
        RunOutcomeFilter::Victory,
        RunOutcomeFilter::Defeat,
        RunOutcomeFilter::Reset,
    ];

    // 从现有战史中提取出现频次最高的角色作为快捷筛选芯片
    let mut char_counts: HashMap<u8, (String, usize)> = HashMap::new();
    for run in &app.state.run_history {
        let entry = char_counts
            .entry(run.character_id)
            .or_insert_with(|| (run.character_name_zh.clone(), 0));
        entry.1 += 1;
    }
    let mut char_chips: Vec<(u8, String, usize)> = char_counts
        .into_iter()
        .map(|(cid, (name, cnt))| (cid, name, cnt))
        .collect();
    char_chips.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    char_chips.truncate(8);

    let search_query = app.state.run_search_query.trim().to_string();
    let hide_short = app.state.run_hide_short_resets;
    let total_all = app.state.run_history.len();

    div()
        .w_full()
        .flex_shrink_0()
        .relative()
        .rounded(px(18.))
        .bg(p.card)
        .p(px(14.))
        .flex()
        .flex_col()
        .gap(px(10.))
        // 标题与命中计数
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child("对局索引"),
                )
                .child(motion::vektor_status_pill(
                    format!("{} / {} 局", filtered_runs.len(), total_all),
                    p.text_secondary,
                    p.card_alt,
                    p.border,
                )),
        )
        // 实时关键词检索框（种子 / 角色 / 道具 / 楼层 / Boss）
        .child(
            div()
                .w_full()
                .rounded(px(8.))
                .bg(p.input_bg)
                .border_1()
                .border_color(p.border)
                .child(Input::new(&app.run_search_input).cleanable(true)),
        )
        // 结局筛选胶囊条
        .child(div().flex().flex_row().flex_wrap().gap(px(5.)).children(
            outcome_options.into_iter().enumerate().map(|(idx, f)| {
                let selected = app.state.run_filter_outcome == f;
                div()
                    .id(SharedString::from(format!("rh-filter-out-{idx}")))
                    .cursor_pointer()
                    .px(px(9.))
                    .py(px(4.))
                    .rounded(px(8.))
                    .bg(if selected { p.accent } else { p.card_alt })
                    .border_1()
                    .border_color(if selected { p.accent } else { p.border })
                    .text_xs()
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if selected {
                        p.on_accent
                    } else {
                        p.text_secondary
                    })
                    .hover(|s| if selected { s } else { s.bg(p.card_hover) })
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.state.run_filter_outcome = f;
                        cx.notify();
                    }))
                    .child(f.label_zh())
            }),
        ))
        // 短时重开开关 + 当前关键词过滤徽章
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .id("rh-toggle-hide-short")
                        .cursor_pointer()
                        .px(px(9.))
                        .py(px(4.))
                        .rounded(px(8.))
                        .bg(if hide_short {
                            p.accent_soft
                        } else {
                            p.card_alt
                        })
                        .border_1()
                        .border_color(if hide_short { p.accent } else { p.border })
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if hide_short {
                            p.accent
                        } else {
                            p.text_secondary
                        })
                        .hover(|s| s.bg(p.card_hover))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.state.run_hide_short_resets = !this.state.run_hide_short_resets;
                            cx.notify();
                        }))
                        .child(if hide_short {
                            "✓ 隐藏 <2分钟重开"
                        } else {
                            "隐藏 <2分钟重开"
                        }),
                )
                .when(!search_query.is_empty(), |row| {
                    row.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.))
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(8.))
                            .bg(p.info_soft)
                            .border_1()
                            .border_color(p.info)
                            .child(
                                div()
                                    .max_w(px(110.))
                                    .text_xs()
                                    .text_color(p.info)
                                    .truncate()
                                    .child(format!("筛选: {search_query}")),
                            )
                            .child(
                                div()
                                    .id("rh-clear-search-query")
                                    .cursor_pointer()
                                    .px(px(3.))
                                    .rounded(px(4.))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.info)
                                    .hover(|s| s.bg(p.card))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.run_search_query.clear();
                                        cx.notify();
                                    }))
                                    .child("✕"),
                            ),
                    )
                }),
        )
        // 快捷角色筛选芯片（从已有战史动态提取）
        .when(!char_chips.is_empty(), |col| {
            col.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        div()
                            .id("rh-char-chip-all")
                            .cursor_pointer()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(2.))
                            .bg(if app.state.run_filter_char.is_none() {
                                p.card_selected
                            } else {
                                p.card_alt
                            })
                            .border_1()
                            .border_color(if app.state.run_filter_char.is_none() {
                                p.accent
                            } else {
                                p.border
                            })
                            .text_size(px(11.))
                            .font_weight(if app.state.run_filter_char.is_none() {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if app.state.run_filter_char.is_none() {
                                p.accent
                            } else {
                                p.text_muted
                            })
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.run_filter_char = None;
                                cx.notify();
                            }))
                            .child("全部角色"),
                    )
                    .children(char_chips.into_iter().map(|(cid, name, cnt)| {
                        let is_sel = app.state.run_filter_char == Some(cid);
                        let char_img = app.state.char_image(cid as u32);
                        div()
                            .id(SharedString::from(format!("rh-char-chip-{cid}")))
                            .cursor_pointer()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(2.))
                            .bg(if is_sel { p.card_selected } else { p.card_alt })
                            .border_1()
                            .border_color(if is_sel { p.accent } else { p.border })
                            .hover(|s| s.bg(p.card_hover))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                this.state.run_filter_char =
                                    if this.state.run_filter_char == Some(cid) {
                                        None
                                    } else {
                                        Some(cid)
                                    };
                                cx.notify();
                            }))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.))
                            .when_some(char_img, |r, icon| {
                                r.child(
                                    img(icon)
                                        .w(px(16.))
                                        .h(px(16.))
                                        .flex_shrink_0()
                                        .object_fit(ObjectFit::Contain),
                                )
                            })
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(if is_sel {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if is_sel { p.accent } else { p.text_secondary })
                                    .child(format!("{name} {cnt}")),
                            )
                    })),
            )
        })
        // 细分割线
        .child(div().w_full().h(px(1.)).bg(p.border))
        // 可滚动对局列表（max_h 580px）
        .child(
            div()
                .id("run-history-list-scroll")
                .w_full()
                .max_h(px(580.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(6.))
                .when(filtered_runs.is_empty(), |list| {
                    list.child(
                        div()
                            .w_full()
                            .p(px(18.))
                            .rounded(px(2.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_secondary)
                                    .child(if total_all == 0 {
                                        "暂无已收录的对局战史"
                                    } else {
                                        "当前筛选条件下无匹配对局"
                                    }),
                            )
                            .when(total_all > 0, |empty_box| {
                                empty_box.child(
                                    div()
                                        .id("rh-left-reset-filters")
                                        .cursor_pointer()
                                        .px(px(10.))
                                        .py(px(4.))
                                        .rounded(px(8.))
                                        .bg(p.card)
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .text_xs()
                                        .text_color(p.accent)
                                        .hover(|s| s.bg(p.card_hover))
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.state.run_filter_outcome = RunOutcomeFilter::All;
                                            this.state.run_filter_char = None;
                                            this.state.run_search_query.clear();
                                            this.state.run_hide_short_resets = false;
                                            cx.notify();
                                        }))
                                        .child("重置全部筛选"),
                                )
                            }),
                    )
                })
                .children(filtered_runs.iter().enumerate().map(|(idx, run)| {
                    render_run_list_row(
                        app,
                        idx,
                        run,
                        active_run_id == Some(run.run_id.as_str()),
                        p,
                        cx,
                    )
                })),
        )
}

fn render_run_list_row(
    app: &AtlasApp,
    idx: usize,
    run: &RunRecord,
    selected: bool,
    p: Palette,
    cx: &mut Context<AtlasApp>,
) -> impl IntoElement {
    let run_id = run.run_id.clone();
    let cmp_id = run.run_id.clone();
    let in_compare = app.pages.compare_runs.contains(&run.run_id);
    let char_icon = app.state.char_image(run.character_id as u32);
    let (out_code, out_fg, out_bg, out_border) = outcome_pill_style(&run.outcome, p);
    let dur_text = format_run_duration(run.duration_secs as u64);
    let seed_text = if run.seed.trim().is_empty() {
        "---- ----".to_string()
    } else {
        run.seed.trim().to_ascii_uppercase()
    };

    div()
        .id(SharedString::from(format!("rh-run-row-{idx}")))
        .cursor_pointer()
        .w_full()
        .p(px(9.))
        .rounded(px(12.))
        .bg(if selected {
            p.card_selected
        } else {
            rgba(0x00000000)
        })
        .when(selected, |el| el.border_1().border_color(p.accent))
        .hover(|s| if selected { s } else { s.bg(p.card_hover) })
        .on_click(cx.listener(move |this, _, _w, cx| {
            this.state.selected_run_id = Some(run_id.clone());
            cx.notify();
        }))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(9.))
        // 角色头像 36×36
        .child(render_avatar_box(
            char_icon,
            &run.character_name_zh,
            36.0,
            28.0,
            p,
        ))
        // 右侧三行紧凑信息
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                // Row 1: 角色名 + 多局对比切换 + WIN/DEFEAT/RESET 标签
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(5.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .truncate()
                                .child(run.character_name_zh.clone()),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("rh-cmp-btn-{idx}")))
                                .cursor_pointer()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(2.))
                                .border_1()
                                .border_color(if in_compare { p.accent } else { p.border_strong })
                                .bg(if in_compare { p.accent } else { p.card_alt })
                                .font_family(crate::design::tokens::FONT_MONO)
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if in_compare { p.on_accent } else { p.text_secondary })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(pos) = this.pages.compare_runs.iter().position(|x| x == &cmp_id) {
                                        this.pages.compare_runs.remove(pos);
                                    } else {
                                        if this.pages.compare_runs.len() >= 3 {
                                            this.pages.compare_runs.remove(0);
                                        }
                                        this.pages.compare_runs.push(cmp_id.clone());
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }))
                                .child(if in_compare { "✓对比" } else { "+对比" }),
                        )
                        .child(motion::vektor_status_pill(
                            out_code, out_fg, out_bg, out_border,
                        )),
                )
                // Row 2: 难度 + 耗时 + Seed
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.text_secondary)
                                .whitespace_nowrap()
                                .child(format!("{} · {}", run.difficulty_zh, dur_text)),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(p.text_muted)
                                .truncate()
                                .child(seed_text),
                        ),
                )
                // Row 3: 楼层数 + 道具数 + ✨首亮数
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.text_muted)
                                .truncate()
                                .child(format!(
                                    "{} 层 · {} 道具",
                                    run.floors.len(),
                                    run.items.len()
                                )),
                        )
                        .when(run.first_time_items_count > 0, |r| {
                            r.child(motion::vektor_status_pill(
                                format!("✨{}", run.first_time_items_count),
                                p.warning,
                                p.warning_soft,
                                p.warning,
                            ))
                        }),
                ),
        )
}

// ============================================================================
// 3. 右侧空状态引导面板（未选中或尚无战史时）
// ============================================================================

fn render_empty_detail_panel(app: &AtlasApp, p: Palette, cx: &mut Context<AtlasApp>) -> Div {
    let mod_installed = app.state.mod_env.mod_installed;
    let mcm_installed = app.state.mod_env.mcm_installed;
    let has_hidden_runs = !app.state.run_history.is_empty();

    div()
        .flex_1()
        .min_w_0()
        .relative()
        .rounded(px(20.))
        .bg(p.card)
        .p(px(if app.pages.narrow { 14. } else { 24. }))
        .flex()
        .flex_col()
        .gap(px(18.))
        // 顶部状态与标题
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(motion::vektor_status_pill(
                            "ISAAC_ATLAS_HUD",
                            p.accent,
                            p.accent_soft,
                            p.accent,
                        ))
                        .child(motion::vektor_status_pill(
                            if mod_installed {
                                "MOD 已安装"
                            } else {
                                "MOD 未安装"
                            },
                            if mod_installed { p.success } else { p.warning },
                            if mod_installed {
                                p.success_soft
                            } else {
                                p.warning_soft
                            },
                            if mod_installed { p.success } else { p.warning },
                        ))
                        .child(motion::vektor_status_pill(
                            if mcm_installed {
                                "MCM 2494192799：已就绪"
                            } else {
                                "MCM 2494192799：未检测到"
                            },
                            if mcm_installed { p.info } else { p.text_muted },
                            if mcm_installed {
                                p.info_soft
                            } else {
                                p.neutral_soft
                            },
                            if mcm_installed { p.info } else { p.border },
                        )),
                )
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(if has_hidden_runs {
                            "当前筛选条件下暂无可展示的对局战报"
                        } else {
                            "记录每一局的结局与构筑"
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child("在「数据与设置」的「游戏与模组」中安装原生 HUD，完成一局后即可在这里查看结局、构筑与楼层记录。"),
                ),
        )
        // 三项能力亮点微卡片（items_stretch 等高）
        .child(
            div()
                .w_full()
                .flex()
                .when(app.pages.narrow, |d| d.flex_col())
                .items_stretch()
                .gap(px(10.))
                .child(render_guide_feature_tile(
                    "01",
                    "结束属性快照",
                    "精确留存移速、射速、伤害、射程、弹速、幸运、恶魔/天使/星象概率与血量资源结构。",
                    p,
                ))
                .child(render_guide_feature_tile(
                    "02",
                    "全道具构筑墙与首亮",
                    "自动比对当前存档图鉴，金色高亮本局首次收集道具，点击任意道具直达中文词条弹窗。",
                    p,
                ))
                .child(render_guide_feature_tile(
                    "03",
                    "楼层与首领时间轴",
                    "逐层记录进入时间、楼层诅咒与击杀首领，高亮重要通关红标首领并一键导出长图。",
                    p,
                )),
        )
        // 统一管理提示条（无零散/矛盾的 Mod 安装跳转按钮）
        .child(
            div()
                .w_full()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(2.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_secondary)
                        .child("在「数据与设置」统一管理游戏内原生 HUD 模组与战史导入"),
                )
                .when(has_hidden_runs, |row| {
                    row.child(
                        div()
                            .id("rh-empty-clear-filters")
                            .cursor_pointer()
                            .px(px(14.))
                            .py(px(6.))
                            .rounded(px(9.))
                            .bg(p.info_soft)
                            .border_1()
                            .border_color(p.info)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.info)
                            .hover(|s| s.bg(p.card_hover))
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.run_filter_outcome = RunOutcomeFilter::All;
                                this.state.run_filter_char = None;
                                this.state.run_search_query.clear();
                                this.state.run_hide_short_resets = false;
                                cx.notify();
                            }))
                            .child("清空当前筛选并显示全部对局"),
                    )
                }),
        )
}

fn render_guide_feature_tile(code: &str, title: &str, desc: &str, p: Palette) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .p(px(13.))
        .rounded(px(2.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(motion::vektor_top_rim(0.0, p.comet_accent, 12.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .child(motion::vektor_status_pill(
                    code.to_string(),
                    p.accent,
                    p.accent_soft,
                    p.accent,
                ))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(title.to_string()),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_muted)
                .child(desc.to_string()),
        )
}

// ============================================================================
// 4. 右侧完整「对局总结表」四段式工作台面板
// ============================================================================

fn render_run_detail_panel(
    app: &AtlasApp,
    run: &RunRecord,
    p: Palette,
    cx: &mut Context<AtlasApp>,
) -> Div {
    let export_banner = app
        .state
        .run_export_status
        .clone()
        .map(|(ok, msg, path_opt)| {
            let open_dir =
                path_opt.map(|sp| sp.parent().unwrap_or(&sp).to_string_lossy().to_string());
            div()
                .w_full()
                .px(px(12.))
                .py(px(10.))
                .rounded(px(2.))
                .bg(if ok { p.success_soft } else { p.danger_soft })
                .border_1()
                .border_color(if ok { p.success } else { p.danger })
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if ok { p.success } else { p.danger })
                        .child(msg),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .when_some(open_dir, |row, dir| {
                            row.child(
                                div()
                                    .id("rh-export-open-dir")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(8.))
                                    .bg(p.card)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .hover(|s| s.bg(p.card_hover))
                                    .on_click(move |_, _, _| open_external(&dir))
                                    .child("打开导出目录"),
                            )
                        })
                        .child(
                            div()
                                .id("rh-export-toast-close")
                                .cursor_pointer()
                                .px(px(8.))
                                .py(px(4.))
                                .rounded(px(8.))
                                .bg(p.card)
                                .text_xs()
                                .text_color(p.text_muted)
                                .hover(|s| s.bg(p.card_hover))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.state.run_export_status = None;
                                    cx.notify();
                                }))
                                .child("关闭"),
                        ),
                )
        });

    div()
        .flex_1()
        .min_w_0()
        .relative()
        .rounded(px(20.))
        .bg(p.card)
        .p(px(20.))
        .flex()
        .flex_col()
        .gap(px(18.))
        // PNG 导出状态提示条（如有）
        .when_some(export_banner, |col, banner| col.child(banner))
        // Section A — 战报头部
        .child(render_section_a_header(app, run, p, cx))
        .child(div().w_full().h(px(1.)).bg(p.hairline))
        // Section B — 终局属性（宽屏六列，窄屏三列）
        .child(render_section_b_stats_matrix(run, p, app.pages.narrow))
        .child(div().w_full().h(px(1.)).bg(p.hairline))
        // Section C — 全道具构筑墙与饰品/携带物
        .child(render_section_c_build_wall(app, run, p, cx))
        .child(div().w_full().h(px(1.)).bg(p.hairline))
        // Section D — 经过楼层与击杀首领时间轴总结表
        .child(render_section_d_floors_table(app, run, p))
        // 附注（若存在）
        .when(!run.notes.trim().is_empty(), |col| {
            col.child(
                div()
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(2.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .text_xs()
                    .text_color(p.text_secondary)
                    .child(format!("对局备注：{}", run.notes.trim())),
            )
        })
}

/// Section A — 战报头部（头像、结局/难度、Seed/耗时/来源、脱敏开关与 PNG 导出按钮）
fn render_section_a_header(
    app: &AtlasApp,
    run: &RunRecord,
    p: Palette,
    cx: &mut Context<AtlasApp>,
) -> Div {
    let char_icon = app.state.char_image(run.character_id as u32);
    let (_, out_fg, out_bg, out_border) = outcome_pill_style(&run.outcome, p);
    let outcome_zh = run.outcome.display_zh();
    let seed_display = if run.seed.trim().is_empty() {
        "---- ----".to_string()
    } else {
        run.seed.trim().to_ascii_uppercase()
    };
    let dur_text = format_run_duration(run.duration_secs as u64);
    let is_mod_source = run.source.eq_ignore_ascii_case("lua_mod")
        || run.source.to_ascii_lowercase().contains("mod");
    let source_label = if is_mod_source {
        "原生 Lua Mod"
    } else {
        "日志降级"
    };
    let privacy_on = app.state.run_export_privacy_mask;
    let export_busy = app.state.run_export_busy;

    div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        // 左侧：角色头像 + 核心元数据
        .child(
            div()
                .flex_1()
                .min_w(px(280.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.))
                .child(render_avatar_box(
                    char_icon,
                    &run.character_name_zh,
                    44.0,
                    36.0,
                    p,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        // 第一行：角色名 + 结局徽章 + 难度徽章
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text)
                                        .child(run.character_name_zh.clone()),
                                )
                                .child(motion::vektor_status_pill(
                                    outcome_zh, out_fg, out_bg, out_border,
                                ))
                                .child(motion::vektor_status_pill(
                                    run.difficulty_zh.clone(),
                                    p.text_secondary,
                                    p.card_alt,
                                    p.border_strong,
                                )),
                        )
                        // 第二行：Seed + 耗时 + 记录时间 + 采集来源
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .child(motion::vektor_status_pill(
                                    format!("SEED {seed_display}"),
                                    p.text,
                                    p.card_alt,
                                    p.border,
                                ))
                                .child(motion::vektor_status_pill(
                                    format!("耗时 {dur_text}"),
                                    p.info,
                                    p.info_soft,
                                    p.info,
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .whitespace_nowrap()
                                        .child(run.recorded_at_text.clone()),
                                )
                                .child(motion::vektor_status_pill(
                                    source_label,
                                    if is_mod_source { p.success } else { p.neutral },
                                    if is_mod_source {
                                        p.success_soft
                                    } else {
                                        p.neutral_soft
                                    },
                                    if is_mod_source { p.success } else { p.border },
                                )),
                        ),
                ),
        )
        // 右侧：隐私脱敏切换 + 导出 PNG 主操作按钮
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .id("rh-toggle-privacy-mask")
                        .cursor_pointer()
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(px(9.))
                        .bg(if privacy_on {
                            p.success_soft
                        } else {
                            p.card_alt
                        })
                        .border_1()
                        .border_color(if privacy_on { p.success } else { p.border })
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if privacy_on {
                            p.success
                        } else {
                            p.text_secondary
                        })
                        .whitespace_nowrap()
                        .hover(|s| s.bg(p.card_hover))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.state.run_export_privacy_mask =
                                !this.state.run_export_privacy_mask;
                            cx.notify();
                        }))
                        .child(if privacy_on {
                            "隐私脱敏：已开启"
                        } else {
                            "隐私脱敏：已关闭"
                        }),
                )
                .child(
                    div()
                        .id("rh-export-png")
                        .cursor(if export_busy {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .px(px(14.))
                        .py(px(7.))
                        .rounded(px(9.))
                        .bg(if export_busy { p.accent_soft } else { p.accent })
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if export_busy { p.accent } else { p.on_accent })
                        .whitespace_nowrap()
                        .when(!export_busy, |btn| {
                            btn.hover(|s| s.bg(p.accent_hover)).on_click(cx.listener(
                                |this, _, _w, cx| {
                                    this.trigger_export_run_summary_png(cx);
                                },
                            ))
                        })
                        .child(if export_busy {
                            "导出长图中..."
                        } else {
                            "导出总结长图 PNG"
                        }),
                ),
        )
}

/// Section B — 终局属性（支持表雅各和以扫双角色独立面板 + 天使房/恶魔房经过情况汇总）
fn render_section_b_stats_matrix(run: &RunRecord, p: Palette, narrow: bool) -> Div {
    let s = &run.stats;
    let is_dual = run.character_id == 16 || !run.secondary_players.is_empty();
    let primary_label = if run.character_id == 16 {
        "P1 · 雅各"
    } else if !run.secondary_players.is_empty() {
        run.character_name_zh.as_str()
    } else {
        ""
    };

    let (devil_vis, devil_skip, angel_vis, angel_skip, has_room_logs) = summarize_deal_rooms(run);

    let mut wrap = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        // 区块标题行（带精密编号标签 + 天使/恶魔房经过汇总 + 星象房概率胶囊）
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(7.))
                        .child(motion::vektor_status_pill(
                            "01 · STATS",
                            p.accent,
                            p.accent_soft,
                            p.accent,
                        ))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child(if is_dual {
                                    "终局属性（双角色）"
                                } else {
                                    "终局属性"
                                }),
                        )
                        .when(!primary_label.is_empty(), |r| {
                            r.child(motion::vektor_status_pill(
                                primary_label,
                                p.info,
                                p.info_soft,
                                p.info,
                            ))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .when_some(s.planetarium_chance, |row, pc| {
                            row.child(motion::vektor_status_pill(
                                format!("星象房 {:.1}%", pc.clamp(0.0, 100.0)),
                                p.info,
                                p.info_soft,
                                p.info,
                            ))
                        })
                        .child(motion::vektor_status_pill(
                            format!("击杀首领 {}", run.total_bosses_killed),
                            p.text_secondary,
                            p.card_alt,
                            p.border,
                        )),
                ),
        )
        // 天使房 / 恶魔房经过情况独立概览条
        .child(render_deal_rooms_summary_strip(
            devil_vis,
            devil_skip,
            angel_vis,
            angel_skip,
            has_room_logs,
            p,
        ))
        // P1（主角色 / 雅各）完整属性网格
        .child(render_stats_grid_rows(s, true, p, narrow));

    // P2+（副角色 / 以扫等）独立属性面板
    for sp in &run.secondary_players {
        wrap = wrap.child(render_secondary_player_stats_block(sp, p, narrow));
    }

    // 兼容旧版 Mod (≤0.5.1) 录制的表雅各与以扫对局：清晰提示更新至 v0.6.0 即可双栏采集
    if run.character_id == 16 && run.secondary_players.is_empty() {
        wrap = wrap.child(
            div()
                .w_full()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(10.))
                .bg(p.info_soft)
                .border_1()
                .border_color(p.info)
                .text_xs()
                .text_color(p.info)
                .child("提示：本局由旧版 HUD Mod（≤0.5.1）录制，当时仅采集了 P1 雅各面板。在「08 数据与设置」一键更新 HUD Mod 至 v0.6.0 后，新对局将自动独立记录雅各与以扫双角色数值、道具归属及恶魔/天使房经过情况。"),
        );
    }

    wrap
}

fn summarize_deal_rooms(run: &RunRecord) -> (usize, usize, usize, usize, bool) {
    let mut devil_vis = 0usize;
    let mut devil_skip = 0usize;
    let mut angel_vis = 0usize;
    let mut angel_skip = 0usize;
    let mut has_logs = false;
    for f in &run.floors {
        if !f.visited_rooms.is_empty()
            || f.devil_spawned
            || f.devil_visited
            || f.angel_spawned
            || f.angel_visited
        {
            has_logs = true;
        }
        if f.devil_visited {
            devil_vis += 1;
        } else if f.devil_spawned {
            devil_skip += 1;
        }
        if f.angel_visited {
            angel_vis += 1;
        } else if f.angel_spawned {
            angel_skip += 1;
        }
    }
    (devil_vis, devil_skip, angel_vis, angel_skip, has_logs)
}

fn render_deal_rooms_summary_strip(
    devil_vis: usize,
    devil_skip: usize,
    angel_vis: usize,
    angel_skip: usize,
    has_logs: bool,
    p: Palette,
) -> Div {
    let (dfg, dbg, dbd) = room_badge_style(14, p);
    let (afg, abg, abd) = room_badge_style(15, p);

    div()
        .w_full()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(10.))
        .bg(p.card_alt)
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(p.text_secondary)
                .child("交易房经过"),
        )
        .when(!has_logs, |row| {
            row.child(
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("旧局未采集房间经过（更新 HUD Mod 至 v0.6.0 后自动记录每层恶魔/天使房与特殊房间）"),
            )
        })
        .when(has_logs, |row| {
            row.child(motion::vektor_status_pill(
                if devil_skip > 0 {
                    format!("恶魔房 · 进 {devil_vis} 次 / 跳过 {devil_skip} 次")
                } else {
                    format!("恶魔房 · 进 {devil_vis} 次")
                },
                dfg,
                dbg,
                dbd,
            ))
            .child(motion::vektor_status_pill(
                if angel_skip > 0 {
                    format!("天使房 · 进 {angel_vis} 次 / 跳过 {angel_skip} 次")
                } else {
                    format!("天使房 · 进 {angel_vis} 次")
                },
                afg,
                abg,
                abd,
            ))
            .when(
                devil_vis == 0 && devil_skip == 0 && angel_vis == 0 && angel_skip == 0,
                |r| {
                    r.child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("本局全程未开启恶魔房或天使房"),
                    )
                },
            )
        })
}

fn render_stats_grid_rows(
    s: &RunStatsSnapshot,
    include_shared_resources: bool,
    p: Palette,
    narrow: bool,
) -> Div {
    let hearts_text = format_hearts_summary(s);
    let luck_color = if s.luck > 0.0 {
        p.success
    } else if s.luck < 0.0 {
        p.warning
    } else {
        p.text
    };

    let row1: [(&str, &str, String, Rgba); 6] = [
        ("移速", "SPD", format!("{:.2}", s.speed), p.text),
        ("射速", "TEARS", format!("{:.2}/s", s.tears), p.info),
        ("伤害", "DMG", format!("{:.2}", s.damage), p.danger),
        ("射程", "RNG", format!("{:.2}", s.range), p.text),
        ("弹速", "SHOT", format!("{:.2}", s.shot_speed), p.text),
        ("幸运", "LUCK", format!("{:+.2}", s.luck), luck_color),
    ];

    let row2: [(&str, &str, String, Rgba); 6] = [
        (
            "恶魔房",
            "DEVIL",
            format!("{:.1}%", s.devil_chance.clamp(0.0, 100.0)),
            p.danger,
        ),
        (
            "天使房",
            "ANGEL",
            format!("{:.1}%", s.angel_chance.clamp(0.0, 100.0)),
            p.info,
        ),
        ("血量结构", "HP", hearts_text, p.danger),
        ("金币", "COINS", format!("{:02}", s.coins), p.warning),
        ("炸弹", "BOMBS", format!("{:02}", s.bombs), p.text),
        ("钥匙", "KEYS", format!("{:02}", s.keys), p.warning),
    ];

    let rows: Vec<[(&str, &str, String, Rgba); 6]> = if include_shared_resources {
        vec![row1, row2]
    } else {
        vec![row1]
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(rows.into_iter().flat_map(|items| {
            let columns = if narrow { 3 } else { 6 };
            items
                .chunks(columns)
                .map(|cells| {
                    div()
                        .w_full()
                        .flex()
                        .items_stretch()
                        .gap(px(8.))
                        .children(cells.iter().map(|(label, code, value, color)| {
                            render_stat_cell(label, code, value.clone(), *color, p)
                        }))
                })
                .collect::<Vec<_>>()
        }))
}

fn render_secondary_player_stats_block(
    sp: &RunPlayerSnapshot,
    p: Palette,
    narrow: bool,
) -> Div {
    let hearts_text = format_hearts_summary(&sp.stats);
    let badge_label = format!("P{} · {}", sp.player_index + 1, sp.name_zh);
    div()
        .w_full()
        .pt(px(8.))
        .border_t_1()
        .border_color(p.hairline)
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.))
                        .child(motion::vektor_status_pill(
                            badge_label,
                            p.accent,
                            p.accent_soft,
                            p.accent,
                        ))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child(format!("{} 独立终局面板", sp.name_zh)),
                        ),
                )
                .child(motion::vektor_status_pill(
                    format!("血量 {hearts_text}"),
                    p.danger,
                    p.danger_soft,
                    p.danger,
                )),
        )
        .child(render_stats_grid_rows(&sp.stats, false, p, narrow))
}

fn render_stat_cell(label_zh: &str, code: &str, value: String, value_fg: Rgba, p: Palette) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .px(px(10.))
        .py(px(8.))
        .rounded(px(10.))
        .bg(p.card_alt)
        .overflow_hidden()
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(3.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .truncate()
                        .child(label_zh.to_string()),
                )
                .child(
                    div()
                        .font_family(crate::design::tokens::FONT_MONO)
                        .text_size(px(9.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_muted)
                        .child(code.to_string()),
                ),
        )
        .child(
            div()
                .font_family(crate::design::tokens::FONT_MONO)
                .font_features(crate::design::tabular_nums())
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(value_fg)
                .truncate()
                .child(value),
        )
}

/// Section C — 全道具构筑墙与饰品/携带物
fn render_section_c_build_wall(
    app: &AtlasApp,
    run: &RunRecord,
    p: Palette,
    cx: &mut Context<AtlasApp>,
) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        // 标题行
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(7.))
                        .child(motion::vektor_status_pill(
                            "02 · BUILD",
                            p.info,
                            p.info_soft,
                            p.info,
                        ))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child("道具、饰品与携带物"),
                        )
                        .child(motion::vektor_status_pill(
                            format!("{} 件道具", run.items.len()),
                            p.text_secondary,
                            p.card_alt,
                            p.border,
                        ))
                        .when(run.first_time_items_count > 0, |row| {
                            row.child(motion::vektor_status_pill(
                                format!("✨ 本局首亮 {} 件", run.first_time_items_count),
                                p.warning,
                                p.warning_soft,
                                p.warning,
                            ))
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("点击任意道具卡片查看完整中文图鉴详情"),
                ),
        )
        // 道具构筑卡片墙
        .child(if run.items.is_empty() {
            div()
                .w_full()
                .px(px(14.))
                .py(px(16.))
                .rounded(px(2.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .text_xs()
                .text_color(p.text_muted)
                .child("本局未记录拾取主动或被动道具。")
        } else {
            let show_owner = run.character_id == 16
                || !run.secondary_players.is_empty()
                || run.items.iter().any(|x| x.owner_index > 0);
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(8.))
                .children(
                    run.items
                        .iter()
                        .enumerate()
                        .map(|(idx, it)| render_run_item_tile(app, idx, it, show_owner, p, cx)),
                )
        })
        // 底部饰品 & 口袋卡牌/胶囊凹陷条
        .child(render_accessories_bar(
            app,
            &run.trinkets,
            &run.pockets,
            run.character_id == 16 || !run.secondary_players.is_empty(),
            p,
        ))
}

fn render_run_item_tile(
    app: &AtlasApp,
    idx: usize,
    it: &RunItemEntry,
    show_owner: bool,
    p: Palette,
    cx: &mut Context<AtlasApp>,
) -> impl IntoElement {
    let item_id = it.id;
    let icon_img = app.state.item_image(it.id);
    let (q_fg, q_bg) = p.quality_colors(it.quality);
    let q_label = Palette::quality_label(it.quality);
    let is_first = it.first_time_collected;
    let time_text = format_run_duration(it.elapsed_secs as u64);
    let meta_line = if it.floor_name.trim().is_empty() {
        time_text
    } else {
        format!("{} · {}", it.floor_name.trim(), time_text)
    };
    let owner_tag = if show_owner && !it.owner_name_zh.trim().is_empty() {
        Some((it.owner_name_zh.clone(), it.owner_index > 0))
    } else {
        None
    };
    let room_chip = if it.room_type > 1 {
        let rname = if !it.room_name_zh.trim().is_empty() {
            it.room_name_zh.clone()
        } else {
            room_type_name_zh(u32::from(it.room_type)).to_string()
        };
        let (rfg, rbg, rbd) = room_badge_style(it.room_type, p);
        Some((rname, rfg, rbg, rbd))
    } else {
        None
    };

    div()
        .id(SharedString::from(format!("rh-item-tile-{idx}-{item_id}")))
        .cursor_pointer()
        .w(px(148.))
        .p(px(9.))
        .rounded(px(12.))
        .bg(if is_first {
            p.warning_soft
        } else {
            p.card_alt
        })
        .hover(|s| s.bg(p.card_hover))
        .on_click(cx.listener(move |this, _, _w, cx| {
            this.state.selected_item_id = Some(item_id);
            cx.notify();
        }))
        .flex()
        .flex_col()
        .gap(px(5.))
        // 上排：无框真实 PNG 图标 + 品质 & 归属/首亮/主动标签
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .w(px(34.))
                        .h(px(34.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match icon_img {
                            Some(icon) => img(icon)
                                .w(px(30.))
                                .h(px(30.))
                                .object_fit(ObjectFit::Contain)
                                .into_any_element(),
                            None => div()
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child(format!("C{}", it.id))
                                .into_any_element(),
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(3.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(3.))
                                .when_some(owner_tag, |r, (oname, is_p2)| {
                                    r.child(
                                        div()
                                            .px(px(5.))
                                            .py(px(1.))
                                            .rounded(px(4.))
                                            .bg(if is_p2 { p.accent_soft } else { p.info_soft })
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if is_p2 { p.accent } else { p.info })
                                            .child(oname),
                                    )
                                })
                                .child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(5.))
                                        .bg(q_bg)
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(q_fg)
                                        .child(q_label),
                                ),
                        )
                        .when(is_first, |col| {
                            col.child(
                                div()
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded(px(5.))
                                    .bg(p.warning_soft)
                                    .border_1()
                                    .border_color(p.warning)
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.warning)
                                    .child("★首亮"),
                            )
                        })
                        .when(!is_first && it.is_active, |col| {
                            col.child(
                                div()
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded(px(5.))
                                    .bg(p.info_soft)
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.info)
                                    .child("主动"),
                            )
                        }),
                ),
        )
        // 中排：中文道具名
        .child(
            div()
                .w_full()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .truncate()
                .child(it.name_zh.clone()),
        )
        // 拾取房间彩色徽标（如有）
        .when_some(room_chip, |col, (rname, rfg, rbg, rbd)| {
            col.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(5.))
                            .bg(rbg)
                            .border_1()
                            .border_color(rbd)
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rfg)
                            .child(rname),
                    ),
            )
        })
        // 下排：拾取楼层与时间
        .child(
            div()
                .w_full()
                .text_size(px(10.))
                .text_color(p.text_muted)
                .truncate()
                .child(meta_line),
        )
}

fn render_accessories_bar(
    app: &AtlasApp,
    trinkets: &[RunTrinketEntry],
    pockets: &[String],
    show_owner: bool,
    p: Palette,
) -> Div {
    div()
        .w_full()
        .px(px(12.))
        .py(px(10.))
        .rounded(px(12.))
        .bg(p.card_alt)
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(14.))
        // 饰品区块
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_muted)
                        .child("饰品"),
                )
                .when(trinkets.is_empty(), |row| {
                    row.child(div().text_xs().text_color(p.text_muted).child("无"))
                })
                .children(trinkets.iter().map(|t| {
                    let t_icon = app.state.trinket_image(t.id);
                    div()
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(8.))
                        .bg(if t.golden { p.warning_soft } else { p.card })
                        .border_1()
                        .border_color(if t.golden { p.warning } else { p.border })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(5.))
                        .when_some(t_icon, |r, icon| {
                            r.child(
                                img(icon)
                                    .w(px(18.))
                                    .h(px(18.))
                                    .object_fit(ObjectFit::Contain),
                            )
                        })
                        .when(
                            show_owner && !t.owner_name_zh.trim().is_empty(),
                            |r| {
                                let is_p2 = t.owner_index > 0;
                                r.child(
                                    div()
                                        .px(px(4.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(if is_p2 { p.accent_soft } else { p.info_soft })
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if is_p2 { p.accent } else { p.info })
                                        .child(t.owner_name_zh.clone()),
                                )
                            },
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if t.golden { p.warning } else { p.text })
                                .child(t.name_zh.clone()),
                        )
                        .when(t.golden, |r| {
                            r.child(
                                div()
                                    .px(px(4.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(p.warning)
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_accent)
                                    .child("金"),
                            )
                        })
                })),
        )
        // 口袋卡牌 / 胶囊区块
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_muted)
                        .child("口袋卡牌 / 胶囊"),
                )
                .when(pockets.is_empty(), |row| {
                    row.child(div().text_xs().text_color(p.text_muted).child("空"))
                })
                .children(pockets.iter().map(|pk| {
                    let pk_icon = resolve_pocket_image(app, pk);
                    div()
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(2.))
                        .bg(p.info_soft)
                        .border_1()
                        .border_color(p.info)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.))
                        .when_some(pk_icon, |r, icon| {
                            r.child(
                                img(icon)
                                    .w(px(16.))
                                    .h(px(16.))
                                    .flex_shrink_0()
                                    .object_fit(ObjectFit::Contain),
                            )
                        })
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.info)
                                .child(pk.clone()),
                        )
                })),
        )
}

fn resolve_pocket_image(app: &AtlasApp, pk: &str) -> Option<Arc<Image>> {
    let lower = pk.trim().to_ascii_lowercase();
    if !lower.is_empty() {
        if let Some(u) = app.state.catalog.unlockables.iter().find(|u| {
            u.name_zh.eq_ignore_ascii_case(pk.trim())
                || u.name_en.eq_ignore_ascii_case(pk.trim())
                || pk.contains(&u.name_zh)
        }) {
            if let Some(icon) = app
                .state
                .unlockable_image(&u.id, u.category, u.numeric_id)
            {
                return Some(icon);
            }
        }
    }
    let cat = if pk.contains("胶囊") || pk.contains("药丸") || lower.contains("pill") {
        UnlockableCategory::Pill
    } else if pk.contains("符文")
        || pk.contains("魂石")
        || lower.contains("rune")
        || lower.contains("soul")
    {
        UnlockableCategory::RuneSoul
    } else {
        UnlockableCategory::CardTarot
    };
    app.state.unlockable_image("", cat, 0)
}

/// Section D — 经过楼层、彩色房间与击杀首领时间轴总结表
fn render_section_d_floors_table(app: &AtlasApp, run: &RunRecord, p: Palette) -> Div {
    let total_floors = run.floors.len();
    let has_any_rooms = run.floors.iter().any(|f| {
        !f.visited_rooms.is_empty()
            || f.devil_spawned
            || f.devil_visited
            || f.angel_spawned
            || f.angel_visited
    });

    if app.pages.narrow {
        return div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(format!("经过 {total_floors} 层 · 房间与首领记录")),
            )
            .when(run.floors.is_empty(), |el| {
                el.child(div().text_xs().text_color(p.text_muted).child("暂无楼层记录"))
            })
            .children(run.floors.iter().enumerate().map(|(i, floor)| {
                let time = format_run_duration(floor.entered_secs as u64);
                let room_chips = render_floor_room_chips(floor, p);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .border_t_1()
                    .border_color(p.hairline)
                    .pt(px(7.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap(px(8.))
                            .text_sm()
                            .child(format!("{:02}   {}", i + 1, floor.floor_name_zh))
                            .child(div().text_xs().text_color(p.text_secondary).child(time))
                            .child(div().text_xs().text_color(p.warning).child(floor.curse_zh.clone())),
                    )
                    .when_some(room_chips, |r, chips| r.child(chips))
                    .when(!floor.bosses.is_empty(), |r| {
                        r.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(floor.bosses.iter().map(|boss| render_boss_kill_pill(app, boss, p))),
                        )
                    })
            }));
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        // 标题行
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.))
                        .child(motion::vektor_status_pill(
                            "03 · TIMELINE",
                            p.warning,
                            p.warning_soft,
                            p.warning,
                        ))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child("经过楼层、彩色房间与击杀首领时间轴"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .child(motion::vektor_status_pill(
                            format!("共 {total_floors} 层"),
                            p.text_secondary,
                            p.card_alt,
                            p.border,
                        ))
                        .child(motion::vektor_status_pill(
                            format!("首领 {} 杀", run.total_bosses_killed),
                            p.accent,
                            p.accent_soft,
                            p.accent,
                        )),
                ),
        )
        // 房间配色图例条（仅展示核心房间色标，一目了然）
        .when(has_any_rooms, |col| {
            col.child(render_room_color_legend(p))
        })
        // 开放式无框楼层时间轴表（仅用行间微细线分割）
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                // 表头
                .child(
                    div()
                        .w_full()
                        .px(px(10.))
                        .py(px(8.))
                        .border_b_1()
                        .border_color(p.hairline)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .w(px(144.))
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("楼层路线"),
                        )
                        .child(
                            div()
                                .w(px(64.))
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("进入时间"),
                        )
                        .child(
                            div()
                                .w(px(116.))
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("楼层诅咒"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(180.))
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("交易房与经过房间"),
                        )
                        .child(
                            div()
                                .w(px(210.))
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("击杀首领"),
                        ),
                )
                // 空楼层占位
                .when(run.floors.is_empty(), |tbl| {
                    tbl.child(
                        div()
                            .w_full()
                            .px(px(12.))
                            .py(px(16.))
                            .bg(p.card)
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("本局未记录楼层推进与首领击杀明细。"),
                    )
                })
                // 逐层交替行
                .children(run.floors.iter().enumerate().map(|(idx, floor)| {
                    let is_last = idx + 1 == total_floors;
                    render_floor_timeline_row(app, idx, floor, is_last, p)
                })),
        )
}

fn render_floor_timeline_row(
    app: &AtlasApp,
    idx: usize,
    floor: &RunFloorVisit,
    is_last: bool,
    p: Palette,
) -> Div {
    let row_bg = if idx % 2 == 0 { p.card } else { p.card_alt };
    let entered_text = format_run_duration(floor.entered_secs as u64);
    let curse = floor.curse_zh.trim();
    let chapter_dot = floor_chapter_color(floor.stage, floor.stage_type, &floor.floor_name_zh, p);
    let room_chips = render_floor_room_chips(floor, p);

    div()
        .w_full()
        .px(px(10.))
        .py(px(9.))
        .bg(row_bg)
        .when(!is_last, |r| r.border_b_1().border_color(p.border))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        // Col 1: 章节色标 + 序号 + 楼层名
        .child(
            div()
                .w(px(144.))
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .w(px(4.))
                        .h(px(18.))
                        .rounded(px(2.))
                        .flex_shrink_0()
                        .bg(chapter_dot),
                )
                .child(
                    div()
                        .w(px(22.))
                        .h(px(20.))
                        .flex_shrink_0()
                        .rounded(px(5.))
                        .bg(if idx % 2 == 0 { p.card_alt } else { p.card })
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_muted)
                        .child(format!("{:02}", idx + 1)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .truncate()
                        .child(floor.floor_name_zh.clone()),
                ),
        )
        // Col 2: 进入时间 MM:SS
        .child(
            div()
                .w(px(64.))
                .flex_shrink_0()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_secondary)
                .child(entered_text),
        )
        // Col 3: 楼层诅咒
        .child(
            div()
                .w(px(116.))
                .flex_shrink_0()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .child(if curse.is_empty() {
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("—")
                        .into_any_element()
                } else {
                    div()
                        .max_w_full()
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .bg(p.warning_soft)
                        .border_1()
                        .border_color(p.warning)
                        .text_size(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.warning)
                        .truncate()
                        .child(curse.to_string())
                        .into_any_element()
                }),
        )
        // Col 4: 交易房与彩色经过房间
        .child(
            div()
                .flex_1()
                .min_w(px(180.))
                .child(match room_chips {
                    Some(chips) => chips.into_any_element(),
                    None => div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("—")
                        .into_any_element(),
                }),
        )
        // Col 5: 击杀首领胶囊列表
        .child(
            div()
                .w(px(210.))
                .flex_shrink_0()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(5.))
                .when(floor.bosses.is_empty(), |box_el| {
                    box_el.child(div().text_xs().text_color(p.text_muted).child("—"))
                })
                .children(
                    floor
                        .bosses
                        .iter()
                        .map(|b| render_boss_kill_pill(app, b, p)),
                ),
        )
}

fn render_room_color_legend(p: Palette) -> Div {
    let samples: [(u8, &str); 9] = [
        (14, "恶魔房"),
        (15, "天使房"),
        (4, "宝箱房"),
        (2, "商店"),
        (5, "首领房"),
        (7, "隐藏房"),
        (24, "星象房"),
        (10, "诅咒/献祭"),
        (12, "图书馆/骰子"),
    ];
    div()
        .w_full()
        .px(px(10.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(p.card_alt)
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(10.5))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text_muted)
                .child("房间配色"),
        )
        .children(samples.into_iter().map(|(rt, label)| {
            let (fg, bg, bd) = room_badge_style(rt, p);
            div()
                .px(px(6.))
                .py(px(1.5))
                .rounded(px(5.))
                .bg(bg)
                .border_1()
                .border_color(bd)
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(label)
        }))
}

fn render_floor_room_chips(floor: &RunFloorVisit, p: Palette) -> Option<Div> {
    let mut chips: Vec<(String, Rgba, Rgba, Rgba)> = Vec::new();

    // 优先醒目展示恶魔房 / 天使房经过状态
    if floor.devil_visited {
        let (fg, bg, bd) = room_badge_style(14, p);
        chips.push(("恶魔房 · 进".into(), fg, bg, bd));
    } else if floor.devil_spawned {
        let (fg, bg, _) = room_badge_style(14, p);
        chips.push(("恶魔房 · 跳过".into(), fg, bg, p.border_strong));
    }
    if floor.angel_visited {
        let (fg, bg, bd) = room_badge_style(15, p);
        chips.push(("天使房 · 进".into(), fg, bg, bd));
    } else if floor.angel_spawned {
        let (fg, bg, _) = room_badge_style(15, p);
        chips.push(("天使房 · 跳过".into(), fg, bg, p.border_strong));
    }

    // 追加本层经过的其他彩色特殊房间
    for &rt in &floor.visited_rooms {
        if rt <= 1 || rt == 14 || rt == 15 {
            continue;
        }
        let (fg, bg, bd) = room_badge_style(rt, p);
        let label = match rt {
            29 => "究极隐藏房".to_string(),
            5 => "首领房".to_string(),
            _ => room_type_name_zh(u32::from(rt)).to_string(),
        };
        chips.push((label, fg, bg, bd));
    }

    if chips.is_empty() {
        return None;
    }

    Some(
        div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .children(chips.into_iter().map(|(label, fg, bg, bd)| {
                div()
                    .px(px(6.))
                    .py(px(1.5))
                    .rounded(px(5.))
                    .bg(bg)
                    .border_1()
                    .border_color(bd)
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(label)
            })),
    )
}

/// 按以撒房间类型分配高辨识度语义配色（自动适配羊皮纸/天使/恶魔/深色四套主题）。
fn room_badge_style(room_type: u8, p: Palette) -> (Rgba, Rgba, Rgba) {
    let dark = p.dark;
    let tint = |c: Rgba, a: f32| Rgba {
        r: c.r,
        g: c.g,
        b: c.b,
        a,
    };
    match room_type {
        // 恶魔房：深猩红
        14 => (p.danger, p.danger_soft, p.danger),
        // 天使房：天穹蓝
        15 => (p.info, p.info_soft, p.info),
        // 宝箱房 / 藏宝库：琥珀金
        4 | 20 => {
            let fg = if dark { rgb(0xF0C05A) } else { rgb(0x9E670E) };
            (fg, tint(fg, if dark { 0.20 } else { 0.14 }), tint(fg, 0.55))
        }
        // 商店 / 黑市：暖青铜棕
        2 | 22 => {
            let fg = if dark { rgb(0xD8A86C) } else { rgb(0x835424) };
            (fg, tint(fg, if dark { 0.20 } else { 0.13 }), tint(fg, 0.52))
        }
        // 星象房：星云靛紫
        24 => {
            let fg = if dark { rgb(0xB4A3FF) } else { rgb(0x553FB0) };
            (fg, tint(fg, if dark { 0.22 } else { 0.13 }), tint(fg, 0.55))
        }
        // 隐藏房 / 超级隐藏房：石板青灰
        7 | 8 => {
            let fg = if dark { rgb(0x88C6D6) } else { rgb(0x366470) };
            (fg, tint(fg, if dark { 0.20 } else { 0.13 }), tint(fg, 0.52))
        }
        // 究极隐藏房：绯红
        29 => {
            let fg = if dark { rgb(0xF284A6) } else { rgb(0xAD2650) };
            (fg, tint(fg, if dark { 0.22 } else { 0.14 }), tint(fg, 0.55))
        }
        // 诅咒房 / 献祭房：暗酒红
        10 | 13 => {
            let fg = if dark { rgb(0xE07C9C) } else { rgb(0x872346) };
            (fg, tint(fg, if dark { 0.20 } else { 0.13 }), tint(fg, 0.52))
        }
        // 首领房 / 小头目房 / 车轮战：焦橙
        5 | 6 | 17 => (p.accent, p.accent_soft, p.accent),
        // 图书馆 / 骰子房：翡翠绿
        12 | 21 => (p.success, p.success_soft, p.success),
        // 其他特殊房间（游乐厅 / 挑战房 / 卧室 / 地道 / 错误房）
        _ => {
            let fg = if dark { rgb(0xC5B5A0) } else { rgb(0x615648) };
            (fg, tint(fg, if dark { 0.18 } else { 0.11 }), p.border_strong)
        }
    }
}

/// 楼层章节引导竖条色彩（按章节氛围区分地下室/洞穴/深牢/子宫/教堂/阴间/宝箱/虚空/家）。
fn floor_chapter_color(stage: u8, stage_type: u8, floor_name: &str, p: Palette) -> Rgba {
    if floor_name.contains("虚空") || stage == 12 {
        rgb(0x6A4EC2)
    } else if floor_name.contains("家") || stage == 13 {
        rgb(0xC89432)
    } else if floor_name.contains("教堂") || floor_name.contains("宝箱") {
        p.info
    } else if floor_name.contains("阴间") || floor_name.contains("黑暗") || floor_name.contains("子宫") || floor_name.contains("尸") {
        p.danger
    } else if stage_type == 4 || stage_type == 5 {
        rgb(0x3B7D8C)
    } else if stage <= 2 {
        rgb(0xA67542)
    } else if stage <= 4 {
        rgb(0x4E757E)
    } else if stage <= 6 {
        rgb(0x5E5866)
    } else {
        p.accent
    }
}

fn render_boss_kill_pill(app: &AtlasApp, boss: &RunBossKill, p: Palette) -> Div {
    let ts = format_run_duration(boss.killed_secs as u64);
    let label = if boss.is_major_mark {
        format!("★ {} · {}", boss.name_zh, ts)
    } else {
        format!("{} · {}", boss.name_zh, ts)
    };
    let boss_icon = app.state.boss_image_from_entity(boss.boss_id, boss.variant);

    let (fg, bg, border) = if boss.is_major_mark {
        (p.accent, p.accent_soft, p.warning)
    } else {
        (p.text, p.card, p.border_strong)
    };

    div()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(2.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.))
        .when_some(boss_icon, |r, icon| {
            r.child(
                img(icon)
                    .w(px(18.))
                    .h(px(18.))
                    .flex_shrink_0()
                    .object_fit(ObjectFit::Contain),
            )
        })
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(label),
        )
}

// ============================================================================
// 共享小组件与格式化辅助函数
// ============================================================================

fn render_avatar_box(
    icon_img: Option<Arc<Image>>,
    fallback_name: &str,
    box_px: f32,
    img_px: f32,
    p: Palette,
) -> Div {
    let initial = fallback_name
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "?".to_string());

    div()
        .w(px(box_px))
        .h(px(box_px))
        .flex_shrink_0()
        .rounded(px(2.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border_strong)
        .flex()
        .items_center()
        .justify_center()
        .child(match icon_img {
            Some(icon) => img(icon)
                .w(px(img_px))
                .h(px(img_px))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(p.text_secondary)
                .child(initial)
                .into_any_element(),
        })
}

fn outcome_pill_style(outcome: &RunOutcome, p: Palette) -> (&'static str, Rgba, Rgba, Rgba) {
    match outcome {
        RunOutcome::Victory { .. } => ("WIN", p.success, p.success_soft, p.success),
        RunOutcome::Defeat { .. } => ("DEFEAT", p.danger, p.danger_soft, p.danger),
        RunOutcome::Reset => ("RESET", p.neutral, p.neutral_soft, p.border_strong),
    }
}

fn format_half_hearts(half: u8) -> String {
    if half % 2 == 0 {
        format!("{}", half / 2)
    } else {
        format!("{}.5", half / 2)
    }
}

fn format_hearts_summary(stats: &RunStatsSnapshot) -> String {
    let mut parts = Vec::new();
    if stats.max_red_hearts > 0 {
        parts.push(format!(
            "{}/{}红",
            format_half_hearts(stats.red_hearts),
            format_half_hearts(stats.max_red_hearts)
        ));
    }
    if stats.soul_hearts > 0 {
        parts.push(format!("{}魂", format_half_hearts(stats.soul_hearts)));
    }
    if stats.black_hearts > 0 {
        parts.push(format!("{}黑", format_half_hearts(stats.black_hearts)));
    }
    if stats.bone_hearts > 0 {
        parts.push(format!("{}骨", stats.bone_hearts));
    }
    if stats.rotten_hearts > 0 {
        parts.push(format!("{}腐", stats.rotten_hearts));
    }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(" + ")
    }
}
