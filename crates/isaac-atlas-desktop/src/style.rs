//! IsaacAtlas 桌面端三套真实游戏环境配色与 Apple 材质/层次 Token。
//!
//! - 默认「羊皮纸」（取材角色选择与通关便签纸暖浅黄）
//! - 「天使房」（取材游戏真实 `10_cathedral.png` + `door_07_holyroomdoor.png`）
//! - 「恶魔房」（取材游戏真实 `09_sheol.png` + `door_07_devilroomdoor.png`）

use gpui_kit::*;
use isaac_atlas_core::{ItemState, MarkCompletion};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTheme {
    #[default]
    Parchment, // 羊皮纸（默认浅黄，取材游戏角色选择/通关便签）
    AngelRoom, // 天使房（取材游戏 10_cathedral.png + door_07_holyroomdoor.png）
    DevilRoom, // 恶魔房（取材游戏 09_sheol.png + door_07_devilroomdoor.png）
}

impl AppTheme {
    pub const ALL: [AppTheme; 3] = [
        AppTheme::Parchment,
        AppTheme::AngelRoom,
        AppTheme::DevilRoom,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            AppTheme::Parchment => "羊皮纸",
            AppTheme::AngelRoom => "天使房",
            AppTheme::DevilRoom => "恶魔房",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AppTheme::Parchment => "parchment",
            AppTheme::AngelRoom => "angel_room",
            AppTheme::DevilRoom => "devil_room",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "angel_room" | "angel" => AppTheme::AngelRoom,
            "devil_room" | "devil" => AppTheme::DevilRoom,
            _ => AppTheme::Parchment,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub canvas: Rgba,
    pub sidebar: Rgba,
    pub topbar: Rgba,
    pub card: Rgba,
    pub card_alt: Rgba,
    pub card_hover: Rgba,
    pub card_active: Rgba,
    pub card_selected: Rgba,
    pub input_bg: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub hairline: Rgba,
    pub text: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_soft: Rgba,
    pub comet_accent: Rgba,
    pub on_accent: Rgba,
    pub success: Rgba,
    pub success_soft: Rgba,
    pub info: Rgba,
    pub info_soft: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub warning: Rgba,
    pub warning_soft: Rgba,
    pub neutral: Rgba,
    pub neutral_soft: Rgba,
    pub drop_bg: Rgba,
    pub drop_border: Rgba,
    pub scrim: Rgba,
}

impl Palette {
    pub fn new(theme: AppTheme) -> Self {
        match theme {
            AppTheme::Parchment => Self {
                dark: false,
                canvas: rgb(0xF5F0E6),
                sidebar: rgb(0xEDE6D8),
                topbar: rgb(0xF8F4EC),
                card: rgb(0xFFFDF8),
                card_alt: rgb(0xF4EEE3),
                card_hover: rgb(0xEFE8DA),
                card_active: rgb(0xE8DFCE),
                card_selected: rgb(0xFCECD9),
                input_bg: rgb(0xFFFDF8),
                border: rgb(0xDDD3C2),
                border_strong: rgb(0xC5B7A1),
                hairline: rgba(0xFFFFFFCC),
                text: rgb(0x241E18),
                text_secondary: rgb(0x5B5146),
                text_muted: rgb(0x8B7F71),
                accent: rgb(0xC45D1E),
                accent_hover: rgb(0xAE4F15),
                accent_soft: rgba(0xC45D1E1D),
                comet_accent: rgb(0xDF7B26),
                on_accent: rgb(0xFFFFFF),
                success: rgb(0x1E8758),
                success_soft: rgba(0x1E87581A),
                info: rgb(0x2567B8),
                info_soft: rgba(0x2567B81A),
                danger: rgb(0xBE3838),
                danger_soft: rgba(0xBE383818),
                warning: rgb(0xB47409),
                warning_soft: rgba(0xB474091B),
                neutral: rgb(0x6D645B),
                neutral_soft: rgba(0x6D645B1A),
                drop_bg: rgba(0xC45D1E10),
                drop_border: rgba(0xC45D1E66),
                scrim: rgba(0x1F1A1488),
            },
            AppTheme::AngelRoom => Self {
                dark: false,
                canvas: rgb(0xEAF1F6),
                sidebar: rgb(0xDCE7F0),
                topbar: rgb(0xF2F7FB),
                card: rgb(0xFAFCFF),
                card_alt: rgb(0xE5EEF5),
                card_hover: rgb(0xDAE7F1),
                card_active: rgb(0xD0E0EC),
                card_selected: rgb(0xE0EFFB),
                input_bg: rgb(0xFFFFFF),
                border: rgb(0xC0D3E2),
                border_strong: rgb(0x91B0C9),
                hairline: rgba(0xFFFFFFE6),
                text: rgb(0x182B3A),
                text_secondary: rgb(0x2B5167),
                text_muted: rgb(0x5D7B91),
                accent: rgb(0x2B5167),
                accent_hover: rgb(0x203B4E),
                accent_soft: rgba(0x2B51671E),
                comet_accent: rgb(0xE0A31C),
                on_accent: rgb(0xFFFFFF),
                success: rgb(0x1D7E5E),
                success_soft: rgba(0x1D7E5E1A),
                info: rgb(0x2463A6),
                info_soft: rgba(0x2463A61A),
                danger: rgb(0xB83A3A),
                danger_soft: rgba(0xB83A3A18),
                warning: rgb(0xB87E0A),
                warning_soft: rgba(0xF6B41226),
                neutral: rgb(0x546E82),
                neutral_soft: rgba(0x546E821A),
                drop_bg: rgba(0x2B516712),
                drop_border: rgba(0xC68B0E75),
                scrim: rgba(0x101C2699),
            },
            AppTheme::DevilRoom => Self {
                dark: true,
                canvas: rgb(0x121010),
                sidebar: rgb(0x171515),
                topbar: rgb(0x151212),
                card: rgb(0x1E191A),
                card_alt: rgb(0x251F20),
                card_hover: rgb(0x2E2425),
                card_active: rgb(0x382A2C),
                card_selected: rgb(0x3D1E20),
                input_bg: rgb(0x121010),
                border: rgb(0x33292A),
                border_strong: rgb(0x523739),
                hairline: rgba(0xFFFFFF18),
                text: rgb(0xF2E8E6),
                text_secondary: rgb(0xBBA9A6),
                text_muted: rgb(0x867471),
                accent: rgb(0xC92A2A),
                accent_hover: rgb(0xDF3B3B),
                accent_soft: rgba(0xC92A2A2B),
                comet_accent: rgb(0xF04848),
                on_accent: rgb(0xFFFFFF),
                success: rgb(0x46C485),
                success_soft: rgba(0x46C48522),
                info: rgb(0x6CA8F5),
                info_soft: rgba(0x6CA8F522),
                danger: rgb(0xF05E5E),
                danger_soft: rgba(0xF05E5E24),
                warning: rgb(0xF0B046),
                warning_soft: rgba(0xF0B04624),
                neutral: rgb(0x9E908E),
                neutral_soft: rgba(0x9E908E20),
                drop_bg: rgba(0xC92A2A16),
                drop_border: rgba(0xC92A2A75),
                scrim: rgba(0x080506C8),
            },
        }
    }

    /// Apple 级卡片轻柔和阴影（接触影 + 环境扩散影）。
    pub fn card_shadows(&self) -> Vec<BoxShadow> {
        if self.dark {
            vec![
                BoxShadow {
                    color: hsla(0.0, 0.0, 0.0, 0.42),
                    offset: point(px(0.), px(6.)),
                    blur_radius: px(18.),
                    spread_radius: px(-2.),
                    inset: false,
                },
                BoxShadow {
                    color: hsla(0.0, 0.0, 0.0, 0.25),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(3.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: hsla(0.08, 0.25, 0.14, 0.07),
                    offset: point(px(0.), px(4.)),
                    blur_radius: px(14.),
                    spread_radius: px(-2.),
                    inset: false,
                },
                BoxShadow {
                    color: hsla(0.08, 0.20, 0.12, 0.05),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]
        }
    }

    /// 居中浮层弹窗的深层空间阴影。
    pub fn modal_shadows(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, if self.dark { 0.62 } else { 0.24 }),
                offset: point(px(0.), px(22.)),
                blur_radius: px(52.),
                spread_radius: px(-8.),
                inset: false,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, if self.dark { 0.35 } else { 0.10 }),
                offset: point(px(0.), px(4.)),
                blur_radius: px(12.),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }

    /// 品质颜色（文字/圆点, 柔和背景）。
    pub fn quality_colors(&self, quality: Option<u8>) -> (Rgba, Rgba) {
        if self.dark {
            match quality {
                Some(4) => (rgb(0xF7BE49), rgba(0xF7BE4928)),
                Some(3) => (rgb(0xBA8CF9), rgba(0xBA8CF928)),
                Some(2) => (rgb(0x63ABFA), rgba(0x63ABFA24)),
                Some(1) => (rgb(0x7EC492), rgba(0x7EC49222)),
                Some(0) => (rgb(0x968E87), rgba(0x968E8722)),
                _ => (rgb(0xA89684), rgba(0xA896841E)),
            }
        } else {
            match quality {
                Some(4) => (rgb(0x9C6500), rgba(0xF5B94230)),
                Some(3) => (rgb(0x6B35B5), rgba(0xBA8CF926)),
                Some(2) => (rgb(0x1D5FB0), rgba(0x63ABFA24)),
                Some(1) => (rgb(0x2D7544), rgba(0x7EC49226)),
                Some(0) => (rgb(0x5F5852), rgba(0x968E8722)),
                _ => (rgb(0x786552), rgba(0xA8968422)),
            }
        }
    }

    /// 五态道具徽章颜色（文字, 背景）。
    pub fn state_colors(&self, state: ItemState) -> (Rgba, Rgba) {
        match state {
            ItemState::UnlockedCollected => (self.success, self.success_soft),
            ItemState::UnlockedUncollected => (self.info, self.info_soft),
            ItemState::Locked => (self.danger, self.danger_soft),
            ItemState::DefaultUnlocked => (self.neutral, self.neutral_soft),
            ItemState::PendingVerification => (self.warning, self.warning_soft),
        }
    }

    /// 通关标记状态颜色（未达成 / 普通 / 困难）。
    pub fn mark_colors(&self, mark: MarkCompletion) -> (Rgba, Rgba) {
        match mark {
            MarkCompletion::Hard => (self.danger, self.danger_soft),
            MarkCompletion::Normal => (self.warning, self.warning_soft),
            MarkCompletion::NotBeaten => (self.text_muted, self.neutral_soft),
        }
    }

    pub fn quality_label(quality: Option<u8>) -> &'static str {
        match quality {
            Some(4) => "Q4",
            Some(3) => "Q3",
            Some(2) => "Q2",
            Some(1) => "Q1",
            Some(0) => "Q0",
            _ => "Q?",
        }
    }
}
