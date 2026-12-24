//! MotionHarness `CzC8bNie`（Vektor / Pilot 精密工作台）视觉动效与纯绘制层组件。
//!
//! 性能与稳定原则（v0.4.0）：
//! - 彻底消除 `.mt()` 等引发布局重排（Taffy reflow）的 60fps 动画，所有入场与扫光均在绘制阶段完成；
//! - 包裹容器严格保留 `.h_full()`，确保所有双列/多列 `items_stretch()` 行严丝合缝等高，不产生断层留白；
//! - 为卡片提供 `CzC8bNie` 标志性的 1px 顶部微光沿（`vektor_top_rim`）与等宽状态徽章（`vektor_status_pill`）。

use std::time::Duration;

use gpui_kit::{prelude::*, *};

/// 临界阻尼平滑曲线（damping = 1.0，无过冲、顺滑落定）。
pub fn apple_spring_critical(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let omega = 8.5_f32;
    let raw = 1.0 - (1.0 + omega * t) * (-omega * t).exp();
    let end = 1.0 - (1.0 + omega) * (-omega).exp();
    (raw / end).clamp(0.0, 1.0)
}

/// 轻动量曲线（供微光沿扫动节拍使用）。
pub fn apple_spring_momentum(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let damping = 0.88_f32;
    let omega = 9.2_f32;
    let wd = omega * (1.0 - damping * damping).sqrt();
    let decay = (-damping * omega * t).exp();
    let raw = 1.0 - decay * ((wd * t).cos() + (damping * omega / wd) * (wd * t).sin());
    let end_decay = (-damping * omega).exp();
    let end = 1.0 - end_decay * (wd.cos() + (damping * omega / wd) * wd.sin());
    (raw / end).clamp(0.0, 1.0)
}

/// 绘制 `CzC8bNie` 标志性的 1px 顶部微光沿（静息常亮柔和镜面边线 + 入场期间从左至右的扫光脉冲）。
/// 纯 GPU Canvas 绘制，零 Taffy 布局重排开销。
pub fn vektor_top_rim(sweep: f32, accent: Rgba, radius: f32) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y) + 1.0;
            let w = f32::from(bounds.size.width);
            if w < 16.0 {
                return;
            }
            let inset = radius.min(w * 0.2).max(6.0);
            let span = (w - inset * 2.0).max(4.0);

            // 1. 静态微弱顶部高光丝线（CzC8bNie 卡片顶缘立体层次感）
            let mut base_pb = PathBuilder::stroke(px(1.0));
            base_pb.move_to(point(px(x0 + inset), px(y0)));
            base_pb.line_to(point(px(x0 + w - inset), px(y0)));
            let base_col = Rgba {
                r: accent.r + (1.0 - accent.r) * 0.45,
                g: accent.g + (1.0 - accent.g) * 0.45,
                b: accent.b + (1.0 - accent.b) * 0.45,
                a: 0.24,
            };
            if let Ok(path) = base_pb.build() {
                window.paint_path(path, base_col);
            }

            // 2. 入场期间 1 次短促顶部流光扫过（结束后自动静止，不消耗 GPU）
            if sweep > 0.01 && sweep < 0.99 {
                let fade = if sweep < 0.70 {
                    1.0
                } else {
                    ((1.0 - sweep) / 0.30).clamp(0.0, 1.0)
                };
                let head = sweep.min(1.0);
                let tail = (head - 0.32).max(0.0);
                let sx = x0 + inset + span * tail;
                let ex = x0 + inset + span * head;

                let mut glow_pb = PathBuilder::stroke(px(3.2));
                glow_pb.move_to(point(px(sx), px(y0)));
                glow_pb.line_to(point(px(ex), px(y0)));
                let glow_col = Rgba {
                    r: accent.r,
                    g: accent.g,
                    b: accent.b,
                    a: 0.34 * fade,
                };
                if let Ok(path) = glow_pb.build() {
                    window.paint_path(path, glow_col);
                }

                let mut core_pb = PathBuilder::stroke(px(1.5));
                core_pb.move_to(point(px(sx), px(y0)));
                core_pb.line_to(point(px(ex), px(y0)));
                let core_col = Rgba {
                    r: accent.r + (1.0 - accent.r) * 0.72,
                    g: accent.g + (1.0 - accent.g) * 0.72,
                    b: accent.b + (1.0 - accent.b) * 0.72,
                    a: 0.90 * fade,
                };
                if let Ok(path) = core_pb.build() {
                    window.paint_path(path, core_col);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

/// 兼容旧名：转发至 `vektor_top_rim`。
#[allow(dead_code)]
pub fn bento_comet_overlay(sweep: f32, accent: Rgba, radius: f32) -> impl IntoElement {
    vektor_top_rim(sweep, accent, radius)
}

/// `CzC8bNie` 精密等宽状态胶囊（`PASS / SYNC / 12ms / WIN` 视觉规范）。
pub fn vektor_status_pill(text: impl Into<SharedString>, fg: Rgba, bg: Rgba, border: Rgba) -> Div {
    div()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(6.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .whitespace_nowrap()
        .child(text.into())
}

/// 为 Bento / Inspector 卡片包裹 `CzC8bNie` 纯绘制入场动效：
/// - 保留 `.h_full()` 保证同行卡片严格等高；
/// - 零 `.mt()` 布局抖动，仅做不透明度渐亮 + 单次顶部微光沿扫过。
pub fn with_bento_entrance(
    id: impl Into<SharedString>,
    epoch: u64,
    delay_ms: u64,
    accent: Rgba,
    radius: f32,
    enable_rim: bool,
    card: Div,
) -> impl IntoElement {
    let clamped_delay = delay_ms.min(240);
    let total_ms = clamped_delay + 340;
    let delay_frac = (clamped_delay as f32) / (total_ms as f32);
    let anim_id = SharedString::from(format!("{}-ep{epoch}", id.into()));

    div()
        .relative()
        .w_full()
        .h_full()
        .min_w_0()
        .flex()
        .flex_col()
        .child(card.flex_1())
        .with_animation(
            anim_id,
            Animation::new(Duration::from_millis(total_ms)),
            move |el, raw_delta| {
                let local = if raw_delta <= delay_frac {
                    0.0
                } else {
                    ((raw_delta - delay_frac) / (1.0 - delay_frac)).clamp(0.0, 1.0)
                };
                let lit = apple_spring_critical(local);
                let sweep = apple_spring_momentum(local);
                let opacity = 0.45 + 0.55 * lit;

                el.opacity(opacity).when(enable_rim, |d| {
                    d.child(vektor_top_rim(sweep, accent, radius))
                })
            },
        )
}

/// 为居中弹窗提供纯绘制渐显动效（无布局重排，不越界）。
pub fn with_modal_entrance(id: impl Into<SharedString>, panel: Stateful<Div>) -> impl IntoElement {
    panel.with_animation(
        id.into(),
        Animation::new(Duration::from_millis(200)),
        |el, delta| {
            let alpha = apple_spring_critical((delta * 1.4).clamp(0.0, 1.0));
            el.opacity(alpha)
        },
    )
}
