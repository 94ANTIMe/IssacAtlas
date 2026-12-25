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
        crate::design::tokens::build_palette(theme)
    }

    /// 开放画布容器默认零阴影，依靠色调与留白分层。
    pub fn card_shadows(&self) -> Vec<BoxShadow> {
        Vec::new()
    }

    /// 独立浮起面板（Inspector、悬浮预览条、动态批量条）的轻柔环境影。
    pub fn floating_shadows(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, if self.dark { 0.34 } else { 0.09 }),
            offset: point(px(0.), px(6.)),
            blur_radius: px(20.),
            spread_radius: px(-4.),
            inset: false,
        }]
    }

    /// 浮动窗口（命令中枢、存档浮层、危险确认弹窗）的柔和空间投影。
    pub fn modal_shadows(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, if self.dark { 0.52 } else { 0.18 }),
            offset: point(px(0.), px(14.)),
            blur_radius: px(36.),
            spread_radius: px(-6.),
            inset: false,
        }]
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
