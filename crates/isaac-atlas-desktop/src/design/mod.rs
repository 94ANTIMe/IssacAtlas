//! IsaacAtlas v2.0 — Radical Editorial Design System (GPUI 工程定制版).
//!
//! 组件严格分层：
//! - `tokens`: 颜色、字阶、8px/4px 间距、硬边几何、字体与 `tnum` 等宽数字
//! - `foundation`: 基础原子组件（Typography, Divider, StatusBadge, Kbd, ProgressStrip, HardButton）
//! - `functional`: 功能组件（DataRow, ResizableWorkspace, InspectorShell, DiffChip, ResultBlock, QuickPreview）
//! - `editorial`: 编辑表现组件（DisplayHeading, SectionMarker, OversizedMetric, GraphicDivider, DiagonalAccent, EditorialBlock, IndexNumber）
//! - `motion`: 单点克制动效与 `gpui_base::reduce_motion` 桥接
//! - `command_palette`: 全局 `Ctrl+K` 工作站命令中枢

#[allow(dead_code)]
pub mod command_palette;
#[allow(dead_code)]
pub mod editorial;
#[allow(dead_code)]
pub mod foundation;
#[allow(dead_code)]
pub mod functional;
#[allow(dead_code)]
pub mod motion;
#[allow(dead_code)]
pub mod tokens;

use std::borrow::Cow;
use std::sync::Arc;

use gpui_kit::*;

/// 启动时注册内嵌的轻量化开源字体（SIL OFL-1.1：Inter + IBM Plex Mono，总计约 1.1 MB）。
/// 中文字符由 Windows DirectWrite 自动回退至系统已安装的 MiSans / 思源黑体 / 微软雅黑 UI。
pub fn register_bundled_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/IBMPlexMono-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/IBMPlexMono-SemiBold.ttf")),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("IsaacAtlas: 字体注册回退至系统默认字体: {err:?}");
    }
}

/// 启用 OpenType 等宽数字特性（`tnum`），保证所有百分比、计数器与表格数值垂直齐整。
pub fn tabular_nums() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

#[cfg(test)]
mod tests {
    use crate::app_state::NavLayout;
    use crate::style::{AppTheme, Palette};
    use gpui_kit::rgb;

    #[test]
    fn v2_palettes_are_solid_hard_edge_and_distinct() {
        for theme in AppTheme::ALL {
            let p = Palette::new(theme);
            assert!(
                (p.card.a - 1.0).abs() < 1e-4,
                "{theme:?} card surface must be solid (non-frosted)"
            );
            assert!(
                (p.topbar.a - 1.0).abs() < 1e-4,
                "{theme:?} topbar must be solid"
            );
            assert!(
                p.card_shadows().is_empty(),
                "{theme:?} default containers must have zero floating shadows"
            );
            assert_ne!(p.canvas, p.text, "{theme:?} canvas and ink must differ");
        }
        // Parchment baseline exact v2.0 hex match
        let parch = Palette::new(AppTheme::Parchment);
        assert_eq!(parch.canvas, rgb(0xE8E0CE));
        assert_eq!(parch.card, rgb(0xF5F0E5));
        assert_eq!(parch.text, rgb(0x292722));
        assert_eq!(parch.accent, rgb(0xB84F1F));
    }

    #[test]
    fn v2_nav_layout_defaults_to_horizontal_and_parses_legacy() {
        assert_eq!(NavLayout::default(), NavLayout::TopCapsule);
        assert_eq!(NavLayout::from_str("top_bar"), NavLayout::TopCapsule);
        assert_eq!(NavLayout::from_str("top_capsule"), NavLayout::TopCapsule);
        assert_eq!(NavLayout::from_str("sidebar"), NavLayout::Sidebar);
    }

    #[test]
    fn bundled_fonts_are_under_budget_and_non_empty() {
        let inter = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
        let plex_reg = include_bytes!("../../assets/fonts/IBMPlexMono-Regular.ttf");
        let plex_sb = include_bytes!("../../assets/fonts/IBMPlexMono-SemiBold.ttf");
        let total = inter.len() + plex_reg.len() + plex_sb.len();
        assert!(inter.len() > 50_000 && plex_reg.len() > 50_000 && plex_sb.len() > 50_000);
        assert!(
            total < 1_500_000,
            "Embedded fonts total ({total} bytes) must remain lightweight (< 1.5 MB)"
        );
    }
}
