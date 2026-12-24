//! IsaacAtlas v0.5.0 原版游戏主题底纹板、房间徽章水印与零每帧 PathBuilder 背景层。
//!
//! - 优先从 `IconCache.themes` 加载真实原版以撒解包纹理底板（`*_bg` / `*_emblem` / `*_door`），
//!   缺失时无缝回退至编译期内嵌资源；
//! - `render_theme_backdrop` 全程纯 `div()` + `img()` 合成，零 `PathBuilder`、零每帧 Canvas 回调。

use std::sync::Arc;

use gpui_kit::{prelude::*, *};

use crate::platform::{self, IconCache};
use crate::style::AppTheme;

/// 预加载进内存的四主题材质与插画包（启动时构造一次，零运行时磁盘 I/O）。
#[derive(Clone)]
pub struct ThemeArtworkBundle {
    pub parchment_scene: Arc<Image>,
    pub angel_scene: Arc<Image>,
    pub devil_scene: Arc<Image>,
    pub parchment_door: Arc<Image>,
    pub angel_door: Arc<Image>,
    pub devil_door: Arc<Image>,
    pub obsidian_door: Option<Arc<Image>>,
    pub parchment_bg: Option<Arc<Image>>,
    pub angel_bg: Option<Arc<Image>>,
    pub devil_bg: Option<Arc<Image>>,
    pub obsidian_bg: Option<Arc<Image>>,
    pub parchment_emblem: Option<Arc<Image>>,
    pub angel_emblem: Option<Arc<Image>>,
    pub devil_emblem: Option<Arc<Image>>,
    pub obsidian_emblem: Option<Arc<Image>>,
}

impl ThemeArtworkBundle {
    /// 加载主题素材包：自动扫描本地/工作区图标库中的 `themes/` 原版材质，缺失项回退内置插画。
    pub fn load() -> Self {
        let cache = platform::build_icon_cache();
        Self::load_with_icon_cache(&cache)
    }

    /// 复用已扫描好的 `IconCache` 加载全部原版主题纹理底板、水印与房门图标（零重复扫盘）。
    pub fn load_with_icon_cache(cache: &IconCache) -> Self {
        let load_theme_opt = |key: &str| -> Option<Arc<Image>> {
            cache
                .themes
                .get(key)
                .and_then(|path| platform::load_image_from_path(path))
        };

        let embedded_parchment_scene = Arc::new(Image::from_bytes(
            ImageFormat::Jpeg,
            include_bytes!("../assets/themes/parchment_scene.jpg").to_vec(),
        ));
        let embedded_angel_scene = Arc::new(Image::from_bytes(
            ImageFormat::Jpeg,
            include_bytes!("../assets/themes/angel_scene.jpg").to_vec(),
        ));
        let embedded_devil_scene = Arc::new(Image::from_bytes(
            ImageFormat::Jpeg,
            include_bytes!("../assets/themes/devil_scene.jpg").to_vec(),
        ));

        let embedded_parchment_door = Arc::new(Image::from_bytes(
            ImageFormat::Jpeg,
            include_bytes!("../assets/themes/parchment_door.jpg").to_vec(),
        ));
        let embedded_angel_door = Arc::new(Image::from_bytes(
            ImageFormat::Jpeg,
            include_bytes!("../assets/themes/angel_door.jpg").to_vec(),
        ));
        let embedded_devil_door = Arc::new(Image::from_bytes(
            ImageFormat::Jpeg,
            include_bytes!("../assets/themes/devil_door.jpg").to_vec(),
        ));

        Self {
            parchment_scene: embedded_parchment_scene,
            angel_scene: embedded_angel_scene,
            devil_scene: embedded_devil_scene,
            parchment_door: load_theme_opt("parchment_door").unwrap_or(embedded_parchment_door),
            angel_door: load_theme_opt("angel_door").unwrap_or(embedded_angel_door),
            devil_door: load_theme_opt("devil_door").unwrap_or(embedded_devil_door),
            obsidian_door: load_theme_opt("obsidian_door"),
            parchment_bg: load_theme_opt("parchment_bg"),
            angel_bg: load_theme_opt("angel_bg"),
            devil_bg: load_theme_opt("devil_bg"),
            obsidian_bg: load_theme_opt("obsidian_bg"),
            parchment_emblem: load_theme_opt("parchment_emblem"),
            angel_emblem: load_theme_opt("angel_emblem"),
            devil_emblem: load_theme_opt("devil_emblem"),
            obsidian_emblem: load_theme_opt("obsidian_emblem"),
        }
    }

    pub fn bg_plate_for(&self, theme: AppTheme) -> Option<Arc<Image>> {
        match theme {
            AppTheme::Parchment => self.parchment_bg.clone(),
            AppTheme::AngelRoom => self.angel_bg.clone(),
            AppTheme::DevilRoom => self.devil_bg.clone(),
            AppTheme::VektorObsidian => self.obsidian_bg.clone(),
        }
    }

    pub fn emblem_for(&self, theme: AppTheme) -> Option<Arc<Image>> {
        match theme {
            AppTheme::Parchment => self.parchment_emblem.clone(),
            AppTheme::AngelRoom => self.angel_emblem.clone(),
            AppTheme::DevilRoom => self.devil_emblem.clone(),
            AppTheme::VektorObsidian => self.obsidian_emblem.clone(),
        }
    }

    pub fn scene_for(&self, theme: AppTheme) -> Arc<Image> {
        match theme {
            AppTheme::Parchment => self.parchment_scene.clone(),
            AppTheme::AngelRoom => self.angel_scene.clone(),
            AppTheme::DevilRoom => self.devil_scene.clone(),
            AppTheme::VektorObsidian => self
                .obsidian_bg
                .clone()
                .unwrap_or_else(|| self.devil_scene.clone()),
        }
    }

    pub fn door_for(&self, theme: AppTheme) -> Arc<Image> {
        match theme {
            AppTheme::Parchment => self.parchment_door.clone(),
            AppTheme::AngelRoom => self.angel_door.clone(),
            AppTheme::DevilRoom => self.devil_door.clone(),
            AppTheme::VektorObsidian => self
                .obsidian_door
                .clone()
                .or_else(|| self.obsidian_bg.clone())
                .unwrap_or_else(|| self.devil_door.clone()),
        }
    }
}

#[allow(dead_code)]
pub struct ThemeLoreMeta {
    pub room_title_zh: &'static str,
    pub room_badge_zh: &'static str,
    pub room_flavor_zh: &'static str,
    pub banner_scrim_rgb: (f32, f32, f32),
    pub banner_border: Rgba,
    pub banner_text: Rgba,
    pub banner_subtext: Rgba,
    pub badge_fg: Rgba,
    pub badge_bg: Rgba,
}

pub fn theme_lore(theme: AppTheme) -> ThemeLoreMeta {
    match theme {
        AppTheme::Parchment => ThemeLoreMeta {
            room_title_zh: "地下室与宝箱房手记",
            room_badge_zh: "羊皮纸 · 地下室",
            room_flavor_zh: "暖黄羊皮纸 · 宝箱金门与 D6 涂鸦",
            banner_scrim_rgb: (0.918, 0.882, 0.812),
            banner_border: rgba(0xB5501770),
            banner_text: rgb(0x1E1812),
            banner_subtext: rgb(0x52463A),
            badge_fg: rgb(0x9B4210),
            badge_bg: rgba(0xD89B1E32),
        },
        AppTheme::AngelRoom => ThemeLoreMeta {
            room_title_zh: "天使圣殿",
            room_badge_zh: "天使房 · 大教堂",
            room_flavor_zh: "苍白大理石 · 彩窗圣光与蓝火",
            banner_scrim_rgb: (0.867, 0.906, 0.941),
            banner_border: rgba(0xD89B1E88),
            banner_text: rgb(0x152736),
            banner_subtext: rgb(0x284C64),
            badge_fg: rgb(0x8F6306),
            badge_bg: rgba(0xD89B1E34),
        },
        AppTheme::DevilRoom => ThemeLoreMeta {
            room_title_zh: "猩红契约祭坛",
            room_badge_zh: "恶魔房 · 阴间",
            room_flavor_zh: "黑曜石地砖 · 羊角雕像与地狱红火",
            banner_scrim_rgb: (0.078, 0.055, 0.063),
            banner_border: rgba(0xE0464694),
            banner_text: rgb(0xF5ECEA),
            banner_subtext: rgb(0xC5B0AD),
            badge_fg: rgb(0xFF8C7A),
            badge_bg: rgba(0xE0464642),
        },
        AppTheme::VektorObsidian => ThemeLoreMeta {
            room_title_zh: "曜石暗夜",
            room_badge_zh: "精密磨砂工作台",
            room_flavor_zh: "CzC8bNie 典雅暗色磨砂材质，极简克制、专注数据",
            banner_scrim_rgb: (0.043, 0.059, 0.078),
            banner_border: rgba(0x38BDF870),
            banner_text: rgb(0xECF3FA),
            banner_subtext: rgb(0xA6BACD),
            badge_fg: rgb(0x56CBF9),
            badge_bg: rgba(0x38BDF82E),
        },
    }
}

/// 窗口级原版游戏纹理底板 + 右下角典雅原版徽章水印（纯 GPUI `div` + `img`，零每帧 PathBuilder / Canvas 回调）。
pub fn render_theme_backdrop(bundle: &ThemeArtworkBundle, theme: AppTheme) -> Div {
    let plate_opacity = match theme {
        AppTheme::Parchment => 0.44,
        AppTheme::AngelRoom => 0.42,
        AppTheme::DevilRoom => 0.48,
        AppTheme::VektorObsidian => 0.56,
    };

    let mut layer = div().absolute().inset_0().overflow_hidden();

    if let Some(bg_plate) = bundle.bg_plate_for(theme) {
        layer = layer.child(
            div()
                .absolute()
                .inset_0()
                .opacity(plate_opacity)
                .child(img(bg_plate).size_full().object_fit(ObjectFit::Cover)),
        );
    }

    if let Some(emblem) = bundle.emblem_for(theme) {
        layer = layer.child(
            div()
                .absolute()
                .right(px(28.))
                .bottom(px(20.))
                .w(px(196.))
                .h(px(196.))
                .flex()
                .items_end()
                .justify_end()
                .opacity(0.13)
                .child(img(emblem).size_full().object_fit(ObjectFit::Contain)),
        );
    }

    layer
}

/// 兼容旧调用的零开销占位（Phase 2 统一切换至 `render_theme_backdrop(&self.theme_art, self.state.theme)`）。
#[allow(dead_code)]
pub fn render_room_ambient_canvas(_theme: AppTheme) -> Div {
    div().absolute().inset_0()
}

/// 丝滑无接缝的横幅左侧可读性渐变罩层（左侧稳健托底文字，右侧平滑透出房间插画）。
#[allow(dead_code)]
pub fn render_banner_scrim(theme: AppTheme) -> impl IntoElement {
    let (r, g, b) = theme_lore(theme).banner_scrim_rgb;
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width).max(1.0);
            let h = f32::from(bounds.size.height).max(1.0);

            let solid_w = (w * 0.28).min(310.0);
            let fade_w = (w * 0.34).min(320.0);
            let mut left_pb = PathBuilder::fill();
            left_pb.move_to(point(px(x0), px(y0)));
            left_pb.line_to(point(px(x0 + solid_w), px(y0)));
            left_pb.line_to(point(px(x0 + solid_w), px(y0 + h)));
            left_pb.line_to(point(px(x0), px(y0 + h)));
            left_pb.close();
            if let Ok(path) = left_pb.build() {
                window.paint_path(path, Rgba { r, g, b, a: 0.90 });
            }

            let slices = 24usize;
            let step = fade_w / slices as f32;
            for i in 0..slices {
                let t = (i as f32 + 0.5) / slices as f32;
                let ease = 0.5 * (1.0 + (t * std::f32::consts::PI).cos());
                let alpha = 0.90 * ease;
                if alpha <= 0.008 {
                    continue;
                }
                let sx = x0 + solid_w + i as f32 * step;
                let mut pb = PathBuilder::fill();
                pb.move_to(point(px(sx), px(y0)));
                pb.line_to(point(px(sx + step + 0.8), px(y0)));
                pb.line_to(point(px(sx + step + 0.8), px(y0 + h)));
                pb.line_to(point(px(sx), px(y0 + h)));
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, Rgba { r, g, b, a: alpha });
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

/// 房间专属的卡片四角建筑雕饰线（保留供可选横幅调用）。
#[allow(dead_code)]
pub fn render_card_corner_ornament(theme: AppTheme) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let x0 = f32::from(bounds.origin.x) + 8.0;
            let y0 = f32::from(bounds.origin.y) + 8.0;
            let x1 = f32::from(bounds.origin.x) + f32::from(bounds.size.width) - 8.0;
            let y1 = f32::from(bounds.origin.y) + f32::from(bounds.size.height) - 8.0;
            let arm = 16.0_f32;

            let color = match theme {
                AppTheme::Parchment => rgba(0xB5501755),
                AppTheme::AngelRoom => rgba(0xD89B1E70),
                AppTheme::DevilRoom => rgba(0xE0464678),
                AppTheme::VektorObsidian => rgba(0x38BDF855),
            };

            let mut pb = PathBuilder::stroke(px(1.6));
            pb.move_to(point(px(x0), px(y0 + arm)));
            pb.line_to(point(px(x0), px(y0)));
            pb.line_to(point(px(x0 + arm), px(y0)));

            pb.move_to(point(px(x1 - arm), px(y0)));
            pb.line_to(point(px(x1), px(y0)));
            pb.line_to(point(px(x1), px(y0 + arm)));

            pb.move_to(point(px(x0), px(y1 - arm)));
            pb.line_to(point(px(x0), px(y1)));
            pb.line_to(point(px(x0 + arm), px(y1)));

            pb.move_to(point(px(x1 - arm), px(y1)));
            pb.line_to(point(px(x1), px(y1)));
            pb.line_to(point(px(x1), px(y1 - arm)));

            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .inset_0()
}
