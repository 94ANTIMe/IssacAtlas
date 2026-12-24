//! IsaacAtlas v0.5.0 四套「质感毛躁、典雅」磨砂主题与轻量化材质 Token。
//!
//! - 「羊皮纸」（默认暖手作书页，透出真实以撒手记纸纹与铜锈暖墨）
//! - 「天使房」（大教堂冷玉磨砂石板，透出真实 `10_cathedral` 石砖与圣金微边）
//! - 「恶魔房」（阴间火山黑曜石与猩红余烬，透出真实 `09_sheol` 暗石肌理）
//! - 「曜石暗夜」（`CzC8bNie` 纯粹暗色磨砂精密工作台，极简克制、专注数据）

use gpui_kit::*;
use isaac_atlas_core::{ItemState, MarkCompletion};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTheme {
    #[default]
    Parchment, // 羊皮纸（暖手作书页，默认）
    AngelRoom, // 天使房（大教堂冷玉石板 + 圣金点缀）
    DevilRoom, // 恶魔房（阴间黑曜石 + 猩红余烬）
    VektorObsidian, // 曜石暗夜（CzC8bNie 暗色磨砂精密工作台）
}

impl AppTheme {
    pub const ALL: [AppTheme; 4] = [
        AppTheme::Parchment,
        AppTheme::AngelRoom,
        AppTheme::DevilRoom,
        AppTheme::VektorObsidian,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            AppTheme::Parchment => "羊皮纸",
            AppTheme::AngelRoom => "天使房",
            AppTheme::DevilRoom => "恶魔房",
            AppTheme::VektorObsidian => "曜石暗夜",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AppTheme::Parchment => "parchment",
            AppTheme::AngelRoom => "angel_room",
            AppTheme::DevilRoom => "devil_room",
            AppTheme::VektorObsidian => "vektor_obsidian",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "angel_room" | "angel" => AppTheme::AngelRoom,
            "devil_room" | "devil" => AppTheme::DevilRoom,
            "vektor_obsidian" | "obsidian" | "vektor" | "dark" => AppTheme::VektorObsidian,
            _ => AppTheme::Parchment,
        }
    }

    #[allow(dead_code)]
    pub fn next(self) -> Self {
        match self {
            AppTheme::Parchment => AppTheme::AngelRoom,
            AppTheme::AngelRoom => AppTheme::DevilRoom,
            AppTheme::DevilRoom => AppTheme::VektorObsidian,
            AppTheme::VektorObsidian => AppTheme::Parchment,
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
                canvas: rgb(0xEAE1CF),
                sidebar: rgba(0xE4D9C4E8),
                topbar: rgba(0xEFE7D7EB),
                card: rgba(0xFCF8EFE6),
                card_alt: rgba(0xF0E6D4D8),
                card_hover: rgba(0xEBE0CBE8),
                card_active: rgba(0xE2D4BCEE),
                card_selected: rgba(0xF8E4CBEE),
                input_bg: rgba(0xFFFBF2F2),
                border: rgba(0x8D77594D),
                border_strong: rgba(0x7D66487D),
                hairline: rgba(0xFFFDF7DD),
                text: rgb(0x1E1812),
                text_secondary: rgb(0x52463A),
                text_muted: rgb(0x7E7162),
                accent: rgb(0xB55017),
                accent_hover: rgb(0x9B4210),
                accent_soft: rgba(0xB550171E),
                comet_accent: rgb(0xCE6A24),
                on_accent: rgb(0xFFFDF9),
                success: rgb(0x1B7B50),
                success_soft: rgba(0x1B7B501C),
                info: rgb(0x215EA8),
                info_soft: rgba(0x215EA81C),
                danger: rgb(0xB33333),
                danger_soft: rgba(0xB333331A),
                warning: rgb(0xA66808),
                warning_soft: rgba(0xA668081E),
                neutral: rgb(0x645A50),
                neutral_soft: rgba(0x645A501C),
                drop_bg: rgba(0xB5501714),
                drop_border: rgba(0xB550176E),
                scrim: rgba(0x1A140E92),
            },
            AppTheme::AngelRoom => Self {
                dark: false,
                canvas: rgb(0xDDE7F0),
                sidebar: rgba(0xD2E0ECDF),
                topbar: rgba(0xE9F1F8E8),
                card: rgba(0xF7FBFFE3),
                card_alt: rgba(0xE1ECF6D6),
                card_hover: rgba(0xD7E6F3E6),
                card_active: rgba(0xCADCEDEE),
                card_selected: rgba(0xDCECFBF0),
                input_bg: rgba(0xFAFDFFF2),
                border: rgba(0x6D90AD4D),
                border_strong: rgba(0x4E759678),
                hairline: rgba(0xFFFFFFEB),
                text: rgb(0x152736),
                text_secondary: rgb(0x284C64),
                text_muted: rgb(0x557389),
                accent: rgb(0x1E4D6B),
                accent_hover: rgb(0x163B54),
                accent_soft: rgba(0x1E4D6B1F),
                comet_accent: rgb(0xD89B1E),
                on_accent: rgb(0xFFFFFF),
                success: rgb(0x1A7858),
                success_soft: rgba(0x1A78581C),
                info: rgb(0x1F5D9E),
                info_soft: rgba(0x1F5D9E1C),
                danger: rgb(0xB23638),
                danger_soft: rgba(0xB236381A),
                warning: rgb(0xB0780A),
                warning_soft: rgba(0xD89B1E28),
                neutral: rgb(0x4E687C),
                neutral_soft: rgba(0x4E687C1C),
                drop_bg: rgba(0x1E4D6B14),
                drop_border: rgba(0xD89B1E7A),
                scrim: rgba(0x0E1A2499),
            },
            AppTheme::DevilRoom => Self {
                dark: true,
                canvas: rgb(0x140E10),
                sidebar: rgba(0x1A1114E8),
                topbar: rgba(0x1E1418EC),
                card: rgba(0x23171CE0),
                card_alt: rgba(0x2C1D23D8),
                card_hover: rgba(0x36232AE8),
                card_active: rgba(0x422A32F0),
                card_selected: rgba(0x4C1F26EE),
                input_bg: rgba(0x160F12EE),
                border: rgba(0xC2848C2E),
                border_strong: rgba(0xE0464658),
                hairline: rgba(0xFFE6E81F),
                text: rgb(0xF5ECEA),
                text_secondary: rgb(0xC5B0AD),
                text_muted: rgb(0x8D7774),
                accent: rgb(0xE04646),
                accent_hover: rgb(0xEF5A5A),
                accent_soft: rgba(0xE046462C),
                comet_accent: rgb(0xE8AD4A),
                on_accent: rgb(0xFFFDFC),
                success: rgb(0x49C788),
                success_soft: rgba(0x49C78824),
                info: rgb(0x70ACF7),
                info_soft: rgba(0x70ACF724),
                danger: rgb(0xF46060),
                danger_soft: rgba(0xF4606026),
                warning: rgb(0xF2B84B),
                warning_soft: rgba(0xF2B84B26),
                neutral: rgb(0xA49391),
                neutral_soft: rgba(0xA4939122),
                drop_bg: rgba(0xE046461A),
                drop_border: rgba(0xE046467A),
                scrim: rgba(0x080406CC),
            },
            AppTheme::VektorObsidian => Self {
                dark: true,
                canvas: rgb(0x0B0F14),
                sidebar: rgba(0x0F151CE8),
                topbar: rgba(0x121922EC),
                card: rgba(0x151D27E6),
                card_alt: rgba(0x1C2633DC),
                card_hover: rgba(0x222E3EE8),
                card_active: rgba(0x2A384CF0),
                card_selected: rgba(0x183449EE),
                input_bg: rgba(0x0E141BF0),
                border: rgba(0x94B8D826),
                border_strong: rgba(0x94B8D844),
                hairline: rgba(0xD8ECFF1C),
                text: rgb(0xECF3FA),
                text_secondary: rgb(0xA6BACD),
                text_muted: rgb(0x6E8296),
                accent: rgb(0x38BDF8),
                accent_hover: rgb(0x56CBF9),
                accent_soft: rgba(0x38BDF826),
                comet_accent: rgb(0x2DD4BF),
                on_accent: rgb(0x07131D),
                success: rgb(0x34D399),
                success_soft: rgba(0x34D39924),
                info: rgb(0x60A5FA),
                info_soft: rgba(0x60A5FA24),
                danger: rgb(0xF87171),
                danger_soft: rgba(0xF8717124),
                warning: rgb(0xFBBF24),
                warning_soft: rgba(0xFBBF2424),
                neutral: rgb(0x94A3B8),
                neutral_soft: rgba(0x94A3B822),
                drop_bg: rgba(0x38BDF818),
                drop_border: rgba(0x38BDF870),
                scrim: rgba(0x05080CD0),
            },
        }
    }

    /// 超轻量单层利落卡片阴影（`blur_radius = 6px`，24–48 张卡片高频滚动稳健 60fps）。
    pub fn card_shadows(&self) -> Vec<BoxShadow> {
        if self.dark {
            vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.28),
                offset: point(px(0.), px(2.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
                inset: false,
            }]
        } else {
            vec![BoxShadow {
                color: hsla(0.08, 0.22, 0.14, 0.08),
                offset: point(px(0.), px(2.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
                inset: false,
            }]
        }
    }

    /// 居中浮层弹窗的深层空间阴影（单窗展示，保留层次纵深）。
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
