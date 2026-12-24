//! 「对局战史」(Run History & Summary Table) 精密工作台视图（IsaacAtlas v0.4.0）。
//!
//! 视觉遵循 `CzC8bNie` / Vektor Precision Workstation 规范并完整适配三套游戏房间主题
//! （羊皮纸 / 天使房 / 恶魔房）：
//! - 顶部 4 列严格等高 KPI 汇总条（`items_stretch()` + `vektor_top_rim`）；
//! - 主体无死区 Master-Detail 双栏布局：左侧 330px 可筛选滚动战史索引，右侧四段式完整对局总结表
//!   （战报头部 + 严格 2×6 结束属性矩阵 + 全道具构筑墙/饰品携带物 + 楼层与首领击杀时间轴表）。

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::input::Input;
use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{
    summarize_run_history, RunBossKill, RunFloorVisit, RunHistorySummary, RunItemEntry, RunOutcome,
    RunRecord, RunStatsSnapshot, RunTrinketEntry, UnlockableCategory,
};

use crate::app_state::RunOutcomeFilter;
use crate::motion;
use crate::platform::open_external;
use crate::run_summary_card::format_run_duration;
use crate::style::Palette;
use crate::ui::AtlasApp;

/// 渲染「对局战史」完整主视图。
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

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(14.))
        // 1. 顶部 4 列等高 KPI 汇总条
        .child(render_kpi_strip(app, &summary, p))
        // 2. 主体 Master-Detail 双栏（零死区）
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(14.))
                .child(render_left_master_panel(
                    app,
                    &filtered_runs,
                    active_run_id,
                    p,
                    cx,
                ))
                .child(match selected_run {
                    Some(run) => render_run_detail_panel(app, run, p, cx),
                    None => render_empty_detail_panel(app, p, cx),
                }),
        )
}

// ============================================================================
// 1. 顶部 KPI 汇总条（4 张严格等高卡片，items_stretch + vektor_top_rim）
// ============================================================================

fn render_kpi_strip(app: &AtlasApp, summary: &RunHistorySummary, p: Palette) -> Div {
    let epoch = app.state.motion_epoch;
    let total_all = app.state.run_history.len();

    // Card 1: 总对局数
    let card_total = div()
        .w_full()
        .p(px(14.))
        .rounded(px(14.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadows())
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_muted)
                        .child("总对局数"),
                )
                .child(motion::vektor_status_pill(
                    format!("库内 {total_all}"),
                    p.text_secondary,
                    p.card_alt,
                    p.border,
                )),
        )
        .child(
            div()
                .text_size(px(24.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(format!("{}", summary.total_runs)),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_secondary)
                .truncate()
                .child(format!(
                    "{} 胜 / {} 负 / {} 重开",
                    summary.wins, summary.defeats, summary.resets
                )),
        );

    // Card 2: 综合胜率（翡翠绿 / 琥珀金语义着重）
    let (wr_fg, wr_bg, wr_border, wr_tag) = if summary.total_runs == 0 {
        (p.warning, p.warning_soft, p.border, "待录入")
    } else if summary.win_rate >= 50.0 {
        (p.success, p.success_soft, p.success, "稳健")
    } else {
        (p.warning, p.warning_soft, p.warning, "攻坚")
    };
    let wr_ratio = (summary.win_rate / 100.0).clamp(0.0, 1.0);

    let card_winrate = div()
        .w_full()
        .p(px(14.))
        .rounded(px(14.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadows())
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_muted)
                        .child("综合胜率"),
                )
                .child(motion::vektor_status_pill(wr_tag, wr_fg, wr_bg, wr_border)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(24.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(wr_fg)
                        .child(format!("{:.1}%", summary.win_rate)),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded(px(999.))
                        .bg(p.card_alt)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(wr_ratio))
                                .rounded(px(999.))
                                .bg(wr_fg),
                        ),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_secondary)
                .truncate()
                .child(if summary.best_streak > 0 {
                    format!(
                        "最高连胜 {} 局 · 胜场 {}",
                        summary.best_streak, summary.wins
                    )
                } else {
                    format!("当前筛选胜场 {}", summary.wins)
                }),
        );

    // Card 3: 平均耗时
    let avg_dur_text = format_run_duration(summary.avg_duration_secs as u64);
    let card_duration = div()
        .w_full()
        .p(px(14.))
        .rounded(px(14.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadows())
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_muted)
                        .child("平均耗时"),
                )
                .child(motion::vektor_status_pill(
                    "MM:SS",
                    p.info,
                    p.info_soft,
                    p.info,
                )),
        )
        .child(
            div()
                .text_size(px(24.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(avg_dur_text),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_secondary)
                .truncate()
                .child(if app.state.run_hide_short_resets {
                    "已过滤 <2 分钟短时重开"
                } else {
                    "包含全部短时重开对局"
                }),
        );

    // Card 4: 累计图鉴首亮（纯静态 KPI 状态，Mod 管理统一收口至「08 数据与设置」）
    let mod_installed = app.state.mod_env.mod_installed;
    let card_first_unlocks = div()
        .w_full()
        .p(px(14.))
        .rounded(px(14.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadows())
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_muted)
                        .child("累计图鉴首亮"),
                )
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
                )),
        )
        .child(
            div()
                .text_size(px(24.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.warning)
                .whitespace_nowrap()
                .child(format!("✨ {} 件", summary.total_first_time_items)),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_secondary)
                .truncate()
                .child(if mod_installed {
                    "原生 HUD Mod 自动收录战史"
                } else {
                    "前往「08 数据与设置」管理 Mod"
                }),
        );

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_row()
        .items_stretch()
        .gap(px(12.))
        .child(div().flex_1().min_w_0().child(motion::with_bento_entrance(
            "rh-kpi-total",
            epoch,
            0,
            p.comet_accent,
            14.0,
            true,
            card_total,
        )))
        .child(div().flex_1().min_w_0().child(motion::with_bento_entrance(
            "rh-kpi-winrate",
            epoch,
            40,
            p.comet_accent,
            14.0,
            true,
            card_winrate,
        )))
        .child(div().flex_1().min_w_0().child(motion::with_bento_entrance(
            "rh-kpi-duration",
            epoch,
            80,
            p.comet_accent,
            14.0,
            true,
            card_duration,
        )))
        .child(div().flex_1().min_w_0().child(motion::with_bento_entrance(
            "rh-kpi-first-unlocks",
            epoch,
            120,
            p.comet_accent,
            14.0,
            true,
            card_first_unlocks,
        )))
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
        .w(px(330.))
        .flex_shrink_0()
        .relative()
        .rounded(px(14.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadows())
        .p(px(14.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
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
                            .rounded(px(999.))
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
                            .rounded(px(999.))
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
                            .rounded(px(10.))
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
        .p(px(10.))
        .rounded(px(10.))
        .bg(if selected {
            p.card_selected
        } else {
            p.card_alt
        })
        .border_1()
        .border_color(if selected { p.accent } else { p.border })
        .hover(|s| if selected { s } else { s.bg(p.card_hover) })
        .on_click(cx.listener(move |this, _, _w, cx| {
            this.state.selected_run_id = Some(run_id.clone());
            cx.notify();
        }))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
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
                // Row 1: 角色名 + WIN/DEFEAT/RESET 胶囊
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
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .truncate()
                                .child(run.character_name_zh.clone()),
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
        .rounded(px(14.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadows())
        .p(px(24.))
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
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
                            "开启自动化「对局战史」与终局数据总结表"
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child("IsaacAtlas 内置原生 Lua 模组（isaac_atlas_hud）并原生接入 Mod Config Menu (工坊 ID: 2494192799)。每当你通关、阵亡或重开时，模组将在零入侵的前提下自动记录结束瞬间的全套属性面板、全部拾取道具与首亮标记、饰品/卡牌、经过楼层诅咒及首领击杀时间轴，并支持一键导出出版级 PNG 对局总结长图。"),
                ),
        )
        // 三项能力亮点微卡片（items_stretch 等高）
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.))
                .child(render_guide_feature_tile(
                    "01",
                    "2×6 结束属性快照",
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
                .rounded(px(10.))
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
                        .child("在「08 数据与设置」统一管理游戏内原生 HUD 模组与战史导入"),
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
        .rounded(px(12.))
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
                .rounded(px(10.))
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
        .rounded(px(14.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadows())
        .p(px(18.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
        // PNG 导出状态提示条（如有）
        .when_some(export_banner, |col, banner| col.child(banner))
        // Section A — 战报头部
        .child(render_section_a_header(app, run, p, cx))
        .child(div().w_full().h(px(1.)).bg(p.border))
        // Section B — 结束时全属性数值矩阵（严格 2×6 均匀等宽）
        .child(render_section_b_stats_matrix(run, p))
        .child(div().w_full().h(px(1.)).bg(p.border))
        // Section C — 全道具构筑墙与饰品/携带物
        .child(render_section_c_build_wall(app, run, p, cx))
        .child(div().w_full().h(px(1.)).bg(p.border))
        // Section D — 经过楼层与击杀首领时间轴总结表
        .child(render_section_d_floors_table(app, run, p))
        // 附注（若存在）
        .when(!run.notes.trim().is_empty(), |col| {
            col.child(
                div()
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(10.))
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

/// Section B — 结束时全属性数值矩阵（严格 2 行 × 6 列均匀等宽网格，零空白）
fn render_section_b_stats_matrix(run: &RunRecord, p: Palette) -> Div {
    let s = &run.stats;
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

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        // 区块标题行（带精密编号标签 + 可选星象房概率胶囊）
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
                                .child("结束时全属性数值矩阵"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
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
        // Row 1: 严格 6 等宽列
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(8.))
                .children(
                    row1.into_iter()
                        .map(|(zh, code, val, fg)| render_stat_cell(zh, code, val, fg, p)),
                ),
        )
        // Row 2: 严格 6 等宽列
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(8.))
                .children(
                    row2.into_iter()
                        .map(|(zh, code, val, fg)| render_stat_cell(zh, code, val, fg, p)),
                ),
        )
}

fn render_stat_cell(label_zh: &str, code: &str, value: String, value_fg: Rgba, p: Palette) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .px(px(10.))
        .py(px(9.))
        .rounded(px(10.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .overflow_hidden()
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(4.))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(1.))
                .bg(p.hairline),
        )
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
                        .px(px(4.))
                        .py(px(1.))
                        .rounded(px(4.))
                        .bg(p.card)
                        .text_size(px(9.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_muted)
                        .child(code.to_string()),
                ),
        )
        .child(
            div()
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
                                .child("全道具构筑墙与饰品 / 携带物"),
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
                .rounded(px(10.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .text_xs()
                .text_color(p.text_muted)
                .child("本局未记录拾取主动或被动道具。")
        } else {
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
                        .map(|(idx, it)| render_run_item_tile(app, idx, it, p, cx)),
                )
        })
        // 底部饰品 & 口袋卡牌/胶囊凹陷条
        .child(render_accessories_bar(app, &run.trinkets, &run.pockets, p))
}

fn render_run_item_tile(
    app: &AtlasApp,
    idx: usize,
    it: &RunItemEntry,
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

    div()
        .id(SharedString::from(format!("rh-item-tile-{idx}-{item_id}")))
        .cursor_pointer()
        .w(px(144.))
        .p(px(8.))
        .rounded(px(10.))
        .bg(if is_first {
            p.card_selected
        } else {
            p.card_alt
        })
        .border_1()
        .border_color(if is_first { p.warning } else { p.border })
        .hover(|s| {
            s.bg(p.card_hover)
                .border_color(if is_first { p.warning } else { p.border_strong })
        })
        .on_click(cx.listener(move |this, _, _w, cx| {
            this.state.selected_item_id = Some(item_id);
            cx.notify();
        }))
        .flex()
        .flex_col()
        .gap(px(6.))
        // 上排：真实 PNG 图标 + 品质 & 首亮/主动标签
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
                        .rounded(px(8.))
                        .bg(p.card)
                        .border_1()
                        .border_color(if is_first { p.warning } else { p.border })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match icon_img {
                            Some(icon) => img(icon)
                                .w(px(28.))
                                .h(px(28.))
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
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(5.))
                                .bg(q_bg)
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(q_fg)
                                .child(q_label),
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
    p: Palette,
) -> Div {
    div()
        .w_full()
        .px(px(12.))
        .py(px(10.))
        .rounded(px(10.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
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
                        .rounded(px(999.))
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

/// Section D — 经过楼层与击杀首领时间轴总结表
fn render_section_d_floors_table(app: &AtlasApp, run: &RunRecord, p: Palette) -> Div {
    let total_floors = run.floors.len();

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
                                .child("经过楼层与击杀首领时间轴"),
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
        // 表格本体
        .child(
            div()
                .w_full()
                .rounded(px(10.))
                .border_1()
                .border_color(p.border)
                .overflow_hidden()
                .flex()
                .flex_col()
                // 表头
                .child(
                    div()
                        .w_full()
                        .px(px(12.))
                        .py(px(8.))
                        .bg(p.card_alt)
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .w(px(156.))
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("楼层路线"),
                        )
                        .child(
                            div()
                                .w(px(74.))
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("进入时间"),
                        )
                        .child(
                            div()
                                .w(px(152.))
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("楼层诅咒"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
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

    div()
        .w_full()
        .px(px(12.))
        .py(px(9.))
        .bg(row_bg)
        .when(!is_last, |r| r.border_b_1().border_color(p.border))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        // Col 1: 序号 + 楼层名
        .child(
            div()
                .w(px(156.))
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(7.))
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
                .w(px(74.))
                .flex_shrink_0()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_secondary)
                .child(entered_text),
        )
        // Col 3: 楼层诅咒
        .child(
            div()
                .w(px(152.))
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
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .bg(p.warning_soft)
                        .border_1()
                        .border_color(p.warning)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.warning)
                        .truncate()
                        .child(curse.to_string())
                        .into_any_element()
                }),
        )
        // Col 4: 击杀首领胶囊列表
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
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
        .rounded(px(999.))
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
        .rounded(px(10.))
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
