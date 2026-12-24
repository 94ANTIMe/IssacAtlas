//! IsaacAtlas 三套真实房间主题的专属插画资源与 GPUI 建筑氛围画布。
//!
//! 让「羊皮纸 / 天使房 / 恶魔房」不再是单纯的色板切换，而是拥有各自独立的手绘房间全景画、
//! 经典房门徽章画、以及窗口级 GPU 建筑氛围光效（圣堂光柱 / 地狱余烬裂纹 / 地下室手记格纹）。

use std::sync::Arc;

use gpui_kit::{prelude::*, *};

use crate::style::AppTheme;

/// 预加载进内存的三主题插画包（仅在应用启动时构造一次，零运行时磁盘 I/O）。
#[derive(Clone)]
pub struct ThemeArtworkBundle {
    pub parchment_scene: Arc<Image>,
    pub angel_scene: Arc<Image>,
    pub devil_scene: Arc<Image>,
    pub parchment_door: Arc<Image>,
    pub angel_door: Arc<Image>,
    pub devil_door: Arc<Image>,
}

impl ThemeArtworkBundle {
    pub fn load() -> Self {
        Self {
            parchment_scene: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                include_bytes!("../assets/themes/parchment_scene.jpg").to_vec(),
            )),
            angel_scene: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                include_bytes!("../assets/themes/angel_scene.jpg").to_vec(),
            )),
            devil_scene: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                include_bytes!("../assets/themes/devil_scene.jpg").to_vec(),
            )),
            parchment_door: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                include_bytes!("../assets/themes/parchment_door.jpg").to_vec(),
            )),
            angel_door: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                include_bytes!("../assets/themes/angel_door.jpg").to_vec(),
            )),
            devil_door: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                include_bytes!("../assets/themes/devil_door.jpg").to_vec(),
            )),
        }
    }

    pub fn scene_for(&self, theme: AppTheme) -> Arc<Image> {
        match theme {
            AppTheme::Parchment => self.parchment_scene.clone(),
            AppTheme::AngelRoom => self.angel_scene.clone(),
            AppTheme::DevilRoom => self.devil_scene.clone(),
        }
    }

    pub fn door_for(&self, theme: AppTheme) -> Arc<Image> {
        match theme {
            AppTheme::Parchment => self.parchment_door.clone(),
            AppTheme::AngelRoom => self.angel_door.clone(),
            AppTheme::DevilRoom => self.devil_door.clone(),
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
            banner_scrim_rgb: (0.969, 0.945, 0.898),
            banner_border: rgba(0xC59B5688),
            banner_text: rgb(0x241B12),
            banner_subtext: rgb(0x5B4B39),
            badge_fg: rgb(0x9C5314),
            badge_bg: rgba(0xE8AD2E38),
        },
        AppTheme::AngelRoom => ThemeLoreMeta {
            room_title_zh: "天使圣殿",
            room_badge_zh: "天使房 · 大教堂",
            room_flavor_zh: "苍白大理石 · 彩窗圣光与蓝火",
            banner_scrim_rgb: (0.925, 0.957, 0.980),
            banner_border: rgba(0xD8A22A88),
            banner_text: rgb(0x162938),
            banner_subtext: rgb(0x2F526A),
            badge_fg: rgb(0x8F6306),
            badge_bg: rgba(0xF2BE3A36),
        },
        AppTheme::DevilRoom => ThemeLoreMeta {
            room_title_zh: "猩红契约祭坛",
            room_badge_zh: "恶魔房 · 阴间",
            room_flavor_zh: "黑曜石地砖 · 羊角雕像与地狱红火",
            banner_scrim_rgb: (0.078, 0.055, 0.059),
            banner_border: rgba(0xC92A2A99),
            banner_text: rgb(0xF8ECEA),
            banner_subtext: rgb(0xD3B5B0),
            badge_fg: rgb(0xFF8C7A),
            badge_bg: rgba(0xC92A2A48),
        },
    }
}

/// 丝滑无接缝的横幅左侧可读性渐变罩层（左侧 0..30% 稳健托底文字，30%..62% 缓动消散至透明，完整透出右侧房间插画）。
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

            // 左侧稳健文字区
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

            // 24 段平滑余弦缓动消散带，彻底消除色带接缝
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

/// 窗口级 GPU 建筑氛围背景层（铺在右侧主工作区底层，不阻挡任何交互与文字可读性）。
pub fn render_room_ambient_canvas(theme: AppTheme) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, _cx| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width).max(1.0);
            let h = f32::from(bounds.size.height).max(1.0);

            match theme {
                AppTheme::AngelRoom => {
                    // 1. 大教堂斜向金色-柔白圣光束（两条温和低饱和光柱）
                    let mut ray1 = PathBuilder::fill();
                    ray1.move_to(point(px(x0 + w * 0.14), px(y0)));
                    ray1.line_to(point(px(x0 + w * 0.34), px(y0)));
                    ray1.line_to(point(px(x0 + w * 0.12), px(y0 + h)));
                    ray1.line_to(point(px(x0 - w * 0.06), px(y0 + h)));
                    ray1.close();
                    if let Ok(path) = ray1.build() {
                        window.paint_path(path, rgba(0xFFF6D422));
                    }

                    let mut ray2 = PathBuilder::fill();
                    ray2.move_to(point(px(x0 + w * 0.64), px(y0)));
                    ray2.line_to(point(px(x0 + w * 0.86), px(y0)));
                    ray2.line_to(point(px(x0 + w * 0.60), px(y0 + h)));
                    ray2.line_to(point(px(x0 + w * 0.42), px(y0 + h)));
                    ray2.close();
                    if let Ok(path) = ray2.build() {
                        window.paint_path(path, rgba(0xFFFFFF2A));
                    }

                    // 2. 右上角精致金色光环与教堂细纹
                    let cx_pt = x0 + w - 92.0;
                    let cy_pt = y0 + 78.0;
                    let mut halo = PathBuilder::stroke(px(1.5));
                    let segs = 36usize;
                    for i in 0..=segs {
                        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                        let pt = point(px(cx_pt + 64.0 * a.cos()), px(cy_pt + 64.0 * a.sin()));
                        if i == 0 {
                            halo.move_to(pt);
                        } else {
                            halo.line_to(pt);
                        }
                    }
                    if let Ok(path) = halo.build() {
                        window.paint_path(path, rgba(0xD8A22A22));
                    }

                    // 3. 底部极淡的蓝白大理石菱格地砖提示
                    let tile_h = 56.0_f32;
                    let tile_w = 88.0_f32;
                    let cols = (w / tile_w).ceil() as usize + 1;
                    for i in 0..cols {
                        if i % 2 == 0 {
                            let tx = x0 + i as f32 * tile_w;
                            let mut tile = PathBuilder::fill();
                            tile.move_to(point(px(tx), px(y0 + h - tile_h)));
                            tile.line_to(point(px(tx + tile_w * 0.5), px(y0 + h - tile_h * 0.5)));
                            tile.line_to(point(px(tx), px(y0 + h)));
                            tile.line_to(point(px(tx - tile_w * 0.5), px(y0 + h - tile_h * 0.5)));
                            tile.close();
                            if let Ok(path) = tile.build() {
                                window.paint_path(path, rgba(0x88AFCB18));
                            }
                        }
                    }
                }
                AppTheme::DevilRoom => {
                    // 1. 底部地狱红火上升余烬雾带（多阶叠加模拟柔和暖红辉光）
                    let band_specs: [(f32, u32); 3] = [
                        (180.0, 0xA81D1D0D),
                        (105.0, 0xC92A2A14),
                        (44.0, 0xE6422219),
                    ];
                    for (bh, hex) in band_specs {
                        let mut band = PathBuilder::fill();
                        band.move_to(point(px(x0), px(y0 + h - bh)));
                        band.line_to(point(px(x0 + w), px(y0 + h - bh)));
                        band.line_to(point(px(x0 + w), px(y0 + h)));
                        band.line_to(point(px(x0), px(y0 + h)));
                        band.close();
                        if let Ok(path) = band.build() {
                            window.paint_path(path, rgba(hex));
                        }
                    }

                    // 2. 右上角极隐晦的猩红双环炼金/硫磺火纹饰
                    let cx_pt = x0 + w - 96.0;
                    let cy_pt = y0 + 86.0;
                    for radius in [72.0_f32, 54.0_f32] {
                        let mut ring = PathBuilder::stroke(px(1.3));
                        let segs = 36usize;
                        for i in 0..=segs {
                            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                            let pt = point(px(cx_pt + radius * a.cos()), px(cy_pt + radius * a.sin()));
                            if i == 0 {
                                ring.move_to(pt);
                            } else {
                                ring.line_to(pt);
                            }
                        }
                        if let Ok(path) = ring.build() {
                            window.paint_path(path, rgba(0xD932321E));
                        }
                    }

                    // 3. 四角裂纹黑曜石地砖线条（克制低透明度）
                    let mut cracks = PathBuilder::stroke(px(1.2));
                    cracks.move_to(point(px(x0 + 14.0), px(y0 + h - 92.0)));
                    cracks.line_to(point(px(x0 + 68.0), px(y0 + h - 54.0)));
                    cracks.line_to(point(px(x0 + 132.0), px(y0 + h - 66.0)));
                    cracks.line_to(point(px(x0 + 176.0), px(y0 + h - 18.0)));
                    cracks.move_to(point(px(x0 + w - 18.0), px(y0 + h - 110.0)));
                    cracks.line_to(point(px(x0 + w - 82.0), px(y0 + h - 62.0)));
                    cracks.line_to(point(px(x0 + w - 148.0), px(y0 + h - 78.0)));
                    if let Ok(path) = cracks.build() {
                        window.paint_path(path, rgba(0xE0463222));
                    }
                }
                AppTheme::Parchment => {
                    // 1. 地下室羊皮纸手记极淡竖向红褐边线与横格线
                    let mut rules = PathBuilder::stroke(px(1.0));
                    let mut y = y0 + 52.0;
                    while y < y0 + h {
                        rules.move_to(point(px(x0 + 18.0), px(y)));
                        rules.line_to(point(px(x0 + w - 18.0), px(y)));
                        y += 44.0;
                    }
                    if let Ok(path) = rules.build() {
                        window.paint_path(path, rgba(0xA68B6614));
                    }

                    // 2. 右上角柔和暖金日照角晕
                    let mut glow = PathBuilder::fill();
                    glow.move_to(point(px(x0 + w * 0.68), px(y0)));
                    glow.line_to(point(px(x0 + w), px(y0)));
                    glow.line_to(point(px(x0 + w), px(y0 + h * 0.42)));
                    glow.close();
                    if let Ok(path) = glow.build() {
                        window.paint_path(path, rgba(0xF5C95414));
                    }
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

/// 房间专属的卡片四角建筑雕饰线（用于总览全景横幅与核心聚焦 Bento）。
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
                AppTheme::Parchment => rgba(0xB87A2455),
                AppTheme::AngelRoom => rgba(0xDDA32270),
                AppTheme::DevilRoom => rgba(0xE03A3A78),
            };

            let mut pb = PathBuilder::stroke(px(1.6));
            // 左上
            pb.move_to(point(px(x0), px(y0 + arm)));
            pb.line_to(point(px(x0), px(y0)));
            pb.line_to(point(px(x0 + arm), px(y0)));
            // 右上
            pb.move_to(point(px(x1 - arm), px(y0)));
            pb.line_to(point(px(x1), px(y0)));
            pb.line_to(point(px(x1), px(y0 + arm)));
            // 左下
            pb.move_to(point(px(x0), px(y1 - arm)));
            pb.line_to(point(px(x0), px(y1)));
            pb.line_to(point(px(x0 + arm), px(y1)));
            // 右下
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
