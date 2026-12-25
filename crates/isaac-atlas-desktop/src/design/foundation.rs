//! Foundation Components（开放轻盈基础组件）：
//! 无冗余四边描边，优先使用字阶、色调图底关系、圆形状态点与分级柔性圆角。

use gpui_kit::{prelude::*, *};

use crate::design::{
    tabular_nums,
    tokens::{radius, space, type_scale, EditorialTokens, FONT_MONO},
};
use crate::style::Palette;

pub fn h_divider(p: Palette) -> Div {
    let et = EditorialTokens::from_palette(p);
    div().w_full().h(px(1.)).bg(et.soft_rule).flex_shrink_0()
}

pub fn strong_divider(p: Palette) -> Div {
    let et = EditorialTokens::from_palette(p);
    div().w_full().h(px(1.)).bg(et.hard_rule).flex_shrink_0()
}

pub fn v_divider(p: Palette) -> Div {
    let et = EditorialTokens::from_palette(p);
    div().w(px(1.)).h_full().bg(et.soft_rule).flex_shrink_0()
}

pub fn mono_label(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .font_family(FONT_MONO)
        .font_features(tabular_nums())
        .text_size(type_scale::MONO)
        .text_color(p.text_secondary)
        .child(text.into())
}

pub fn caption_label(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(type_scale::CAPTION)
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_muted)
        .child(text.into())
}

/// 轻盈无框色阶徽标（仅靠背景色调与前景色区分，消除描边噪音）。
pub fn status_badge(text: impl Into<SharedString>, fg: Rgba, bg: Rgba, _border: Rgba) -> Div {
    div()
        .px(px(7.))
        .py(px(2.5))
        .rounded(radius::COMPACT)
        .bg(bg)
        .font_family(FONT_MONO)
        .font_features(tabular_nums())
        .text_size(type_scale::MONO_SM)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .whitespace_nowrap()
        .child(text.into())
}

/// 圆形状态圆点指示器。
pub fn status_dot(color: Rgba, size_px: f32) -> Div {
    div()
        .w(px(size_px))
        .h(px(size_px))
        .rounded(radius::DOT)
        .bg(color)
        .flex_shrink_0()
}

pub fn kbd_hint(p: Palette, keys: impl Into<SharedString>) -> Div {
    div()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(p.card_alt)
        .font_family(FONT_MONO)
        .font_features(tabular_nums())
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_secondary)
        .whitespace_nowrap()
        .child(keys.into())
}

/// 柔化无框数值进度条（仅用于具有真实上界 0..=total 的真实比率）。
pub fn progress_strip(p: Palette, value: usize, total: usize, fill: Rgba, height: f32) -> Div {
    let ratio = (value as f32 / total.max(1) as f32).clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(height))
        .rounded(radius::DOT)
        .bg(p.card_alt)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .rounded(radius::DOT)
                .bg(fill)
                .w(relative(ratio)),
        )
}

/// 键盘与手柄统一的聚焦轮廓（仅聚焦时浮现，平时隐形）。
pub fn focus_ring(el: Div, p: Palette, focused: bool) -> Div {
    if focused {
        let et = EditorialTokens::from_palette(p);
        el.border_2().border_color(et.focus_ring)
    } else {
        el
    }
}

/// 柔性几何按钮（6–10px 圆角，默认无重框，悬停时平滑显影）。
pub fn hard_button<T: 'static>(
    p: Palette,
    cx: &mut Context<T>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    primary: bool,
    on_click: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_shrink_0()
        .cursor_pointer()
        .whitespace_nowrap()
        .px(space::S3)
        .py(px(6.5))
        .rounded(radius::BUTTON)
        .bg(if primary { p.accent } else { p.card_alt })
        .text_size(type_scale::CAPTION)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if primary { p.on_accent } else { p.text })
        .hover(move |s| {
            s.bg(if primary {
                p.accent_hover
            } else {
                p.card_hover
            })
        })
        .active(move |s| s.bg(p.card_active))
        .on_click(cx.listener(move |this, _, w, cx| {
            on_click(this, w, cx);
            cx.notify();
        }))
        .child(label.into())
}
