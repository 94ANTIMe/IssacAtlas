//! Functional Components（柔性开放工作台功能组件）：
//! 取消冗余盒状容器与重复描边，保留完整点击热区与高密度专业效率。

use gpui_kit::{
    component::resizable::{h_resizable, resizable_panel, ResizableState},
    prelude::*,
    *,
};

use crate::design::{
    editorial::index_number,
    foundation::{kbd_hint, status_badge, status_dot},
    tabular_nums,
    tokens::{radius, space, type_scale, EditorialTokens, FONT_MONO},
};
use crate::style::Palette;

/// 通用「左主工作区 + 右侧可拖拽调宽/可折叠 Inspector」双栏容器。
pub fn resizable_inspector_workspace(
    id: impl Into<ElementId>,
    state: &Entity<ResizableState>,
    main_pane: AnyElement,
    inspector_pane: AnyElement,
    inspector_open: bool,
    initial_inspector_width: f32,
) -> impl IntoElement {
    h_resizable(id)
        .with_state(state)
        .child(
            resizable_panel()
                .size_range(px(320.)..Pixels::MAX)
                .child(div().size_full().min_w_0().min_h_0().child(main_pane)),
        )
        .child(
            resizable_panel()
                .size(px(initial_inspector_width))
                .size_range(px(260.)..px(600.))
                .fixed()
                .visible(inspector_open)
                .child(
                    div()
                        .size_full()
                        .min_w_0()
                        .min_h_0()
                        .pl(space::S3)
                        .child(inspector_pane),
                ),
        )
}

/// 柔性开放式 Inspector 头部（无厚重灰头条与 2px 黑墙）。
pub fn inspector_header<T: 'static>(
    p: Palette,
    cx: &mut Context<T>,
    code: impl Into<SharedString>,
    title: impl Into<SharedString>,
    collapse_id: impl Into<SharedString>,
    on_collapse: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    let et = EditorialTokens::from_palette(p);
    div()
        .w_full()
        .flex_shrink_0()
        .px(space::S4)
        .pt(space::S4)
        .pb(space::S2)
        .flex()
        .flex_row()
        .items_center()
        .gap(space::S2)
        .child(index_number(p, code, false))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(type_scale::H2)
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(title.into()),
        )
        .child(
            div()
                .id(collapse_id.into())
                .cursor_pointer()
                .px(px(8.))
                .py(px(4.))
                .rounded(radius::COMPACT)
                .bg(p.card_alt)
                .font_family(FONT_MONO)
                .text_size(px(11.))
                .text_color(p.text_secondary)
                .hover(move |s| s.bg(p.accent_soft).text_color(et.accent_primary))
                .on_click(cx.listener(move |this, _, w, cx| {
                    on_collapse(this, w, cx);
                    cx.notify();
                }))
                .child("收起 ]"),
        )
}

/// Level 1 轻量悬浮快速预览条（仅在 Inspector 折叠或悬停预览其他条目时显现，避免信息重复）。
pub fn quick_preview_strip(
    p: Palette,
    code: impl Into<SharedString>,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    summary: impl Into<SharedString>,
) -> Div {
    let et = EditorialTokens::from_palette(p);
    let one_line: String = summary
        .into()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    div()
        .w_full()
        .flex_shrink_0()
        .mt(space::S2)
        .px(space::S4)
        .py(space::S2)
        .rounded(px(14.))
        .bg(p.card)
        .shadow(p.floating_shadows())
        .flex()
        .flex_row()
        .items_center()
        .gap(space::S2)
        .overflow_hidden()
        .child(status_dot(et.accent_primary, 7.0))
        .child(index_number(p, code, false))
        .child(
            div()
                .flex_shrink_0()
                .text_size(type_scale::CAPTION)
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(title.into()),
        )
        .child(status_badge(meta, p.text_secondary, p.card_alt, p.border))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(type_scale::CAPTION)
                .text_color(p.text_secondary)
                .child(one_line),
        )
        .child(kbd_hint(p, "Enter 完整档案"))
}

/// 变更差异对比标签（原值 → 目标值）。
pub fn diff_change_chip(
    p: Palette,
    old_val: impl Into<SharedString>,
    new_val: impl Into<SharedString>,
) -> Div {
    let et = EditorialTokens::from_palette(p);
    div()
        .px(px(8.))
        .py(px(3.))
        .rounded(radius::COMPACT)
        .bg(et.modified_bg)
        .font_family(FONT_MONO)
        .font_features(tabular_nums())
        .text_size(type_scale::MONO_SM)
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.))
        .child(div().text_color(p.text_muted).child(old_val.into()))
        .child(div().text_color(et.modified_bar).child("→"))
        .child(div().text_color(et.accent_deep).child(new_val.into()))
}

/// 实验室无框柔角概率分布条（真实 0%–100% 数值区间）。
pub fn distribution_bar_row(
    p: Palette,
    label: impl Into<SharedString>,
    pct: f32,
    value_text: impl Into<SharedString>,
    fill: Rgba,
) -> Div {
    let clamped = pct.clamp(0.0, 100.0);
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(space::S3)
        .py(px(4.))
        .child(
            div()
                .w(px(124.))
                .flex_shrink_0()
                .truncate()
                .text_size(type_scale::CAPTION)
                .text_color(p.text_secondary)
                .child(label.into()),
        )
        .child(
            div()
                .flex_1()
                .h(px(10.))
                .rounded(radius::DOT)
                .bg(p.card_alt)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .rounded(radius::DOT)
                        .bg(fill)
                        .w(relative(clamped / 100.0)),
                ),
        )
        .child(
            div()
                .w(px(64.))
                .flex_shrink_0()
                .text_right()
                .font_family(FONT_MONO)
                .font_features(tabular_nums())
                .text_size(type_scale::MONO_SM)
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .child(value_text.into()),
        )
}

/// 实验室主动充能柔和胶囊单元仪表（真实 1..=12 格充能机制可视化）。
pub fn charge_battery_gauge(
    p: Palette,
    max_charges: u32,
    precharged: u32,
    double_capacity: bool,
) -> Div {
    let slots = max_charges.clamp(1, 12) as usize;
    let mut row = div().flex().flex_row().items_center().gap(px(6.)).py(px(6.));
    for idx in 0..slots {
        let filled = (idx as u32) < precharged;
        row = row.child(
            div()
                .flex_1()
                .h(px(28.))
                .rounded(radius::BUTTON)
                .bg(if filled { p.success } else { p.card_alt })
                .flex()
                .items_center()
                .justify_center()
                .font_family(FONT_MONO)
                .font_features(tabular_nums())
                .text_size(px(11.))
                .font_weight(FontWeight::BOLD)
                .text_color(if filled { p.on_accent } else { p.text_muted })
                .child(format!("{}", idx + 1)),
        );
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(type_scale::CAPTION)
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text_secondary)
                        .child(format!("充能槽位 · 实际容量 {max_charges} 格")),
                )
                .when(double_capacity, |el| {
                    el.child(status_badge(
                        "蓄电池双倍储能 2×",
                        p.warning,
                        p.warning_soft,
                        p.warning,
                    ))
                }),
        )
        .child(row)
}
