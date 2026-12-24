//! Apple Fluid Design 弹簧物理曲线与 BentoLightUp 彗星流光描边引擎（基于 GPUI 0.3 原生 Animation + Canvas）。

use std::time::Duration;

use gpui_kit::{prelude::*, *};

/// Apple WWDC 2018 临界阻尼弹簧曲线（damping = 1.0，无过冲、顺滑落定）。
/// `t` 归一化到 `[0.0, 1.0]`，内部映射到 0..response*2.2s 并归一化末端至 1.0。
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

/// Apple 轻动量弹簧曲线（damping ≈ 0.85，极微柔回弹，用于 Bento 卡片浮起与居中弹窗材质到达）。
pub fn apple_spring_momentum(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let damping = 0.85_f32;
    let omega = 9.5_f32;
    let wd = omega * (1.0 - damping * damping).sqrt();
    let decay = (-damping * omega * t).exp();
    let raw = 1.0 - decay * ((wd * t).cos() + (damping * omega / wd) * (wd * t).sin());
    let end_decay = (-damping * omega).exp();
    let end = 1.0 - end_decay * (wd.cos() + (damping * omega / wd) * wd.sin());
    raw / end
}

/// 沿圆角矩形周长采样点（`u` ∈ `[0, 1]`，顺时针从左上圆角末端起点绕一圈）。
fn sample_rounded_rect(bounds: Bounds<Pixels>, radius: f32, u: f32) -> Point<Pixels> {
    let x0 = f32::from(bounds.origin.x) + 1.0;
    let y0 = f32::from(bounds.origin.y) + 1.0;
    let w = (f32::from(bounds.size.width) - 2.0).max(4.0);
    let h = (f32::from(bounds.size.height) - 2.0).max(4.0);
    let r = radius.min(w * 0.45).min(h * 0.45).max(1.0);

    let top_len = (w - 2.0 * r).max(0.0);
    let right_len = (h - 2.0 * r).max(0.0);
    let arc_len = std::f32::consts::FRAC_PI_2 * r;
    let total = 2.0 * (top_len + right_len) + 4.0 * arc_len;
    let mut d = (u.rem_euclid(1.0)) * total;

    // 1. 顶边（左 -> 右）
    if d <= top_len {
        return point(px(x0 + r + d), px(y0));
    }
    d -= top_len;
    // 2. 右上角圆弧 (-90° -> 0°)
    if d <= arc_len {
        let a = -std::f32::consts::FRAC_PI_2 + (d / arc_len) * std::f32::consts::FRAC_PI_2;
        return point(px(x0 + w - r + r * a.cos()), px(y0 + r + r * a.sin()));
    }
    d -= arc_len;
    // 3. 右边（上 -> 下）
    if d <= right_len {
        return point(px(x0 + w), px(y0 + r + d));
    }
    d -= right_len;
    // 4. 右下角圆弧 (0° -> 90°)
    if d <= arc_len {
        let a = (d / arc_len) * std::f32::consts::FRAC_PI_2;
        return point(px(x0 + w - r + r * a.cos()), px(y0 + h - r + r * a.sin()));
    }
    d -= arc_len;
    // 5. 底边（右 -> 左）
    if d <= top_len {
        return point(px(x0 + w - r - d), px(y0 + h));
    }
    d -= top_len;
    // 6. 左下角圆弧 (90° -> 180°)
    if d <= arc_len {
        let a = std::f32::consts::FRAC_PI_2 + (d / arc_len) * std::f32::consts::FRAC_PI_2;
        return point(px(x0 + r + r * a.cos()), px(y0 + h - r + r * a.sin()));
    }
    d -= arc_len;
    // 7. 左边（下 -> 上）
    if d <= right_len {
        return point(px(x0), px(y0 + h - r - d));
    }
    d -= right_len;
    // 8. 左上角圆弧 (180° -> 270°)
    let a = std::f32::consts::PI + (d / arc_len).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    point(px(x0 + r + r * a.cos()), px(y0 + r + r * a.sin()))
}

/// 使用 GPU Canvas 绘制 BentoLightUp 标志性 22% 周长彗星流光描边（辉光外层 + 高亮彗芯）。
/// `sweep` ∈ `(0.0, 1.0)`，接近 `1.0` 时柔和退火淡出，留给卡片静态常亮边框。
pub fn bento_comet_overlay(sweep: f32, accent: Rgba, radius: f32) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            if sweep <= 0.01 || sweep >= 0.995 {
                return;
            }
            let fade = if sweep < 0.72 {
                1.0
            } else {
                ((1.0 - sweep) / 0.28).clamp(0.0, 1.0)
            };
            if fade <= 0.01 {
                return;
            }

            let tail = 0.22_f32;
            let head = sweep.min(1.0);
            let start = (head - tail).max(0.0);
            let steps = 28usize;

            let mut glow_pb = PathBuilder::stroke(px(4.5));
            let mut core_pb = PathBuilder::stroke(px(1.8));
            for s in 0..=steps {
                let u = start + (head - start) * (s as f32 / steps as f32);
                let pt = sample_rounded_rect(bounds, radius, u);
                if s == 0 {
                    glow_pb.move_to(pt);
                    core_pb.move_to(pt);
                } else {
                    glow_pb.line_to(pt);
                    core_pb.line_to(pt);
                }
            }

            let glow_color = Rgba {
                r: accent.r,
                g: accent.g,
                b: accent.b,
                a: 0.42 * fade,
            };
            let core_color = Rgba {
                r: accent.r + (1.0 - accent.r) * 0.65,
                g: accent.g + (1.0 - accent.g) * 0.65,
                b: accent.b + (1.0 - accent.b) * 0.65,
                a: 0.95 * fade,
            };

            if let Ok(path) = glow_pb.build() {
                window.paint_path(path, glow_color);
            }
            if let Ok(path) = core_pb.build() {
                window.paint_path(path, core_color);
            }
        },
    )
    .absolute()
    .inset_0()
}

/// 为 Bento 卡片包裹错峰点亮入场动效（暗态待命 → 彗星流光描边 → Apple 弹簧柔和上浮提亮）。
pub fn with_bento_entrance(
    id: impl Into<SharedString>,
    epoch: u64,
    delay_ms: u64,
    accent: Rgba,
    radius: f32,
    enable_comet: bool,
    card: Div,
) -> impl IntoElement {
    let total_ms = delay_ms + 460;
    let delay_frac = (delay_ms as f32) / (total_ms as f32);
    let anim_id = SharedString::from(format!("{}-ep{epoch}", id.into()));

    div()
        .relative()
        .w_full()
        .min_w_0()
        .child(card)
        .with_animation(
            anim_id,
            Animation::new(Duration::from_millis(total_ms)),
            move |el, raw_delta| {
                let local = if raw_delta <= delay_frac {
                    0.0
                } else {
                    ((raw_delta - delay_frac) / (1.0 - delay_frac)).clamp(0.0, 1.0)
                };
                // 描边在 local 0..0.72 扫完一圈，卡片在 local 0.14..1.0 接力弹簧上浮
                let comet_p = (local / 0.72).clamp(0.0, 1.0);
                let lift_raw = ((local - 0.12) / 0.88).clamp(0.0, 1.0);
                let rise = apple_spring_momentum(lift_raw);
                let lit = apple_spring_critical(lift_raw);
                let opacity = 0.24 + 0.76 * lit;
                let offset_y = (12.0 * (1.0 - rise)).max(-2.0);

                el.opacity(opacity)
                    .mt(px(offset_y.max(0.0)))
                    .when(enable_comet && comet_p > 0.01 && comet_p < 0.995, |d| {
                        d.child(bento_comet_overlay(comet_p, accent, radius))
                    })
            },
        )
}

/// 为居中弹窗提供 Apple 弹簧材质浮现动效。
pub fn with_modal_entrance(id: impl Into<SharedString>, panel: Stateful<Div>) -> impl IntoElement {
    panel.with_animation(
        id.into(),
        Animation::new(Duration::from_millis(280)),
        |el, delta| {
            let spring = apple_spring_momentum(delta);
            let alpha = apple_spring_critical((delta * 1.35).clamp(0.0, 1.0));
            let offset_y = (16.0 * (1.0 - spring)).max(0.0);
            el.opacity(alpha).mt(px(offset_y))
        },
    )
}
