//! Kinetic Editorial 单点克制动效与 `gpui_base::reduce_motion` 桥接。
//!
//! 严格遵守 60fps 红线：
//! - 仅对单点视觉锚点（页首锚点、命令面板/确认弹窗、Inspector 切换）启用 120–220ms 轻量过渡；
//! - 列表/网格单元零多卡 `with_animation` 风暴；
//! - 开启「减少动态」或系统关闭动画效果时，所有过渡瞬间归零（0ms）。

use std::time::Duration;

use gpui_kit::{
    base::{set_reduce_motion_preference, ReduceMotionPreference},
    prelude::*,
    *,
};

/// 将 `AppPreferences.reduce_motion` 同步到 `gpui-base` 全局设置。
/// - `None` => 跟随操作系统（Windows `SPI_GETCLIENTAREAANIMATION`）
/// - `Some(true)` => 强制减少动态
/// - `Some(false)` => 强制启用克制动效
pub fn sync_reduce_motion(pref: Option<bool>, cx: &mut App) {
    let mode = match pref {
        None => ReduceMotionPreference::System,
        Some(true) => ReduceMotionPreference::Reduce,
        Some(false) => ReduceMotionPreference::Allow,
    };
    set_reduce_motion_preference(mode, cx);
}

pub fn is_reduced_motion(cx: &App) -> bool {
    cx.reduce_motion()
}

/// 临界阻尼曲线（无过冲、干净落定）。
pub fn ease_out_editorial(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// 单点浮层（Ctrl+K 命令面板、危险确认弹窗）125ms 纯透明快显；减少动态下 0ms 瞬现。
pub fn overlay_reveal(
    id: impl Into<SharedString>,
    reduced: bool,
    panel: Stateful<Div>,
) -> AnyElement {
    if reduced {
        return panel.into_any_element();
    }
    panel
        .with_animation(
            id.into(),
            Animation::new(Duration::from_millis(125)),
            |el, delta| el.opacity(ease_out_editorial(delta)),
        )
        .into_any_element()
}

/// 单点页首锚点轻揭示（180ms，仅用于切页顶部单一 Hero/Header，绝不用于列表项）。
pub fn anchor_reveal(
    id: impl Into<SharedString>,
    reduced: bool,
    block: Div,
) -> AnyElement {
    if reduced {
        return block.into_any_element();
    }
    block
        .with_animation(
            id.into(),
            Animation::new(Duration::from_millis(180)),
            |el, delta| {
                let eased = ease_out_editorial(delta);
                el.opacity(0.65 + 0.35 * eased)
            },
        )
        .into_any_element()
}
