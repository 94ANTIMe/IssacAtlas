//! IsaacAtlas v2.1 视觉 Token（Fluid Editorial & Soft Geometry）。
//!
//! - 完整保留四套主题色板，在不改变配色的前提下通过消除冗余边界、
//!   引入柔性分级圆角与连续画布层次显著提升空间呼吸感。

use gpui_kit::*;

use crate::style::{AppTheme, Palette};

/// 8px 网格 + 4px 微调间距体系（结构网格约束对齐，不以描边外显）。
pub mod space {
    use gpui_kit::{px, Pixels};

    pub const S1: Pixels = px(4.);
    pub const S2: Pixels = px(8.);
    pub const S3: Pixels = px(12.);
    pub const S4: Pixels = px(16.);
    pub const S5: Pixels = px(20.);
    pub const S6: Pixels = px(24.);
    pub const S8: Pixels = px(32.);
}

/// 分级柔性几何形状系统（禁止全站单一圆角值，禁止全站胶囊化）。
pub mod radius {
    use gpui_kit::{px, Pixels};

    /// 20px：大型独立面板（16–24px），支持与非对称角搭配。
    pub const PANEL: Pixels = px(20.);
    /// 22px：浮动窗口（命令面板、存档浮层、强确认弹窗，18–24px）。
    pub const OVERLAY: Pixels = px(22.);
    /// 12px：搜索框与主输入条（10–16px）。
    pub const SEARCH: Pixels = px(12.);
    /// 8px：普通按钮与工具动作（6–10px）。
    pub const BUTTON: Pixels = px(8.);
    /// 6px：紧凑控件、筛选芯片与徽标（4–8px）。
    pub const COMPACT: Pixels = px(6.);
    /// 仅用于圆形状态点与节点标记。
    pub const DOT: Pixels = px(999.);
    /// 兼容旧引用（映射至柔和紧凑圆角）。
    pub const HARD: Pixels = px(6.);
    pub const NONE: Pixels = px(0.);
}

/// 清晰编辑风字阶 Token。
pub mod type_scale {
    use gpui_kit::{px, Pixels};

    pub const HERO_METRIC: Pixels = px(60.);
    pub const HERO_METRIC_NARROW: Pixels = px(42.);
    pub const DISPLAY: Pixels = px(36.);
    pub const H1: Pixels = px(24.);
    pub const H2: Pixels = px(18.);
    pub const H3: Pixels = px(14.5);
    pub const BODY: Pixels = px(13.5);
    pub const CAPTION: Pixels = px(11.5);
    pub const MONO: Pixels = px(12.);
    pub const MONO_SM: Pixels = px(11.);
}

/// 字体族常量。
pub const FONT_MONO: &str = "IBM Plex Mono";
pub const FONT_LATIN: &str = "Inter";

/// 扩展编辑语义色（与现有四套主题色板完全一致，新增柔化图底层次色）。
#[derive(Clone, Copy)]
pub struct EditorialTokens {
    pub paper_surface: Rgba,
    pub surface_alt: Rgba,
    pub ink: Rgba,
    pub stone: Rgba,
    pub accent_primary: Rgba,
    pub accent_deep: Rgba,
    pub accent_sand: Rgba,
    pub atlas_blue: Rgba,
    pub focus_ring: Rgba,
    pub hard_rule: Rgba,
    pub soft_rule: Rgba,
    pub curve_primary: Rgba,
    pub curve_secondary: Rgba,
    pub modified_bar: Rgba,
    pub modified_bg: Rgba,
}

impl EditorialTokens {
    pub fn for_theme(theme: AppTheme) -> Self {
        match theme {
            AppTheme::Parchment => Self {
                paper_surface: rgb(0xF5F0E5),
                surface_alt: rgb(0xDDD3BE),
                ink: rgb(0x292722),
                stone: rgb(0xA89A81),
                accent_primary: rgb(0xB84F1F),
                accent_deep: rgb(0x873B20),
                accent_sand: rgb(0xD5A56E),
                atlas_blue: rgb(0x315F91),
                focus_ring: rgb(0xB84F1F),
                hard_rule: rgba(0x29272226),
                soft_rule: rgba(0x87775E24),
                curve_primary: rgba(0xB84F1F22),
                curve_secondary: rgba(0xD5A56E38),
                modified_bar: rgb(0xB84F1F),
                modified_bg: rgb(0xF3DFC8),
            },
            AppTheme::AngelRoom => Self {
                paper_surface: rgb(0xF2F7FB),
                surface_alt: rgb(0xD1DFEB),
                ink: rgb(0x142534),
                stone: rgb(0x647F95),
                accent_primary: rgb(0x1E4E70),
                accent_deep: rgb(0x14364F),
                accent_sand: rgb(0xC69224),
                atlas_blue: rgb(0x235D96),
                focus_ring: rgb(0xC69224),
                hard_rule: rgba(0x14253424),
                soft_rule: rgba(0x4E739124),
                curve_primary: rgba(0x1E4E701E),
                curve_secondary: rgba(0xC692242E),
                modified_bar: rgb(0xC69224),
                modified_bg: rgb(0xEAE2CC),
            },
            AppTheme::DevilRoom => Self {
                paper_surface: rgb(0x1C1418),
                surface_alt: rgb(0x251A1F),
                ink: rgb(0xF3EAE8),
                stone: rgb(0x846F72),
                accent_primary: rgb(0xD94242),
                accent_deep: rgb(0x9E2B2B),
                accent_sand: rgb(0xD99B43),
                atlas_blue: rgb(0x67A4EE),
                focus_ring: rgb(0xE8AE44),
                hard_rule: rgba(0xF3EAE81E),
                soft_rule: rgba(0xC0ACA91A),
                curve_primary: rgba(0xD9424226),
                curve_secondary: rgba(0xD99B4324),
                modified_bar: rgb(0xE8AE44),
                modified_bg: rgb(0x342419),
            },
            AppTheme::VektorObsidian => Self {
                paper_surface: rgb(0x131A23),
                surface_alt: rgb(0x1A2330),
                ink: rgb(0xEBF2FA),
                stone: rgb(0x697D92),
                accent_primary: rgb(0x2FA8E8),
                accent_deep: rgb(0x1D7DB3),
                accent_sand: rgb(0x2AB8A8),
                atlas_blue: rgb(0x5DA4F5),
                focus_ring: rgb(0x38BDF8),
                hard_rule: rgba(0xEBF2FA1A),
                soft_rule: rgba(0x9FB2C518),
                curve_primary: rgba(0x2FA8E822),
                curve_secondary: rgba(0x2AB8A824),
                modified_bar: rgb(0xF0B62B),
                modified_bg: rgb(0x2A2416),
            },
        }
    }

    pub fn from_palette(p: Palette) -> Self {
        if !p.dark {
            if p.canvas == rgb(0xE8E0CE) {
                Self::for_theme(AppTheme::Parchment)
            } else {
                Self::for_theme(AppTheme::AngelRoom)
            }
        } else if p.canvas == rgb(0x130E10) {
            Self::for_theme(AppTheme::DevilRoom)
        } else {
            Self::for_theme(AppTheme::VektorObsidian)
        }
    }
}

/// 保持四套主题既有配色，柔化细线与分隔层级以消除视觉网格噪音。
pub fn build_palette(theme: AppTheme) -> Palette {
    match theme {
        AppTheme::Parchment => Palette {
            dark: false,
            canvas: rgb(0xE8E0CE),
            sidebar: rgb(0xE2D8C4),
            topbar: rgb(0xEDE5D4),
            card: rgb(0xF5F0E5),
            card_alt: rgb(0xE2D8C4),
            card_hover: rgb(0xE7DEC9),
            card_active: rgb(0xDCD0B8),
            card_selected: rgb(0xF2E2CC),
            input_bg: rgb(0xFAF6EE),
            border: rgba(0x8D7B6134),
            border_strong: rgba(0x7B6D5858),
            hairline: rgba(0x8D7B6120),
            text: rgb(0x292722),
            text_secondary: rgb(0x575045),
            text_muted: rgb(0x6E6352),
            accent: rgb(0xB84F1F),
            accent_hover: rgb(0x873B20),
            accent_soft: rgba(0xB84F1F1D),
            comet_accent: rgb(0xD5A56E),
            on_accent: rgb(0xFAF6EE),
            success: rgb(0x34835C),
            success_soft: rgba(0x34835C1E),
            info: rgb(0x315F91),
            info_soft: rgba(0x315F911E),
            danger: rgb(0xB54343),
            danger_soft: rgba(0xB543431C),
            warning: rgb(0xB27A22),
            warning_soft: rgba(0xB27A221E),
            neutral: rgb(0x6E6352),
            neutral_soft: rgba(0x6E63521A),
            drop_bg: rgba(0xB84F1F18),
            drop_border: rgb(0xB84F1F),
            scrim: rgba(0x1E1A1588),
        },
        AppTheme::AngelRoom => Palette {
            dark: false,
            canvas: rgb(0xDDE6EE),
            sidebar: rgb(0xD5E1EC),
            topbar: rgb(0xE6EEF5),
            card: rgb(0xF2F7FB),
            card_alt: rgb(0xD9E4EE),
            card_hover: rgb(0xCFE0EE),
            card_active: rgb(0xC2D6E8),
            card_selected: rgb(0xD7E8F7),
            input_bg: rgb(0xF8FBFE),
            border: rgba(0x5B7B9633),
            border_strong: rgba(0x4E739158),
            hairline: rgba(0x5B7B961F),
            text: rgb(0x142534),
            text_secondary: rgb(0x33526A),
            text_muted: rgb(0x567187),
            accent: rgb(0x1E4E70),
            accent_hover: rgb(0x14364F),
            accent_soft: rgba(0x1E4E701D),
            comet_accent: rgb(0xC69224),
            on_accent: rgb(0xF8FBFE),
            success: rgb(0x247D5B),
            success_soft: rgba(0x247D5B1E),
            info: rgb(0x235D96),
            info_soft: rgba(0x235D961E),
            danger: rgb(0xB2383A),
            danger_soft: rgba(0xB2383A1C),
            warning: rgb(0xA87312),
            warning_soft: rgba(0xA873121E),
            neutral: rgb(0x4F687D),
            neutral_soft: rgba(0x4F687D1A),
            drop_bg: rgba(0x1E4E7018),
            drop_border: rgb(0xC69224),
            scrim: rgba(0x0E1A2488),
        },
        AppTheme::DevilRoom => Palette {
            dark: true,
            canvas: rgb(0x130E10),
            sidebar: rgb(0x171114),
            topbar: rgb(0x181215),
            card: rgb(0x1C1418),
            card_alt: rgb(0x241A1F),
            card_hover: rgb(0x2D2027),
            card_active: rgb(0x38262E),
            card_selected: rgb(0x421D24),
            input_bg: rgb(0x150F12),
            border: rgba(0xC0ACA922),
            border_strong: rgba(0xD9424255),
            hairline: rgba(0xC0ACA915),
            text: rgb(0xF3EAE8),
            text_secondary: rgb(0xC0ACA9),
            text_muted: rgb(0x8D777A),
            accent: rgb(0xD94242),
            accent_hover: rgb(0xB93030),
            accent_soft: rgba(0xD9424228),
            comet_accent: rgb(0xD99B43),
            on_accent: rgb(0xFFFDFC),
            success: rgb(0x44C082),
            success_soft: rgba(0x44C08222),
            info: rgb(0x67A4EE),
            info_soft: rgba(0x67A4EE22),
            danger: rgb(0xEE5A5A),
            danger_soft: rgba(0xEE5A5A22),
            warning: rgb(0xE8AE44),
            warning_soft: rgba(0xE8AE4422),
            neutral: rgb(0xA18F8E),
            neutral_soft: rgba(0xA18F8E1E),
            drop_bg: rgba(0xD9424220),
            drop_border: rgb(0xD94242),
            scrim: rgba(0x080406B8),
        },
        AppTheme::VektorObsidian => Palette {
            dark: true,
            canvas: rgb(0x0C1016),
            sidebar: rgb(0x0F151D),
            topbar: rgb(0x10161F),
            card: rgb(0x131A23),
            card_alt: rgb(0x1A2330),
            card_hover: rgb(0x212D3E),
            card_active: rgb(0x29374C),
            card_selected: rgb(0x163146),
            input_bg: rgb(0x0E141C),
            border: rgba(0x9FB2C51E),
            border_strong: rgba(0x5DA4F545),
            hairline: rgba(0x9FB2C514),
            text: rgb(0xEBF2FA),
            text_secondary: rgb(0x9FB2C5),
            text_muted: rgb(0x6D8196),
            accent: rgb(0x2FA8E8),
            accent_hover: rgb(0x1D7DB3),
            accent_soft: rgba(0x2FA8E826),
            comet_accent: rgb(0x2AB8A8),
            on_accent: rgb(0x07121B),
            success: rgb(0x32C991),
            success_soft: rgba(0x32C99122),
            info: rgb(0x5DA4F5),
            info_soft: rgba(0x5DA4F522),
            danger: rgb(0xF06A6A),
            danger_soft: rgba(0xF06A6A22),
            warning: rgb(0xF0B62B),
            warning_soft: rgba(0xF0B62B22),
            neutral: rgb(0x91A3B5),
            neutral_soft: rgba(0x91A3B51E),
            drop_bg: rgba(0x2FA8E81E),
            drop_border: rgb(0x2FA8E8),
            scrim: rgba(0x05080CB8),
        },
    }
}
