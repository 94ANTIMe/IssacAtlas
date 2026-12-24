//! MotionHarness `CzC8bNie`（Vektor / Pilot 精密工作台）零重排视觉与极速过渡组件。
//!
//! 性能与稳定原则（v0.5.0）：
//! - `vektor_top_rim` 升级为纯 GPUI `div()` 1px 顶部高光丝线，彻底消除每帧 45+ 个 Canvas PathBuilder 绘制；
//! - `with_bento_entrance` 移除多卡片 60fps `with_animation` 风暴，切页瞬时利落呈现并严格保留 `.h_full()` 等高对齐；
//! - 仅单弹窗 `with_modal_entrance` 保留 140ms 纯绘制淡入过渡，零 Taffy 布局重排。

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

/// 轻动量曲线（保留向后兼容）。
#[allow(dead_code)]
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

/// 纯零开销 GPUI `div()` 1px 顶部镜面高光丝线（零 Canvas、零 PathBuilder、零每帧回调）。
pub fn vektor_top_rim(_sweep: f32, accent: Rgba, _radius: f32) -> Div {
    let rim_color = Rgba {
        r: accent.r + (1.0 - accent.r) * 0.44,
        g: accent.g + (1.0 - accent.g) * 0.44,
        b: accent.b + (1.0 - accent.b) * 0.44,
        a: 0.28,
    };

    div()
        .absolute()
        .top_0()
        .left(px(14.))
        .right(px(14.))
        .h(px(1.))
        .bg(rim_color)
}

/// 兼容旧名：转发至 `vektor_top_rim`。
#[allow(dead_code)]
pub fn bento_comet_overlay(sweep: f32, accent: Rgba, radius: f32) -> Div {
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

/// 为 Bento / Inspector 卡片包裹瞬时零风暴容器：
/// - 保留 `.h_full()` 保证同行卡片严丝合缝等高；
/// - 零 `with_animation` 多卡重绘风暴，可选叠加纯 `div` 1px 顶部微光沿。
pub fn with_bento_entrance(
    _id: impl Into<SharedString>,
    _epoch: u64,
    _delay_ms: u64,
    accent: Rgba,
    radius: f32,
    enable_rim: bool,
    card: Div,
) -> Div {
    div()
        .relative()
        .w_full()
        .h_full()
        .min_w_0()
        .flex()
        .flex_col()
        .child(card.flex_1())
        .when(enable_rim, |d| d.child(vektor_top_rim(0.0, accent, radius)))
}

/// 为居中弹窗提供 140ms 纯绘制快速淡入动效（单弹窗、无布局重排）。
pub fn with_modal_entrance(id: impl Into<SharedString>, panel: Stateful<Div>) -> impl IntoElement {
    panel.with_animation(
        id.into(),
        Animation::new(Duration::from_millis(140)),
        |el, delta| {
            let alpha = apple_spring_critical((delta * 1.35).clamp(0.0, 1.0));
            el.opacity(alpha)
        },
    )
}
