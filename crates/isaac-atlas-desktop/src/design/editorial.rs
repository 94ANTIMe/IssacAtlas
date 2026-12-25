//! Editorial & Fluid Graphic Components（P3R 图形张力 × 新瑞士排版 × 连续曲线几何）：
//! - 取消高频直线框壁，改用开放排版重心、有机贝塞尔曲线、数学函数图与环形概率仪表。

use gpui_kit::{prelude::*, *};

use crate::design::{
    tabular_nums,
    tokens::{radius, space, type_scale, EditorialTokens, FONT_MONO},
};
use crate::style::Palette;

/// 轻盈无黑框的编目索引号（圆角柔和色块或纯等宽强调字）。
pub fn index_number(p: Palette, code: impl Into<SharedString>, inverted: bool) -> Div {
    let et = EditorialTokens::from_palette(p);
    div()
        .px(px(6.))
        .py(px(2.))
        .rounded(radius::COMPACT)
        .bg(if inverted {
            et.accent_primary
        } else {
            p.accent_soft
        })
        .font_family(FONT_MONO)
        .font_features(tabular_nums())
        .text_size(type_scale::MONO_SM)
        .font_weight(FontWeight::BOLD)
        .text_color(if inverted {
            p.on_accent
        } else {
            et.accent_primary
        })
        .whitespace_nowrap()
        .child(code.into())
}

/// 开放式分区标题（无底线黑墙，靠字阶对比与负空间建立层级）。
pub fn section_marker(
    p: Palette,
    code: impl Into<SharedString>,
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
) -> Div {
    let et = EditorialTokens::from_palette(p);
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_baseline()
        .gap(space::S2)
        .pb(px(4.))
        .child(
            div()
                .font_family(FONT_MONO)
                .font_features(tabular_nums())
                .text_size(type_scale::MONO_SM)
                .font_weight(FontWeight::BOLD)
                .text_color(et.accent_primary)
                .child(code.into()),
        )
        .child(
            div()
                .text_size(type_scale::H2)
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(title.into()),
        )
        .when_some(subtitle, |el, sub| {
            el.child(
                div()
                    .ml_auto()
                    .font_family(FONT_MONO)
                    .font_features(tabular_nums())
                    .text_size(type_scale::CAPTION)
                    .text_color(p.text_muted)
                    .child(sub),
            )
        })
}

/// 开放式页首大标题（直接落在连续画布上，无外框）。
pub fn display_heading(
    p: Palette,
    index: impl Into<SharedString>,
    title: impl Into<SharedString>,
    kicker: impl Into<SharedString>,
) -> Div {
    let et = EditorialTokens::from_palette(p);
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(space::S2)
                .child(
                    div()
                        .w(px(7.))
                        .h(px(7.))
                        .rounded(radius::DOT)
                        .bg(et.accent_primary),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(type_scale::MONO_SM)
                        .font_weight(FontWeight::BOLD)
                        .text_color(et.accent_primary)
                        .child(format!("{} // {}", index.into(), kicker.into())),
                ),
        )
        .child(
            div()
                .text_size(type_scale::DISPLAY)
                .font_weight(FontWeight::BOLD)
                .line_height(relative(1.06))
                .text_color(p.text)
                .child(title.into()),
        )
}

/// 54–60px 超大等宽主指标锚点（直接承载视觉焦点）。
pub fn oversized_metric(
    p: Palette,
    value: impl Into<SharedString>,
    unit: impl Into<SharedString>,
    caption: impl Into<SharedString>,
    narrow: bool,
) -> Div {
    let et = EditorialTokens::from_palette(p);
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap(px(4.))
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .font_features(tabular_nums())
                        .text_size(if narrow {
                            type_scale::HERO_METRIC_NARROW
                        } else {
                            type_scale::HERO_METRIC
                        })
                        .font_weight(FontWeight::BOLD)
                        .line_height(relative(0.95))
                        .text_color(et.ink)
                        .child(value.into()),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .font_features(tabular_nums())
                        .text_size(type_scale::H1)
                        .font_weight(FontWeight::BOLD)
                        .text_color(et.accent_primary)
                        .child(unit.into()),
                ),
        )
        .child(
            div()
                .text_size(type_scale::CAPTION)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text_secondary)
                .child(caption.into()),
        )
}

/// 极轻短引导线（取代满屏贯穿黑线）。
pub fn graphic_divider(p: Palette) -> Div {
    let et = EditorialTokens::from_palette(p);
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(space::S2)
        .child(
            div()
                .w(px(32.))
                .h(px(3.))
                .rounded(radius::DOT)
                .bg(et.accent_primary)
                .flex_shrink_0(),
        )
        .child(div().flex_1().h(px(1.)).bg(et.soft_rule))
}

/// 柔性开放式区块容器（无描边，仅借柔和纸面色阶与大圆角界定空间）。
pub fn editorial_block(p: Palette) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(p.card)
        .rounded(radius::PANEL)
        .text_color(p.text)
}

/// P3R × Fluid Editorial 大型有机曲线背景构图（局部出血裁切，用于总览头部与下一局任务简报）。
pub fn fluid_hero_sweep(primary: Rgba, secondary: Rgba) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width).max(1.0);
            let h = f32::from(bounds.size.height).max(1.0);

            // 背景大弧面 1（从右上流畅切向中下，局部出血裁切）
            let mut pb1 = PathBuilder::fill();
            pb1.move_to(point(px(x0 + w * 0.56), px(y0)));
            pb1.line_to(point(px(x0 + w), px(y0)));
            pb1.line_to(point(px(x0 + w), px(y0 + h)));
            pb1.line_to(point(px(x0 + w * 0.36), px(y0 + h)));
            pb1.cubic_bezier_to(
                point(px(x0 + w * 0.56), px(y0)),
                point(px(x0 + w * 0.42), px(y0 + h * 0.62)),
                point(px(x0 + w * 0.44), px(y0 + h * 0.18)),
            );
            pb1.close();
            if let Ok(path) = pb1.build() {
                window.paint_path(path, secondary);
            }

            // 前景斜掠曲线带 2（表达 P3R 动态势能）
            let mut pb2 = PathBuilder::fill();
            pb2.move_to(point(px(x0 + w * 0.72), px(y0)));
            pb2.line_to(point(px(x0 + w), px(y0)));
            pb2.line_to(point(px(x0 + w), px(y0 + h * 0.86)));
            pb2.cubic_bezier_to(
                point(px(x0 + w * 0.72), px(y0)),
                point(px(x0 + w * 0.80), px(y0 + h * 0.65)),
                point(px(x0 + w * 0.66), px(y0 + h * 0.25)),
            );
            pb2.close();
            if let Ok(path) = pb2.build() {
                window.paint_path(path, primary);
            }
        },
    )
    .absolute()
    .inset_0()
}

/// 兼容旧名：柔性流体斜掠徽饰（无生硬尖角，平滑曲线过渡）。
pub fn diagonal_accent(color: Rgba, width_px: f32, height_px: f32) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width).max(1.0);
            let h = f32::from(bounds.size.height).max(1.0);
            let mut pb = PathBuilder::fill();
            pb.move_to(point(px(x0 + w * 0.28), px(y0)));
            pb.line_to(point(px(x0 + w), px(y0)));
            pb.line_to(point(px(x0 + w * 0.76), px(y0 + h)));
            pb.line_to(point(px(x0), px(y0 + h)));
            pb.cubic_bezier_to(
                point(px(x0 + w * 0.28), px(y0)),
                point(px(x0 + w * 0.08), px(y0 + h * 0.55)),
                point(px(x0 + w * 0.14), px(y0 + h * 0.18)),
            );
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(width_px))
    .h(px(height_px))
    .flex_shrink_0()
}

/// 实验室真实数学函数曲线画布（伤害递减开方曲线 / 射速 5.0 软上限曲线）。
/// `samples`: 归一化 `(t_x in 0..=1, t_y in 0..=1)` 曲线点列；
/// `marker`: 当前输入参数的精确工作点 `(mx, my)`；
/// `threshold_y`: 可选真实机制阈值水平线（例如射速软上限 `5.0/s`）。
pub fn math_curve_plot(
    p: Palette,
    samples: Vec<(f32, f32)>,
    marker: (f32, f32),
    threshold_y: Option<f32>,
    accent: Rgba,
    height_px: f32,
) -> impl IntoElement {
    let et = EditorialTokens::from_palette(p);
    let fill_col = Rgba {
        r: accent.r,
        g: accent.g,
        b: accent.b,
        a: 0.16,
    };
    let halo_col = Rgba {
        r: accent.r,
        g: accent.g,
        b: accent.b,
        a: 0.26,
    };
    let grid_col = et.soft_rule;
    let thresh_col = p.warning;

    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let x0 = f32::from(bounds.origin.x) + 10.0;
            let y0 = f32::from(bounds.origin.y) + 10.0;
            let w = (f32::from(bounds.size.width) - 20.0).max(20.0);
            let h = (f32::from(bounds.size.height) - 20.0).max(20.0);
            let px_x = |t: f32| x0 + t.clamp(0.0, 1.0) * w;
            let px_y = |t: f32| y0 + (1.0 - t.clamp(0.0, 1.0)) * h;

            // 极淡参考底轴（仅底边与中线，隐藏视觉网格）
            let mut axis = PathBuilder::stroke(px(1.0));
            axis.move_to(point(px(x0), px(y0 + h)));
            axis.line_to(point(px(x0 + w), px(y0 + h)));
            axis.move_to(point(px(x0), px(y0 + h * 0.5)));
            axis.line_to(point(px(x0 + w), px(y0 + h * 0.5)));
            if let Ok(path) = axis.build() {
                window.paint_path(path, grid_col);
            }

            // 可选机制软上限参考线
            if let Some(ty) = threshold_y {
                let yy = px_y(ty);
                let mut dash = PathBuilder::stroke(px(1.4));
                let mut cur = x0;
                while cur < x0 + w {
                    dash.move_to(point(px(cur), px(yy)));
                    dash.line_to(point(px((cur + 7.0).min(x0 + w)), px(yy)));
                    cur += 12.0;
                }
                if let Ok(path) = dash.build() {
                    window.paint_path(path, thresh_col);
                }
            }

            if samples.len() >= 2 {
                // 曲线下方柔和面积填充
                let mut area = PathBuilder::fill();
                area.move_to(point(px(px_x(samples[0].0)), px(y0 + h)));
                for &(sx, sy) in &samples {
                    area.line_to(point(px(px_x(sx)), px(px_y(sy))));
                }
                if let Some(&(lx, _)) = samples.last() {
                    area.line_to(point(px(px_x(lx)), px(y0 + h)));
                }
                area.close();
                if let Ok(path) = area.build() {
                    window.paint_path(path, fill_col);
                }

                // 曲线主体折线平滑描边
                let mut stroke = PathBuilder::stroke(px(2.4));
                stroke.move_to(point(px(px_x(samples[0].0)), px(px_y(samples[0].1))));
                for &(sx, sy) in samples.iter().skip(1) {
                    stroke.line_to(point(px(px_x(sx)), px(px_y(sy))));
                }
                if let Ok(path) = stroke.build() {
                    window.paint_path(path, accent);
                }
            }

            // 当前工作点垂直引导与发光圆形标记
            let mx = px_x(marker.0);
            let my = px_y(marker.1);
            let mut drop = PathBuilder::stroke(px(1.2));
            drop.move_to(point(px(mx), px(my)));
            drop.line_to(point(px(mx), px(y0 + h)));
            if let Ok(path) = drop.build() {
                window.paint_path(path, halo_col);
            }

            // 外光环与实心圆点（多边形逼近圆形）
            for (r, col) in [(8.5_f32, halo_col), (4.2_f32, accent)] {
                let mut circle = PathBuilder::fill();
                let segs = 20;
                for i in 0..segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let pt = point(px(mx + r * a.cos()), px(my + r * a.sin()));
                    if i == 0 {
                        circle.move_to(pt);
                    } else {
                        circle.line_to(pt);
                    }
                }
                circle.close();
                if let Ok(path) = circle.build() {
                    window.paint_path(path, col);
                }
            }
        },
    )
    .w_full()
    .h(px(height_px))
}

/// 真实 0%–100% 环形概率仪表（用于交易房/星象房/幸运触发主概率）。
pub fn probability_ring_gauge(
    p: Palette,
    pct: f32,
    accent: Rgba,
    size_px: f32,
) -> impl IntoElement {
    let clamped = pct.clamp(0.0, 100.0);
    let track = p.card_alt;
    let label_str = format!("{clamped:.1}%");

    div()
        .relative()
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, _, window, _cx| {
                    let cx_p = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
                    let cy_p = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
                    let r = (f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.5)
                        - 6.0;
                    if r <= 4.0 {
                        return;
                    }
                    let start = -std::f32::consts::FRAC_PI_2;
                    let steps = 48usize;

                    // 完整底环
                    let mut bg_ring = PathBuilder::stroke(px(6.0));
                    for i in 0..=steps {
                        let a = start + (i as f32 / steps as f32) * std::f32::consts::TAU;
                        let pt = point(px(cx_p + r * a.cos()), px(cy_p + r * a.sin()));
                        if i == 0 {
                            bg_ring.move_to(pt);
                        } else {
                            bg_ring.line_to(pt);
                        }
                    }
                    if let Ok(path) = bg_ring.build() {
                        window.paint_path(path, track);
                    }

                    // 实际概率弧
                    let arc_steps = ((clamped / 100.0) * steps as f32).round() as usize;
                    if arc_steps >= 1 {
                        let mut fg_ring = PathBuilder::stroke(px(6.5));
                        for i in 0..=arc_steps {
                            let a = start + (i as f32 / steps as f32) * std::f32::consts::TAU;
                            let pt = point(px(cx_p + r * a.cos()), px(cy_p + r * a.sin()));
                            if i == 0 {
                                fg_ring.move_to(pt);
                            } else {
                                fg_ring.line_to(pt);
                            }
                        }
                        if let Ok(path) = fg_ring.build() {
                            window.paint_path(path, accent);
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .font_family(FONT_MONO)
                .font_features(tabular_nums())
                .text_size(px(14.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(label_str),
        )
}

// ============================================================================
// 语义化富文本分层引擎（颜色 / 字号 / 字重 / 标红 / 标绿 差异化）
// ============================================================================

/// 判断一条效果/规则语义是否属于「削弱敌人」或「降低自身受到的伤害」（属于玩家正向增益，不应标红）。
fn is_defensive_or_enemy_debuff(t: &str) -> bool {
    let weakens_enemy = (t.contains("敌人") || t.contains("怪物") || t.contains("首领"))
        && (t.contains("减速") || t.contains("降至") || t.contains("降低") || t.contains("减少") || t.contains("变慢"));
    let reduces_incoming_dmg = t.contains("降低为半心")
        || t.contains("降为半心")
        || t.contains("大多数伤害降低")
        || (t.contains("受到的伤害") && (t.contains("降低") || t.contains("减少") || t.contains("降至") || t.contains("减半")));
    weakens_enemy || reduces_incoming_dmg
}

/// 判断一条效果/规则语义是否包含负面惩罚、削弱、互斥或冲突代价。
pub fn is_negative_clause(s: &str) -> bool {
    let t = s.trim();
    if is_defensive_or_enemy_debuff(t) {
        return false;
    }
    t.contains('↓')
        || t.contains("降低")
        || t.contains("降至")
        || t.contains("降为")
        || t.contains("减少")
        || t.contains("扣除")
        || t.contains("失去")
        || t.contains("自伤")
        || t.contains("变慢")
        || t.contains("互斥")
        || t.contains("不叠加")
        || t.contains("冲突")
        || t.contains("覆盖")
        || t.contains("失效")
        || t.contains("无效")
        || t.contains("清零")
        || t.contains("归零")
        || t.contains("射速-")
        || t.contains("伤害-")
        || t.contains("移速-")
        || t.contains("幸运-")
        || t.contains("射程-")
        || t.contains("x0.")
        || t.contains("×0.")
        || t.contains("减半")
}

/// 判断一条效果/规则语义是否属于核心正向增益或高收益防御/恢复亮点。
pub fn is_positive_clause(s: &str) -> bool {
    let t = s.trim();
    !is_negative_clause(t)
        && (is_defensive_or_enemy_debuff(t)
            || t.contains('↑')
            || t.contains('+')
            || t.contains("免疫")
            || t.contains("飞行")
            || t.contains("护盾")
            || t.contains("阻挡")
            || t.contains("治疗")
            || t.contains("穿透")
            || t.contains("追踪")
            || t.contains("满血")
            || t.contains("复活")
            || t.contains("翻倍")
            || t.contains("回满")
            || t.contains("修正x")
            || t.contains("修正×")
            || t.contains("已达上限")
            || t.contains("收益更高"))
}

/// 判断一条效果语义是否属于核心武器形态变化、高倍率伤害或主动核心机制（应以醒目主色/蓝金高亮）。
pub fn is_core_mechanic_clause(s: &str) -> bool {
    let t = s.trim();
    !is_negative_clause(t)
        && (t.contains("激光")
            || t.contains("菜刀")
            || t.contains("炸弹")
            || t.contains("导弹")
            || t.contains("同时发射")
            || t.contains("双发")
            || t.contains("三发")
            || t.contains("四发")
            || t.contains("角色伤害")
            || t.contains("上限")
            || t.contains("蓄力")
            || t.contains("取代")
            || t.contains("改为")
            || t.contains("瞄准")
            || t.contains("十字准星")
            || t.contains("重置")
            || t.contains("召唤")
            || t.contains("生成")
            || t.contains("传送")
            || t.contains("无敌")
            || t.contains("变身")
            || t.contains("分裂")
            || t.contains("反弹")
            || t.contains("电弧")
            || t.contains("燃烧")
            || t.contains("中毒")
            || t.contains("流血")
            || t.contains("魅惑")
            || t.contains("减速")
            || t.contains("冻结")
            || t.contains("石化")
            || t.contains("额外")
            || t.contains("黑心")
            || t.contains("魂心")
            || t.contains("红心")
            || t.contains("宝箱")
            || t.contains("天使")
            || t.contains("恶魔")
            || t.contains("x")
            || t.contains('×')
            || t.contains('%'))
}

/// 将组合长句按「 伤害 」拆成独立高亮子句（如「泪弹由激光取代 伤害 在0.63秒内造成9x角色伤害」）。
fn split_effect_clauses(clean: &str) -> Vec<String> {
    if let Some(pos) = clean.find(" 伤害 ") {
        let left = clean[..pos].trim();
        let right = clean[pos + " 伤害 ".len()..].trim();
        let mut out = Vec::new();
        if !left.is_empty() {
            out.push(left.to_string());
        }
        if !right.is_empty() {
            out.push(format!("伤害 · {right}"));
        }
        if !out.is_empty() {
            return out;
        }
    }
    vec![clean.to_string()]
}

/// 百科道具效果富文本块：区分正向增益（绿）、核心机制/倍率（橙/蓝高亮）、负面代价（红字红底高亮）与次要说明。
pub fn semantic_effect_block(p: Palette, effect_zh: &str, skip_type_line: bool) -> Div {
    let et = EditorialTokens::from_palette(p);
    let mut wrap = div().w_full().flex().flex_col().gap(px(5.));

    for raw in effect_zh.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("类型：") || trimmed.starts_with("类型:") {
            if !skip_type_line {
                wrap = wrap.child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .child(trimmed.to_string()),
                );
            }
            continue;
        }

        let clean = trimmed
            .trim_start_matches(['•', '·', '-', '*', ' '])
            .trim();
        if clean.is_empty() {
            continue;
        }

        for sub in split_effect_clauses(clean) {
            let clause = sub.as_str();
            if is_negative_clause(clause) {
                // 1. 负面减益 / 惩罚 / 伤害降低条款：醒目标红 + 柔红底条
                let body = clause.trim_start_matches('↓').trim();
                wrap = wrap.child(
                    div()
                        .w_full()
                        .px(px(9.))
                        .py(px(4.5))
                        .rounded(px(8.))
                        .bg(p.danger_soft)
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(6.))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(12.5))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_color(p.danger)
                                .flex_shrink_0()
                                .child("↓"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.danger)
                                .line_height(relative(1.42))
                                .child(body.to_string()),
                        ),
                );
            } else if is_positive_clause(clause) {
                // 2. 正向属性 / 防御 / 恢复增益：翠绿指示 + 加粗绿字柔底
                let body = clause.trim_start_matches('↑').trim();
                wrap = wrap.child(
                    div()
                        .w_full()
                        .px(px(9.))
                        .py(px(4.5))
                        .rounded(px(8.))
                        .bg(p.success_soft)
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(6.))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(12.5))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_color(p.success)
                                .flex_shrink_0()
                                .child(if clause.starts_with('↑') { "↑" } else { "+" }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.success)
                                .line_height(relative(1.42))
                                .child(body.to_string()),
                        ),
                );
            } else if is_core_mechanic_clause(clause) {
                // 3. 核心攻击形态 / 高倍率伤害 / 主动核心机制：主橙或阿特拉斯蓝高亮条
                let is_dmg_mult = clause.contains("伤害")
                    || clause.contains("上限")
                    || clause.contains("激光")
                    || clause.contains("菜刀")
                    || clause.contains("炸弹")
                    || clause.contains("导弹");
                let fg = if is_dmg_mult { et.accent_primary } else { p.info };
                let bg = if is_dmg_mult { p.accent_soft } else { p.info_soft };
                wrap = wrap.child(
                    div()
                        .w_full()
                        .px(px(9.))
                        .py(px(4.5))
                        .rounded(px(8.))
                        .bg(bg)
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_color(fg)
                                .flex_shrink_0()
                                .child("★"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(fg)
                                .line_height(relative(1.44))
                                .child(clause.to_string()),
                        ),
                );
            } else {
                // 4. 次要补充说明：清晰正文字重 + 细圆点引导
                wrap = wrap.child(
                    div()
                        .w_full()
                        .px(px(6.))
                        .py(px(2.))
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(7.))
                        .child(
                            div()
                                .mt(px(6.))
                                .size(px(5.))
                                .rounded(px(999.))
                                .flex_shrink_0()
                                .bg(p.text_muted),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_secondary)
                                .line_height(relative(1.48))
                                .child(clause.to_string()),
                        ),
                );
            }
        }
    }

    wrap
}

/// 机制与取舍（MECHANICS）语义高亮块：按分句识别互斥/代价（标红）与高收益提示（加粗强调）。
pub fn semantic_mechanics_callout(p: Palette, note_zh: &str) -> Div {
    let et = EditorialTokens::from_palette(p);
    let mut sentences = div().flex_1().min_w_0().flex().flex_col().gap(px(4.));

    for seg in note_zh
        .split(['；', '。', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let neg = is_negative_clause(seg)
            || seg.contains("注意")
            || seg.contains("仅生效一次")
            || seg.contains("代价")
            || seg.contains("缺点")
            || seg.contains("以免");
        let pos = !neg
            && (seg.contains("收益更高")
                || seg.contains("极适合")
                || seg.contains("必拿")
                || seg.contains("核心")
                || seg.contains("叠加")
                || seg.contains("正常累加"));
        sentences = sentences.child(
            div()
                .text_size(px(12.5))
                .line_height(relative(1.5))
                .font_weight(if neg || pos {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if neg {
                    p.danger
                } else if pos {
                    p.text
                } else {
                    p.text_secondary
                })
                .child(format!("{seg}。")),
        );
    }

    div()
        .w_full()
        .p(space::S3)
        .rounded(px(12.))
        .bg(p.card_alt)
        .flex()
        .flex_row()
        .items_stretch()
        .gap(px(10.))
        .child(
            div()
                .w(px(3.))
                .rounded(px(2.))
                .flex_shrink_0()
                .bg(et.accent_primary),
        )
        .child(sentences)
}

/// 百科索引列表单行语义摘要（严格单行无换行，杜绝行间文字重叠，↑绿 / ★核心橙蓝 / ↓红 全重点高亮）。
pub fn semantic_inline_effect_row(p: Palette, effect_zh: &str) -> Div {
    let et = EditorialTokens::from_palette(p);
    let mut row_el = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.));

    let mut shown = 0usize;
    for raw in effect_zh.lines() {
        let t = raw.trim();
        if t.is_empty() || t.starts_with("类型：") || t.starts_with("类型:") {
            continue;
        }
        let clean = t.trim_start_matches(['•', '·', '-', '*', ' ']).trim();
        if clean.is_empty() {
            continue;
        }
        for sub in split_effect_clauses(clean) {
            if shown >= 3 {
                break;
            }
            let clause = sub.as_str();
            let clipped: String = if clause.chars().count() > 26 {
                format!("{}…", clause.chars().take(25).collect::<String>())
            } else {
                clause.to_string()
            };
            let (fg, bg_opt, weight) = if is_negative_clause(clause) {
                (p.danger, Some(p.danger_soft), FontWeight::BOLD)
            } else if is_positive_clause(clause) {
                (p.success, Some(p.success_soft), FontWeight::BOLD)
            } else if is_core_mechanic_clause(clause) {
                let is_dmg_mult = clause.contains("伤害")
                    || clause.contains("上限")
                    || clause.contains("激光")
                    || clause.contains("菜刀")
                    || clause.contains("炸弹")
                    || clause.contains("导弹");
                if is_dmg_mult {
                    (et.accent_primary, Some(p.accent_soft), FontWeight::BOLD)
                } else {
                    (p.info, Some(p.info_soft), FontWeight::BOLD)
                }
            } else {
                (p.text_secondary, None, FontWeight::MEDIUM)
            };
            let mut chip = div()
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(px(11.5))
                .font_weight(weight)
                .text_color(fg)
                .child(clipped);
            if let Some(bg) = bg_opt {
                chip = chip.px(px(6.5)).py(px(2.)).rounded(px(6.)).bg(bg);
            }
            row_el = row_el.child(chip);
            shown += 1;
        }
        if shown >= 3 {
            break;
        }
    }

    row_el
}

/// 道具实验室计算报告富文本渲染器：结构化分级（标题 / 小节 / 最终结论 / 编号条目 / 百分比色彩 / 警示标红）。
pub fn semantic_lab_report(p: Palette, lines: &[&str]) -> Div {
    let et = EditorialTokens::from_palette(p);
    let mut wrap = div()
        .w_full()
        .p(space::S4)
        .rounded(px(16.))
        .bg(p.card_alt)
        .flex()
        .flex_col()
        .gap(px(5.));

    for &raw in lines {
        let text = raw.trim();
        if text.is_empty() {
            continue;
        }

        // 1. 顶级报告标题 【...】
        if text.starts_with('【') || text.starts_with("===") {
            let clean_title = text.trim_matches(['【', '】', '=', ' ']);
            wrap = wrap.child(
                div()
                    .pb(px(4.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(4.))
                            .h(px(16.))
                            .rounded(px(2.))
                            .bg(et.accent_primary),
                    )
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child(clean_title.to_string()),
                    ),
            );
            continue;
        }

        // 2. 最终结果 / 核心结论行：放大字号 + 突出主题色块
        if text.starts_with("最终")
            || text.starts_with("总计")
            || text.contains("最终有效")
            || text.contains("最终射速")
            || text.starts_with("• 总交易门开启概率")
            || text.starts_with("• 恶魔房显示概率")
            || text.starts_with("• 天使房显示概率")
        {
            let is_devil = text.contains("恶魔房");
            let is_angel = text.contains("天使房");
            let accent_col = if is_devil {
                p.danger
            } else if is_angel {
                p.info
            } else {
                et.accent_primary
            };
            wrap = wrap.child(
                div()
                    .my(px(2.))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(9.))
                    .bg(p.card)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .child(div().size(px(6.)).rounded(px(999.)).bg(accent_col))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(FONT_MONO)
                            .font_features(tabular_nums())
                            .text_size(px(13.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent_col)
                            .child(text.trim_start_matches(['•', ' ']).to_string()),
                    ),
            );
            continue;
        }

        // 3. 编号条目行，如 `[ 1] 严厉的爱（Tough Love）：约 20.00%｜公式 ...｜距上限还差 4.00 幸运`
        if text.starts_with('[') && text.contains(']') && (text.contains('|') || text.contains('｜')) {
            if let Some(close_br) = text.find(']') {
                let idx_tag = &text[..=close_br];
                let rest = text[close_br + 1..].trim();
                let parts: Vec<&str> = rest.split(['|', '｜']).map(str::trim).collect();
                let first_seg = parts.first().copied().unwrap_or("");
                let (item_title, metric_val) = if let Some(pos) = first_seg.find('：').or_else(|| first_seg.find(':')) {
                    let sep_len = if first_seg[pos..].starts_with('：') { '：'.len_utf8() } else { 1 };
                    (first_seg[..pos].trim(), first_seg[pos + sep_len..].trim())
                } else {
                    (first_seg, "")
                };
                let (zh_name, en_name) = if let Some(lp) = item_title.find('（').or_else(|| item_title.find('(')) {
                    (item_title[..lp].trim(), item_title[lp..].trim())
                } else {
                    (item_title, "")
                };

                // 根据数值区间区分主读数颜色
                let pct_num: Option<f32> = metric_val
                    .find('%')
                    .and_then(|pi| {
                        metric_val[..pi]
                            .chars()
                            .rev()
                            .take_while(|c| c.is_ascii_digit() || *c == '.')
                            .collect::<String>()
                            .chars()
                            .rev()
                            .collect::<String>()
                            .parse::<f32>()
                            .ok()
                    });
                let metric_col = match pct_num {
                    Some(v) if v >= 50.0 => p.success,
                    Some(v) if v >= 18.0 => et.accent_primary,
                    Some(v) if v > 0.0 => p.info,
                    Some(_) => p.danger,
                    None => et.accent_primary,
                };

                let mut entry = div()
                    .w_full()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(9.))
                    .bg(p.card)
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(et.accent_primary)
                            .child(idx_tag.to_string()),
                    )
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child(zh_name.to_string()),
                    );

                if !en_name.is_empty() {
                    entry = entry.child(
                        div()
                            .text_size(px(11.))
                            .text_color(p.text_muted)
                            .child(en_name.to_string()),
                    );
                }

                if !metric_val.is_empty() {
                    entry = entry.child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(if pct_num.is_some_and(|v| v >= 50.0) {
                                p.success_soft
                            } else if pct_num.is_some_and(|v| v >= 18.0) {
                                p.accent_soft
                            } else {
                                p.info_soft
                            })
                            .font_family(FONT_MONO)
                            .font_features(tabular_nums())
                            .text_size(px(12.5))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(metric_col)
                            .child(metric_val.to_string()),
                    );
                }

                for &seg in parts.iter().skip(1) {
                    if seg.contains("已达上限") {
                        entry = entry.child(
                            div()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(5.))
                                .bg(p.success_soft)
                                .text_size(px(11.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.success)
                                .child(seg.to_string()),
                        );
                    } else if seg.contains("距上限") {
                        entry = entry.child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.warning)
                                .child(seg.to_string()),
                        );
                    } else if seg.contains("不受幸运影响") || seg.contains("固定") || is_negative_clause(seg) {
                        entry = entry.child(
                            div()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(5.))
                                .bg(p.danger_soft)
                                .text_size(px(11.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.danger)
                                .child(seg.to_string()),
                        );
                    } else {
                        entry = entry.child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(11.))
                                .text_color(p.text_muted)
                                .child(seg.to_string()),
                        );
                    }
                }

                wrap = wrap.child(entry);
                continue;
            }
        }

        // 4. 分节标题行（一、/ 二、/ 适用范围 / 输入条件 / 分步计算 / 全部内置...）
        let is_section = text.starts_with("一、")
            || text.starts_with("二、")
            || text.starts_with("三、")
            || text.starts_with("四、")
            || text.starts_with("五、")
            || text.starts_with("输入条件")
            || text.starts_with("计算公式")
            || text.starts_with("分步计算")
            || text.starts_with("适用范围")
            || text.starts_with("全部内置")
            || text.starts_with("其他常用")
            || text.starts_with("充能模式");
        if is_section {
            wrap = wrap.child(
                div()
                    .pt(px(6.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if text.starts_with("适用范围") || text.starts_with("其他常用") {
                        p.info
                    } else {
                        p.text
                    })
                    .child(text.to_string()),
            );
            continue;
        }

        // 5. 互斥 / 冲突 / 负面警示条款（标红加粗）
        if is_negative_clause(text) || text.contains("特例") || text.contains("不纳入") {
            wrap = wrap.child(
                div()
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(px(6.))
                    .bg(p.danger_soft)
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.danger)
                    .line_height(relative(1.45))
                    .child(text.to_string()),
            );
            continue;
        }

        // 6. 分步计算 / 公式等宽行
        if text.starts_with("公式")
            || text.starts_with("代入")
            || text.starts_with("Effective")
            || text.chars().next().is_some_and(|c| c.is_ascii_digit())
        {
            wrap = wrap.child(
                div()
                    .pl(px(6.))
                    .font_family(FONT_MONO)
                    .font_features(tabular_nums())
                    .text_size(px(12.))
                    .text_color(p.text)
                    .line_height(relative(1.45))
                    .child(text.to_string()),
            );
            continue;
        }

        // 7. 常规补充说明行
        wrap = wrap.child(
            div()
                .text_size(px(12.))
                .text_color(p.text_secondary)
                .line_height(relative(1.48))
                .child(text.to_string()),
        );
    }

    wrap
}
