//! Pure Rust icon similarity finder built on `image` 0.25.
//!
//! Features:
//! - Canonical aspect-preserving premultiplied-alpha normalization with outer halo
//! - Perceptual OKLab color matching, exposure-invariant masked 3D ZNCC,
//!   background-composited gradient alignment, and silhouette/background consistency
//! - Works across dark, light, textured, and transparent backgrounds
//! - Automatic centered multi-scale + local refinement when `crop` is `None`
//! - Strict file size, image dimension, pixel count, and index memory limits

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use image::{ImageReader, Limits, RgbaImage};

/// Supported perceptual color filter names (12 canonical buckets).
pub const COLORS: &[&str] = &[
    "红", "橙", "黄", "绿", "青", "蓝", "紫", "粉", "棕", "白", "灰", "黑",
];

const NUM_COLORS: usize = 12;

/// Canonical feature grid: 20x20 icon box centered inside a 24x24 canvas (2px halo).
const GRID: usize = 24;
const INNER: usize = 20;
const PAD: usize = (GRID - INNER) / 2; // 2
const PIXELS: usize = GRID * GRID; // 576
const TOP_K: usize = 12;

/// Resource limits for reference icons.
const MAX_ICON_FILE_BYTES: u64 = 8 * 1024 * 1024; // 8 MiB
const MAX_ICON_DIM: u32 = 1024;
const MAX_ICON_PIXELS: u64 = 1_048_576; // 1M pixels
const MAX_ICON_DECODE_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB
const MAX_INDEX_ICONS: usize = 8192;

/// Resource limits for query screenshots.
const MAX_SCREENSHOT_FILE_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB
const MAX_SCREENSHOT_DIM: u32 = 8192;
const MAX_SCREENSHOT_PIXELS: u64 = 33_554_432; // 32M pixels (~8K)
const MAX_SCREENSHOT_DECODE_BYTES: u64 = 192 * 1024 * 1024; // 192 MiB

/// Centered multi-scale ratios relative to `min(width, height)` when `crop` is `None`.
const MULTI_SCALES: &[f32] = &[
    1.0, 0.82, 0.67, 0.54, 0.44, 0.35, 0.28, 0.22, 0.17, 0.13, 0.10, 0.075, 0.055, 0.04,
];

/// In-memory index of normalized icon descriptors and color tags.
#[derive(Debug, Clone, Default)]
pub struct IconIndex {
    entries: Vec<IconEntry>,
}

#[derive(Debug, Clone)]
struct IconEntry {
    id: u32,
    data: Box<IconData>,
    color_scores: [f32; NUM_COLORS],
    dominant_color: usize,
}

#[derive(Debug, Clone)]
struct IconData {
    lab: [[f32; 3]; PIXELS],
    alpha: [f32; PIXELS],
    mask_gmag: [f32; PIXELS],
    has_internal_bg: bool,
}

struct QueryPatch {
    lab: [[f32; 3]; PIXELS],
    alpha: [f32; PIXELS],
    in_bounds: [bool; PIXELS],
    gx: [[f32; 3]; PIXELS],
    gy: [[f32; 3]; PIXELS],
    has_alpha: bool,
    rim_bg: Option<([f32; 3], f32)>,
}

#[derive(Clone, Copy)]
struct WindowSpec {
    cx: f32,
    cy: f32,
    side: f32,
}

impl IconIndex {
    /// Load and index reference icons from `(id, path)` pairs.
    ///
    /// Invalid, missing, empty, or oversized images are skipped safely.
    /// Duplicate IDs keep the latest valid entry. Total indexed icons are capped
    /// at `MAX_INDEX_ICONS` to bound memory consumption.
    pub fn load(paths: &[(u32, PathBuf)]) -> Self {
        let mut entries: Vec<IconEntry> = Vec::with_capacity(paths.len().min(MAX_INDEX_ICONS));
        let mut id_to_idx: HashMap<u32, usize> = HashMap::new();

        for (id, path) in paths {
            let existing = id_to_idx.get(id).copied();
            if existing.is_none() && entries.len() >= MAX_INDEX_ICONS {
                break;
            }
            let Ok(rgba) = load_rgba_limited(
                path,
                MAX_ICON_FILE_BYTES,
                MAX_ICON_DIM,
                MAX_ICON_PIXELS,
                MAX_ICON_DECODE_BYTES,
            ) else {
                continue;
            };
            let Some(entry) = build_icon_entry(*id, &rgba) else {
                continue;
            };
            if let Some(idx) = existing {
                entries[idx] = entry;
            } else {
                let idx = entries.len();
                id_to_idx.insert(*id, idx);
                entries.push(entry);
            }
        }

        Self { entries }
    }

    /// Identify a single centered icon in `screenshot`.
    ///
    /// - `crop`: `Some((x, y, w, h))` searches inside that explicit region.
    /// - `None`: runs automatic centered multi-scale matching with local refinement.
    ///
    /// Returns up to 12 `(id, similarity)` pairs sorted by similarity descending,
    /// with similarity strictly clamped to `0.0..=1.0`.
    pub fn search(
        &self,
        screenshot: &Path,
        crop: Option<(u32, u32, u32, u32)>,
    ) -> Result<Vec<(u32, f32)>, String> {
        let rgba = load_rgba_limited(
            screenshot,
            MAX_SCREENSHOT_FILE_BYTES,
            MAX_SCREENSHOT_DIM,
            MAX_SCREENSHOT_PIXELS,
            MAX_SCREENSHOT_DECODE_BYTES,
        )?;

        let img_w = rgba.width();
        let img_h = rgba.height();

        if let Some((cx, cy, cw, ch)) = crop {
            validate_crop(cx, cy, cw, ch, img_w, img_h)?;
            if self.entries.is_empty() {
                return Ok(Vec::new());
            }
            let clip = (cx, cy, cw, ch);
            let windows = build_crop_windows(&rgba, clip);
            let mut best_scores = vec![0.0_f32; self.entries.len()];
            for win in windows {
                let patch = extract_query_patch(&rgba, clip, win);
                for (i, entry) in self.entries.iter().enumerate() {
                    let s = score_patch_vs_icon(&patch, &entry.data);
                    if s > best_scores[i] {
                        best_scores[i] = s;
                    }
                }
            }
            return Ok(rank_top_k(&self.entries, &best_scores));
        }

        if self.entries.is_empty() {
            return Ok(Vec::new());
        }

        let clip = (0, 0, img_w, img_h);
        let stage1_windows = build_auto_center_windows(&rgba);
        let mut best_scores = vec![0.0_f32; self.entries.len()];
        let mut window_peaks: Vec<(WindowSpec, f32)> = Vec::with_capacity(stage1_windows.len());

        for win in stage1_windows {
            let patch = extract_query_patch(&rgba, clip, win);
            let mut peak = 0.0_f32;
            for (i, entry) in self.entries.iter().enumerate() {
                let s = score_patch_vs_icon(&patch, &entry.data);
                if s > best_scores[i] {
                    best_scores[i] = s;
                }
                if s > peak {
                    peak = s;
                }
            }
            window_peaks.push((win, peak));
        }

        // Stage 2: refine local scale & slight center offset around the top windows
        // against the top candidate icons.
        window_peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
        let top_windows: Vec<WindowSpec> =
            window_peaks.into_iter().take(3).map(|(w, _)| w).collect();

        let mut cand_indices: Vec<usize> = (0..self.entries.len()).collect();
        cand_indices.sort_by(|&a, &b| {
            best_scores[b]
                .total_cmp(&best_scores[a])
                .then_with(|| self.entries[a].id.cmp(&self.entries[b].id))
        });
        cand_indices.truncate(48);

        let min_dim = img_w.min(img_h) as f32;
        let refined_windows =
            build_refinement_windows(&top_windows, img_w as f32, img_h as f32, min_dim);

        for win in refined_windows {
            let patch = extract_query_patch(&rgba, clip, win);
            for &idx in &cand_indices {
                let s = score_patch_vs_icon(&patch, &self.entries[idx].data);
                if s > best_scores[idx] {
                    best_scores[idx] = s;
                }
            }
        }

        Ok(rank_top_k(&self.entries, &best_scores))
    }

    /// Return icon IDs matching a color bucket name (sorted by prominence descending).
    ///
    /// Accepts any name in [`COLORS`], common Chinese variants (e.g. `"红色"`, `"金色"`),
    /// and case-insensitive English aliases (e.g. `"red"`, `"blue"`, `"gray"`).
    pub fn by_color(&self, name: &str) -> Vec<u32> {
        let Some(bucket) = resolve_color_bucket(name) else {
            return Vec::new();
        };
        let mut matched: Vec<(u32, f32)> = self
            .entries
            .iter()
            .filter_map(|e| {
                let score = e.color_scores[bucket];
                if score >= 0.18 || (e.dominant_color == bucket && score >= 0.10) {
                    Some((e.id, score))
                } else {
                    None
                }
            })
            .collect();

        matched.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        matched.into_iter().map(|(id, _)| id).collect()
    }
}

fn validate_crop(cx: u32, cy: u32, cw: u32, ch: u32, img_w: u32, img_h: u32) -> Result<(), String> {
    if cw == 0 || ch == 0 {
        return Err("crop width and height must be greater than zero".to_string());
    }
    if cx >= img_w
        || cy >= img_h
        || u64::from(cx) + u64::from(cw) > u64::from(img_w)
        || u64::from(cy) + u64::from(ch) > u64::from(img_h)
    {
        return Err(format!(
            "crop ({cx}, {cy}, {cw}, {ch}) is out of image bounds ({img_w}x{img_h})"
        ));
    }
    Ok(())
}

fn load_rgba_limited(
    path: &Path,
    max_file_bytes: u64,
    max_dim: u32,
    max_pixels: u64,
    max_alloc: u64,
) -> Result<RgbaImage, String> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("failed to read file metadata for {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("path is not a regular file: {}", path.display()));
    }
    if meta.len() == 0 {
        return Err(format!("image file is empty: {}", path.display()));
    }
    if meta.len() > max_file_bytes {
        return Err(format!(
            "image file size {} bytes exceeds limit {} bytes",
            meta.len(),
            max_file_bytes
        ));
    }

    let mut limits = Limits::default();
    limits.max_image_width = Some(max_dim);
    limits.max_image_height = Some(max_dim);
    limits.max_alloc = Some(max_alloc);

    let mut dim_reader = ImageReader::open(path)
        .map_err(|e| format!("failed to open image {}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| format!("failed to detect image format for {}: {e}", path.display()))?;
    dim_reader.limits(limits.clone());

    let (w, h) = dim_reader.into_dimensions().map_err(|e| {
        format!(
            "failed to read image dimensions for {}: {e}",
            path.display()
        )
    })?;
    if w == 0 || h == 0 {
        return Err(format!("image has zero dimensions: {w}x{h}"));
    }
    if w > max_dim || h > max_dim {
        return Err(format!(
            "image dimensions {w}x{h} exceed limit {max_dim}x{max_dim}"
        ));
    }
    let pixels = u64::from(w) * u64::from(h);
    if pixels > max_pixels {
        return Err(format!(
            "image pixel count {pixels} exceeds limit {max_pixels}"
        ));
    }

    let mut reader = ImageReader::open(path)
        .map_err(|e| format!("failed to open image {}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| format!("failed to detect image format for {}: {e}", path.display()))?;
    reader.limits(limits);

    let dyn_img = reader
        .decode()
        .map_err(|e| format!("failed to decode image {}: {e}", path.display()))?;
    let rgba = dyn_img.to_rgba8();

    let dw = rgba.width();
    let dh = rgba.height();
    if dw == 0
        || dh == 0
        || dw > max_dim
        || dh > max_dim
        || u64::from(dw) * u64::from(dh) > max_pixels
    {
        return Err(format!(
            "decoded image dimensions {dw}x{dh} exceed configured limits"
        ));
    }

    Ok(rgba)
}

fn build_icon_entry(id: u32, rgba: &RgbaImage) -> Option<IconEntry> {
    let bbox = alpha_bounding_box(rgba, (0, 0, rgba.width(), rgba.height()))?;
    let (bx, by, bw, bh) = bbox;
    let win = WindowSpec {
        cx: bx as f32 + bw as f32 * 0.5,
        cy: by as f32 + bh as f32 * 0.5,
        side: bw.max(bh) as f32,
    };

    let mut lab = [[0.0_f32; 3]; PIXELS];
    let mut alpha = [0.0_f32; PIXELS];
    let mut in_bounds = [false; PIXELS];
    sample_to_grid(
        rgba,
        (bx, by, bw, bh),
        win,
        &mut lab,
        &mut alpha,
        &mut in_bounds,
    );

    let mut fg_sum = 0.0_f32;
    for &a in &alpha {
        fg_sum += a;
    }
    if fg_sum < 1.0 {
        return None;
    }

    let mut inner_bg_sum = 0.0_f32;
    for y in PAD..(GRID - PAD) {
        for x in PAD..(GRID - PAD) {
            inner_bg_sum += 1.0 - alpha[y * GRID + x];
        }
    }

    let mut mask_gmag = [0.0_f32; PIXELS];
    for y in 1..(GRID - 1) {
        for x in 1..(GRID - 1) {
            let gx = 0.5 * (alpha[y * GRID + (x + 1)] - alpha[y * GRID + (x - 1)]);
            let gy = 0.5 * (alpha[(y + 1) * GRID + x] - alpha[(y - 1) * GRID + x]);
            mask_gmag[y * GRID + x] = (gx * gx + gy * gy).sqrt();
        }
    }

    let (color_scores, dominant_color) = compute_color_profile(rgba, bbox);

    Some(IconEntry {
        id,
        data: Box::new(IconData {
            lab,
            alpha,
            mask_gmag,
            has_internal_bg: inner_bg_sum > 4.0,
        }),
        color_scores,
        dominant_color,
    })
}

fn alpha_bounding_box(
    rgba: &RgbaImage,
    clip: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let (_, _, rw, rh) = clip;
    if rw == 0 || rh == 0 {
        return None;
    }
    if let Some(b) = alpha_bounding_box_thresh(rgba, clip, 16) {
        return Some(b);
    }
    alpha_bounding_box_thresh(rgba, clip, 1)
}

fn alpha_bounding_box_thresh(
    rgba: &RgbaImage,
    clip: (u32, u32, u32, u32),
    min_alpha: u8,
) -> Option<(u32, u32, u32, u32)> {
    let (rx, ry, rw, rh) = clip;
    let w = rgba.width() as usize;
    let raw: &[u8] = rgba.as_raw();
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;

    for y in ry..(ry + rh) {
        let row = y as usize * w;
        for x in rx..(rx + rw) {
            let a = raw[(row + x as usize) * 4 + 3];
            if a >= min_alpha {
                if x < min_x {
                    min_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if x > max_x {
                    max_x = x;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }

    if min_x <= max_x && min_y <= max_y {
        Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
    } else {
        None
    }
}

fn build_crop_windows(rgba: &RgbaImage, clip: (u32, u32, u32, u32)) -> Vec<WindowSpec> {
    let (cx, cy, cw, ch) = clip;
    let mut out = Vec::with_capacity(3);
    push_unique_window(
        &mut out,
        WindowSpec {
            cx: cx as f32 + cw as f32 * 0.5,
            cy: cy as f32 + ch as f32 * 0.5,
            side: cw.max(ch) as f32,
        },
    );

    if let Some((bx, by, bw, bh)) = alpha_bounding_box(rgba, clip) {
        if bw < cw || bh < ch {
            push_unique_window(
                &mut out,
                WindowSpec {
                    cx: bx as f32 + bw as f32 * 0.5,
                    cy: by as f32 + bh as f32 * 0.5,
                    side: bw.max(bh) as f32,
                },
            );
        }
    }

    if let Some((bx, by, bw, bh)) = uniform_bg_foreground_box(rgba, clip) {
        push_unique_window(
            &mut out,
            WindowSpec {
                cx: bx as f32 + bw as f32 * 0.5,
                cy: by as f32 + bh as f32 * 0.5,
                side: bw.max(bh) as f32,
            },
        );
    }

    out
}

fn build_auto_center_windows(rgba: &RgbaImage) -> Vec<WindowSpec> {
    let w = rgba.width();
    let h = rgba.height();
    let clip = (0, 0, w, h);
    let mut out = Vec::with_capacity(MULTI_SCALES.len() + 3);

    // 1. Full frame (handles tight or direct icon screenshots).
    push_unique_window(
        &mut out,
        WindowSpec {
            cx: w as f32 * 0.5,
            cy: h as f32 * 0.5,
            side: w.max(h) as f32,
        },
    );

    // 2. Tight non-transparent bounding box if the screenshot has transparent margins.
    if let Some((bx, by, bw, bh)) = alpha_bounding_box(rgba, clip) {
        if bw < w || bh < h {
            push_unique_window(
                &mut out,
                WindowSpec {
                    cx: bx as f32 + bw as f32 * 0.5,
                    cy: by as f32 + bh as f32 * 0.5,
                    side: bw.max(bh) as f32,
                },
            );
        }
    }

    // 3. Uniform dark/light background foreground box when border is uniform.
    if let Some((bx, by, bw, bh)) = uniform_bg_foreground_box(rgba, clip) {
        push_unique_window(
            &mut out,
            WindowSpec {
                cx: bx as f32 + bw as f32 * 0.5,
                cy: by as f32 + bh as f32 * 0.5,
                side: bw.max(bh) as f32,
            },
        );
    }

    // 4. Centered multi-scale pyramid.
    let min_dim = w.min(h) as f32;
    let center_x = w as f32 * 0.5;
    let center_y = h as f32 * 0.5;
    for &ratio in MULTI_SCALES {
        let side = (min_dim * ratio).round();
        if side < 12.0 {
            continue;
        }
        push_unique_window(
            &mut out,
            WindowSpec {
                cx: center_x,
                cy: center_y,
                side,
            },
        );
    }

    out
}

fn build_refinement_windows(
    top_windows: &[WindowSpec],
    img_w: f32,
    img_h: f32,
    min_dim: f32,
) -> Vec<WindowSpec> {
    let mut out = Vec::with_capacity(top_windows.len() * 10);
    for &base in top_windows {
        for &sf in &[0.90_f32, 1.10_f32] {
            let side = (base.side * sf).clamp(8.0, img_w.max(img_h));
            push_unique_window(
                &mut out,
                WindowSpec {
                    cx: base.cx,
                    cy: base.cy,
                    side,
                },
            );
        }

        if base.side < min_dim * 0.95 {
            let step = (base.side * 0.08).max(1.5);
            let offsets = [
                (-step, 0.0),
                (step, 0.0),
                (0.0, -step),
                (0.0, step),
                (-step, -step),
                (step, -step),
                (-step, step),
                (step, step),
            ];
            for (dx, dy) in offsets {
                let cx = (base.cx + dx).clamp(base.side * 0.25, img_w - base.side * 0.25);
                let cy = (base.cy + dy).clamp(base.side * 0.25, img_h - base.side * 0.25);
                push_unique_window(
                    &mut out,
                    WindowSpec {
                        cx,
                        cy,
                        side: base.side,
                    },
                );
            }
        }
    }
    out
}

fn push_unique_window(list: &mut Vec<WindowSpec>, cand: WindowSpec) {
    if cand.side < 1.0 {
        return;
    }
    let dup = list.iter().any(|w| {
        (w.cx - cand.cx).abs() < 1.0
            && (w.cy - cand.cy).abs() < 1.0
            && (w.side - cand.side).abs() < 1.0
    });
    if !dup {
        list.push(cand);
    }
}

/// Detect a centered foreground bounding box inside a region whose outer border
/// has a nearly uniform dark or light color.
fn uniform_bg_foreground_box(
    rgba: &RgbaImage,
    clip: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let (rx, ry, rw, rh) = clip;
    if rw < 8 || rh < 8 {
        return None;
    }

    let img_w = rgba.width() as usize;
    let raw: &[u8] = rgba.as_raw();
    let mut border_labs: Vec<[f32; 3]> = Vec::with_capacity(128);
    let mut border_total = 0_usize;

    let step_x = (rw / 32).max(1);
    let step_y = (rh / 32).max(1);

    let mut sample_border = |x: u32, y: u32| {
        border_total += 1;
        let idx = (y as usize * img_w + x as usize) * 4;
        if raw[idx + 3] >= 200 {
            border_labs.push(srgb_u8_to_oklab(raw[idx], raw[idx + 1], raw[idx + 2]));
        }
    };

    let mut x = rx;
    while x < rx + rw {
        sample_border(x, ry);
        sample_border(x, ry + rh - 1);
        x += step_x;
    }
    let mut y = ry + 1;
    while y + 1 < ry + rh {
        sample_border(rx, y);
        sample_border(rx + rw - 1, y);
        y += step_y;
    }

    if border_labs.len() < 8 || border_labs.len() * 2 < border_total {
        return None;
    }

    let (bg_lab, mad) = median_and_mad_lab(&border_labs);
    if mad > 0.045 {
        return None;
    }

    let thresh = (0.045_f32).max(mad * 3.5);
    let scan_step = (rw.max(rh) / 256).max(1);

    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;

    let mut sy = ry;
    while sy < ry + rh {
        let row = sy as usize * img_w;
        let mut sx = rx;
        while sx < rx + rw {
            let idx = (row + sx as usize) * 4;
            if raw[idx + 3] >= 64 {
                let lab = srgb_u8_to_oklab(raw[idx], raw[idx + 1], raw[idx + 2]);
                if oklab_dist(lab, bg_lab) > thresh {
                    if sx < min_x {
                        min_x = sx;
                    }
                    if sy < min_y {
                        min_y = sy;
                    }
                    if sx > max_x {
                        max_x = sx;
                    }
                    if sy > max_y {
                        max_y = sy;
                    }
                }
            }
            sx += scan_step;
        }
        sy += scan_step;
    }

    if min_x > max_x || min_y > max_y {
        return None;
    }

    // Expand by scan_step to avoid clipping edges when strided.
    let bx0 = min_x.saturating_sub(scan_step - 1).max(rx);
    let by0 = min_y.saturating_sub(scan_step - 1).max(ry);
    let bx1 = (max_x + scan_step - 1).min(rx + rw - 1);
    let by1 = (max_y + scan_step - 1).min(ry + rh - 1);
    let bw = bx1 - bx0 + 1;
    let bh = by1 - by0 + 1;

    if bw < 4 || bh < 4 || (bw >= rw && bh >= rh) {
        return None;
    }
    Some((bx0, by0, bw, bh))
}

fn extract_query_patch(
    rgba: &RgbaImage,
    clip: (u32, u32, u32, u32),
    win: WindowSpec,
) -> QueryPatch {
    let mut lab = [[0.0_f32; 3]; PIXELS];
    let mut alpha = [0.0_f32; PIXELS];
    let mut in_bounds = [false; PIXELS];

    sample_to_grid(rgba, clip, win, &mut lab, &mut alpha, &mut in_bounds);

    let mut gx = [[0.0_f32; 3]; PIXELS];
    let mut gy = [[0.0_f32; 3]; PIXELS];
    for y in 1..(GRID - 1) {
        for x in 1..(GRID - 1) {
            let idx = y * GRID + x;
            let l = lab[idx - 1];
            let r = lab[idx + 1];
            let u = lab[idx - GRID];
            let d = lab[idx + GRID];
            gx[idx] = [
                0.5 * (r[0] - l[0]),
                0.5 * (r[1] - l[1]),
                0.5 * (r[2] - l[2]),
            ];
            gy[idx] = [
                0.5 * (d[0] - u[0]),
                0.5 * (d[1] - u[1]),
                0.5 * (d[2] - u[2]),
            ];
        }
    }

    let mut inner_transparent = 0_usize;
    let mut inner_opaque = 0_usize;
    for y in PAD..(GRID - PAD) {
        for x in PAD..(GRID - PAD) {
            let idx = y * GRID + x;
            if in_bounds[idx] {
                if alpha[idx] < 0.25 {
                    inner_transparent += 1;
                } else if alpha[idx] > 0.75 {
                    inner_opaque += 1;
                }
            }
        }
    }
    let has_alpha = inner_transparent >= 16 && inner_opaque >= 16;

    // Precompute outer 2px rim background statistics when opaque rim pixels exist.
    let mut rim_samples: Vec<[f32; 3]> = Vec::with_capacity(PIXELS - INNER * INNER);
    for y in 0..GRID {
        for x in 0..GRID {
            if x >= PAD && x < GRID - PAD && y >= PAD && y < GRID - PAD {
                continue;
            }
            let idx = y * GRID + x;
            if in_bounds[idx] && alpha[idx] > 0.5 {
                rim_samples.push(lab[idx]);
            }
        }
    }
    let rim_bg = if rim_samples.len() >= 16 {
        Some(median_and_mad_lab(&rim_samples))
    } else {
        None
    };

    QueryPatch {
        lab,
        alpha,
        in_bounds,
        gx,
        gy,
        has_alpha,
        rim_bg,
    }
}

/// Premultiplied linear-light resampler mapping `win` into the inner `INNER x INNER`
/// region of the `GRID x GRID` canonical buffer.
fn sample_to_grid(
    rgba: &RgbaImage,
    clip: (u32, u32, u32, u32),
    win: WindowSpec,
    out_lab: &mut [[f32; 3]; PIXELS],
    out_alpha: &mut [f32; PIXELS],
    out_in_bounds: &mut [bool; PIXELS],
) {
    let img_w = rgba.width() as usize;
    let raw: &[u8] = rgba.as_raw();
    let (cx0, cy0, cw, ch) = clip;
    let clip_x0 = cx0 as f32;
    let clip_y0 = cy0 as f32;
    let clip_x1 = (cx0 + cw) as f32;
    let clip_y1 = (cy0 + ch) as f32;

    let cell = (win.side / INNER as f32).max(1e-4);
    let origin_x = win.cx - (GRID as f32 * 0.5) * cell;
    let origin_y = win.cy - (GRID as f32 * 0.5) * cell;

    for gy in 0..GRID {
        let sy0 = origin_y + gy as f32 * cell;
        let sy1 = sy0 + cell;
        for gx in 0..GRID {
            let sx0 = origin_x + gx as f32 * cell;
            let sx1 = sx0 + cell;
            let idx = gy * GRID + gx;

            let (lin_rgb, a, in_frac) = if cell <= 1.0 {
                let px = 0.5 * (sx0 + sx1);
                let py = 0.5 * (sy0 + sy1);
                bilinear_sample_premul(raw, img_w, clip, px, py)
            } else if cell <= 10.0 {
                area_sample_premul(
                    raw, img_w, clip_x0, clip_y0, clip_x1, clip_y1, sx0, sy0, sx1, sy1,
                )
            } else {
                stratified_sample_premul(
                    raw, img_w, clip_x0, clip_y0, clip_x1, clip_y1, sx0, sy0, sx1, sy1,
                )
            };

            out_in_bounds[idx] = in_frac >= 0.5;
            out_alpha[idx] = a.clamp(0.0, 1.0);
            out_lab[idx] = linear_rgb_to_oklab(lin_rgb[0], lin_rgb[1], lin_rgb[2]);
        }
    }
}

fn fetch_pixel_linear_premul(
    raw: &[u8],
    img_w: usize,
    clip: (u32, u32, u32, u32),
    x: i32,
    y: i32,
) -> ([f32; 3], f32, f32) {
    let (cx0, cy0, cw, ch) = clip;
    if x < cx0 as i32 || y < cy0 as i32 || x >= (cx0 + cw) as i32 || y >= (cy0 + ch) as i32 {
        return ([0.0, 0.0, 0.0], 0.0, 0.0);
    }
    let idx = (y as usize * img_w + x as usize) * 4;
    let a = raw[idx + 3] as f32 * (1.0 / 255.0);
    let r = srgb_u8_to_linear(raw[idx]) * a;
    let g = srgb_u8_to_linear(raw[idx + 1]) * a;
    let b = srgb_u8_to_linear(raw[idx + 2]) * a;
    ([r, g, b], a, 1.0)
}

fn bilinear_sample_premul(
    raw: &[u8],
    img_w: usize,
    clip: (u32, u32, u32, u32),
    px: f32,
    py: f32,
) -> ([f32; 3], f32, f32) {
    let fx = px - 0.5;
    let fy = py - 0.5;
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let weights = [
        ((x0, y0), (1.0 - tx) * (1.0 - ty)),
        ((x0 + 1, y0), tx * (1.0 - ty)),
        ((x0, y0 + 1), (1.0 - tx) * ty),
        ((x0 + 1, y0 + 1), tx * ty),
    ];

    let mut r_sum = 0.0_f32;
    let mut g_sum = 0.0_f32;
    let mut b_sum = 0.0_f32;
    let mut a_sum = 0.0_f32;
    let mut in_sum = 0.0_f32;

    for ((x, y), w) in weights {
        let (rgb, a, in_b) = fetch_pixel_linear_premul(raw, img_w, clip, x, y);
        r_sum += rgb[0] * w;
        g_sum += rgb[1] * w;
        b_sum += rgb[2] * w;
        a_sum += a * w;
        in_sum += in_b * w;
    }

    if a_sum > 1e-6 {
        let inv = 1.0 / a_sum;
        ([r_sum * inv, g_sum * inv, b_sum * inv], a_sum, in_sum)
    } else {
        ([0.0, 0.0, 0.0], 0.0, in_sum)
    }
}

#[allow(clippy::too_many_arguments)]
fn area_sample_premul(
    raw: &[u8],
    img_w: usize,
    clip_x0: f32,
    clip_y0: f32,
    clip_x1: f32,
    clip_y1: f32,
    sx0: f32,
    sy0: f32,
    sx1: f32,
    sy1: f32,
) -> ([f32; 3], f32, f32) {
    let total_area = (sx1 - sx0) * (sy1 - sy0);
    let ox0 = sx0.max(clip_x0);
    let oy0 = sy0.max(clip_y0);
    let ox1 = sx1.min(clip_x1);
    let oy1 = sy1.min(clip_y1);

    if ox1 <= ox0 || oy1 <= oy0 || total_area <= 1e-8 {
        return ([0.0, 0.0, 0.0], 0.0, 0.0);
    }

    let ix0 = ox0.floor() as u32;
    let iy0 = oy0.floor() as u32;
    let ix1 = (ox1.ceil() as u32).saturating_sub(1);
    let iy1 = (oy1.ceil() as u32).saturating_sub(1);

    let mut r_sum = 0.0_f32;
    let mut g_sum = 0.0_f32;
    let mut b_sum = 0.0_f32;
    let mut a_sum = 0.0_f32;
    let mut in_area = 0.0_f32;

    for y in iy0..=iy1 {
        let wy = (oy1.min((y + 1) as f32) - oy0.max(y as f32)).max(0.0);
        if wy <= 0.0 {
            continue;
        }
        let row = y as usize * img_w;
        for x in ix0..=ix1 {
            let wx = (ox1.min((x + 1) as f32) - ox0.max(x as f32)).max(0.0);
            let w = wx * wy;
            if w <= 0.0 {
                continue;
            }
            let idx = (row + x as usize) * 4;
            let a = raw[idx + 3] as f32 * (1.0 / 255.0);
            let aw = a * w;
            r_sum += srgb_u8_to_linear(raw[idx]) * aw;
            g_sum += srgb_u8_to_linear(raw[idx + 1]) * aw;
            b_sum += srgb_u8_to_linear(raw[idx + 2]) * aw;
            a_sum += aw;
            in_area += w;
        }
    }

    let in_frac = (in_area / total_area).clamp(0.0, 1.0);
    let alpha = (a_sum / total_area).clamp(0.0, 1.0);
    if a_sum > 1e-6 {
        let inv = 1.0 / a_sum;
        ([r_sum * inv, g_sum * inv, b_sum * inv], alpha, in_frac)
    } else {
        ([0.0, 0.0, 0.0], 0.0, in_frac)
    }
}

#[allow(clippy::too_many_arguments)]
fn stratified_sample_premul(
    raw: &[u8],
    img_w: usize,
    clip_x0: f32,
    clip_y0: f32,
    clip_x1: f32,
    clip_y1: f32,
    sx0: f32,
    sy0: f32,
    sx1: f32,
    sy1: f32,
) -> ([f32; 3], f32, f32) {
    const SUB: usize = 8;
    let dx = (sx1 - sx0) / SUB as f32;
    let dy = (sy1 - sy0) / SUB as f32;

    let mut r_sum = 0.0_f32;
    let mut g_sum = 0.0_f32;
    let mut b_sum = 0.0_f32;
    let mut a_sum = 0.0_f32;
    let mut in_count = 0_usize;

    for j in 0..SUB {
        let py = sy0 + (j as f32 + 0.5) * dy;
        if py < clip_y0 || py >= clip_y1 {
            continue;
        }
        let iy = py.floor() as usize;
        let row = iy * img_w;
        for i in 0..SUB {
            let px = sx0 + (i as f32 + 0.5) * dx;
            if px < clip_x0 || px >= clip_x1 {
                continue;
            }
            let ix = px.floor() as usize;
            let idx = (row + ix) * 4;
            let a = raw[idx + 3] as f32 * (1.0 / 255.0);
            r_sum += srgb_u8_to_linear(raw[idx]) * a;
            g_sum += srgb_u8_to_linear(raw[idx + 1]) * a;
            b_sum += srgb_u8_to_linear(raw[idx + 2]) * a;
            a_sum += a;
            in_count += 1;
        }
    }

    let total = (SUB * SUB) as f32;
    let in_frac = in_count as f32 / total;
    let alpha = (a_sum / total).clamp(0.0, 1.0);
    if a_sum > 1e-6 {
        let inv = 1.0 / a_sum;
        ([r_sum * inv, g_sum * inv, b_sum * inv], alpha, in_frac)
    } else {
        ([0.0, 0.0, 0.0], 0.0, in_frac)
    }
}

fn score_patch_vs_icon(q: &QueryPatch, t: &IconData) -> f32 {
    // Determine effective background color and uniformity for this (Q, T) pair.
    let (est_bg, bg_mad, has_opaque_bg) = if let Some((bg, mad)) = q.rim_bg {
        (bg, mad, true)
    } else if !q.has_alpha && t.has_internal_bg {
        let mut inner_bg: Vec<[f32; 3]> = Vec::with_capacity(64);
        for y in PAD..(GRID - PAD) {
            for x in PAD..(GRID - PAD) {
                let idx = y * GRID + x;
                if t.alpha[idx] < 0.1 && q.in_bounds[idx] && q.alpha[idx] > 0.5 {
                    inner_bg.push(q.lab[idx]);
                }
            }
        }
        if inner_bg.len() >= 8 {
            let (bg, mad) = median_and_mad_lab(&inner_bg);
            (bg, mad, true)
        } else {
            ([0.0, 0.0, 0.0], 0.0, false)
        }
    } else {
        ([0.0, 0.0, 0.0], 0.0, false)
    };

    // 1. Masked foreground perceptual color similarity (with background blending for semi-transparent pixels).
    let mut err_sum = 0.0_f32;
    let mut w_sum = 0.0_f32;
    for i in 0..PIXELS {
        let ta = t.alpha[i];
        if ta <= 0.01 {
            continue;
        }
        w_sum += ta;
        if q.alpha[i] < 0.2 {
            err_sum += ta * 0.65;
        } else {
            let pred = if has_opaque_bg && ta < 0.99 {
                [
                    ta * t.lab[i][0] + (1.0 - ta) * est_bg[0],
                    ta * t.lab[i][1] + (1.0 - ta) * est_bg[1],
                    ta * t.lab[i][2] + (1.0 - ta) * est_bg[2],
                ]
            } else {
                t.lab[i]
            };
            err_sum += ta * oklab_dist(q.lab[i], pred);
        }
    }
    if w_sum <= 1e-6 {
        return 0.0;
    }
    let sim_color = (-3.6 * (err_sum / w_sum)).exp();

    // 2. Exposure-invariant masked 3D OKLab ZNCC over foreground pixels.
    let sim_zncc = compute_masked_zncc(q, t, has_opaque_bg.then_some(est_bg));

    // 3. Background-composited gradient alignment across interior + silhouette boundary.
    let sim_edge = compute_edge_similarity(q, t, est_bg, has_opaque_bg);

    // 4. Silhouette mask / background consistency.
    let sim_mask = if q.has_alpha || !has_opaque_bg {
        let mut inter = 0.0_f32;
        let mut sum_q = 0.0_f32;
        let mut sum_t = 0.0_f32;
        for y in PAD..(GRID - PAD) {
            for x in PAD..(GRID - PAD) {
                let i = y * GRID + x;
                let qa = if q.in_bounds[i] { q.alpha[i] } else { 0.0 };
                let ta = t.alpha[i];
                inter += qa.min(ta);
                sum_q += qa;
                sum_t += ta;
            }
        }
        if sum_q + sum_t > 1e-6 {
            (2.0 * inter / (sum_q + sum_t)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    } else {
        let mut bg_err = 0.0_f32;
        let mut bg_w_sum = 0.0_f32;
        for y in 1..(GRID - 1) {
            for x in 1..(GRID - 1) {
                let i = y * GRID + x;
                let bw = 1.0 - t.alpha[i];
                if bw > 0.05 && q.in_bounds[i] && q.alpha[i] > 0.5 {
                    bg_err += bw * oklab_dist(q.lab[i], est_bg);
                    bg_w_sum += bw;
                }
            }
        }
        if bg_w_sum > 1e-6 {
            let mean_bg_err = bg_err / bg_w_sum;
            let excess = (mean_bg_err - 1.2 * bg_mad).max(0.0);
            (-4.0 * excess).exp()
        } else {
            1.0
        }
    };

    // Soften background penalty slightly when background is heavily textured.
    let bg_reliability = if has_opaque_bg && !q.has_alpha {
        1.0 / (1.0 + 3.0 * bg_mad)
    } else {
        1.0
    };
    let w_mask = 0.16 * bg_reliability;
    let w_color = 0.42 + (0.16 - w_mask) * 0.5;
    let w_zncc = 0.22 + (0.16 - w_mask) * 0.25;
    let w_edge = 0.20 + (0.16 - w_mask) * 0.25;

    let score = w_color * sim_color + w_zncc * sim_zncc + w_edge * sim_edge + w_mask * sim_mask;
    if score.is_finite() {
        score.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn compute_masked_zncc(q: &QueryPatch, t: &IconData, bg: Option<[f32; 3]>) -> f32 {
    // A partially covered pixel on an opaque screenshot contains the backdrop.
    // Compare the same composite on both sides so flat-color icons retain edges.
    let sample = |i: usize, c: usize| match bg {
        Some(b) => t.alpha[i] * t.lab[i][c] + (1. - t.alpha[i]) * b[c],
        None => t.lab[i][c],
    };
    let mut use_solid_thresh = 0.25_f32;
    let mut solid_w = 0.0_f32;
    for i in 0..PIXELS {
        if t.alpha[i] >= use_solid_thresh && q.alpha[i] >= 0.2 {
            solid_w += t.alpha[i];
        }
    }
    if solid_w < 2.0 {
        use_solid_thresh = 0.01;
        solid_w = 0.0;
        for i in 0..PIXELS {
            if t.alpha[i] >= use_solid_thresh && q.alpha[i] >= 0.2 {
                solid_w += t.alpha[i];
            }
        }
    }
    if solid_w < 1e-4 {
        return 0.0;
    }

    let mut mean_t = [0.0_f32; 3];
    let mut mean_q = [0.0_f32; 3];
    for i in 0..PIXELS {
        let w = t.alpha[i];
        if w < use_solid_thresh || q.alpha[i] < 0.2 {
            continue;
        }
        for c in 0..3 {
            mean_t[c] += w * sample(i, c);
            mean_q[c] += w * q.lab[i][c];
        }
    }
    let inv_w = 1.0 / solid_w;
    for c in 0..3 {
        mean_t[c] *= inv_w;
        mean_q[c] *= inv_w;
    }

    let mut cov = 0.0_f32;
    let mut var_t = 0.0_f32;
    let mut var_q = 0.0_f32;
    for i in 0..PIXELS {
        let w = t.alpha[i];
        if w < use_solid_thresh || q.alpha[i] < 0.2 {
            continue;
        }
        let dt0 = sample(i, 0) - mean_t[0];
        let dt1 = (sample(i, 1) - mean_t[1]) * 1.25;
        let dt2 = (sample(i, 2) - mean_t[2]) * 1.25;

        let dq0 = q.lab[i][0] - mean_q[0];
        let dq1 = (q.lab[i][1] - mean_q[1]) * 1.25;
        let dq2 = (q.lab[i][2] - mean_q[2]) * 1.25;

        cov += w * (dt0 * dq0 + dt1 * dq1 + dt2 * dq2);
        var_t += w * (dt0 * dt0 + dt1 * dt1 + dt2 * dt2);
        var_q += w * (dq0 * dq0 + dq1 * dq1 + dq2 * dq2);
    }

    let vt = var_t * inv_w;
    let vq = var_q * inv_w;
    const FLAT_EPS: f32 = 1.5e-4;

    if vt < FLAT_EPS && vq < FLAT_EPS {
        return 1.0;
    }
    if vt < FLAT_EPS || vq < FLAT_EPS {
        // One is uniform while the other has strong internal structure.
        let max_v = vt.max(vq);
        return (1.0 - (max_v / (FLAT_EPS * 8.0))).clamp(0.0, 1.0);
    }

    let denom = (var_t * var_q).sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (cov / denom).clamp(0.0, 1.0)
    }
}

fn compute_edge_similarity(
    q: &QueryPatch,
    t: &IconData,
    est_bg: [f32; 3],
    has_opaque_bg: bool,
) -> f32 {
    let mut t_comp = [[0.0_f32; 3]; PIXELS];
    let bg = if has_opaque_bg {
        est_bg
    } else {
        [0.0, 0.0, 0.0]
    };

    for i in 0..PIXELS {
        let a = t.alpha[i];
        t_comp[i] = [
            a * t.lab[i][0] + (1.0 - a) * bg[0],
            a * t.lab[i][1] + (1.0 - a) * bg[1],
            a * t.lab[i][2] + (1.0 - a) * bg[2],
        ];
    }

    let mut dot = 0.0_f32;
    let mut norm_t = 0.0_f32;
    let mut norm_q = 0.0_f32;

    for y in 1..(GRID - 1) {
        for x in 1..(GRID - 1) {
            let idx = y * GRID + x;
            if !q.in_bounds[idx]
                || !q.in_bounds[idx - 1]
                || !q.in_bounds[idx + 1]
                || !q.in_bounds[idx - GRID]
                || !q.in_bounds[idx + GRID]
            {
                continue;
            }
            let w = 1.0 + 1.5 * t.mask_gmag[idx];
            let l = t_comp[idx - 1];
            let r = t_comp[idx + 1];
            let u = t_comp[idx - GRID];
            let d = t_comp[idx + GRID];

            let tx = [
                0.5 * (r[0] - l[0]),
                0.5 * (r[1] - l[1]),
                0.5 * (r[2] - l[2]),
            ];
            let ty = [
                0.5 * (d[0] - u[0]),
                0.5 * (d[1] - u[1]),
                0.5 * (d[2] - u[2]),
            ];
            let qx = q.gx[idx];
            let qy = q.gy[idx];

            for c in 0..3 {
                dot += w * (tx[c] * qx[c] + ty[c] * qy[c]);
                norm_t += w * (tx[c] * tx[c] + ty[c] * ty[c]);
                norm_q += w * (qx[c] * qx[c] + qy[c] * qy[c]);
            }
        }
    }

    const EDGE_EPS: f32 = 1e-3;
    if norm_t < EDGE_EPS && norm_q < EDGE_EPS {
        // If template has a non-square internal silhouette, a completely flat opaque
        // query only produced zero template edges because est_bg matched the foreground.
        if t.has_internal_bg && !q.has_alpha {
            return 0.0;
        }
        return 1.0;
    }
    if norm_t < EDGE_EPS || norm_q < EDGE_EPS {
        return 0.0;
    }

    (dot / (norm_t * norm_q).sqrt()).clamp(0.0, 1.0)
}

fn rank_top_k(entries: &[IconEntry], scores: &[f32]) -> Vec<(u32, f32)> {
    let mut ranked: Vec<(u32, f32)> = entries
        .iter()
        .zip(scores.iter())
        .map(|(e, &s)| (e.id, s.clamp(0.0, 1.0)))
        .collect();

    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(TOP_K);
    ranked
}

fn median_and_mad_lab(samples: &[[f32; 3]]) -> ([f32; 3], f32) {
    let n = samples.len();
    let mut ls: Vec<f32> = Vec::with_capacity(n);
    let mut a_s: Vec<f32> = Vec::with_capacity(n);
    let mut bs: Vec<f32> = Vec::with_capacity(n);
    for s in samples {
        ls.push(s[0]);
        a_s.push(s[1]);
        bs.push(s[2]);
    }
    let med = [
        median_f32(&mut ls),
        median_f32(&mut a_s),
        median_f32(&mut bs),
    ];
    let mut dists: Vec<f32> = samples.iter().map(|&s| oklab_dist(s, med)).collect();
    let mad = median_f32(&mut dists);
    (med, mad)
}

fn median_f32(vals: &mut [f32]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals[mid]
    } else {
        0.5 * (vals[mid - 1] + vals[mid])
    }
}

#[inline]
fn oklab_dist(p: [f32; 3], q: [f32; 3]) -> f32 {
    let dl = p[0] - q[0];
    let da = p[1] - q[1];
    let db = p[2] - q[2];
    (dl * dl + 1.5 * da * da + 1.5 * db * db).sqrt()
}

#[inline]
fn srgb_u8_to_linear(v: u8) -> f32 {
    let c = v as f32 * (1.0 / 255.0);
    if c <= 0.04045 {
        c * (1.0 / 12.92)
    } else {
        ((c + 0.055) * (1.0 / 1.055)).powf(2.4)
    }
}

#[inline]
fn srgb_u8_to_oklab(r: u8, g: u8, b: u8) -> [f32; 3] {
    linear_rgb_to_oklab(
        srgb_u8_to_linear(r),
        srgb_u8_to_linear(g),
        srgb_u8_to_linear(b),
    )
}

#[inline]
fn linear_rgb_to_oklab(r: f32, g: f32, b: f32) -> [f32; 3] {
    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;

    let l_ = l.max(0.0).cbrt();
    let m_ = m.max(0.0).cbrt();
    let s_ = s.max(0.0).cbrt();

    [
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    ]
}

fn compute_color_profile(
    rgba: &RgbaImage,
    bbox: (u32, u32, u32, u32),
) -> ([f32; NUM_COLORS], usize) {
    let (bx, by, bw, bh) = bbox;
    let img_w = rgba.width();
    let img_h = rgba.height();
    let raw: &[u8] = rgba.as_raw();
    let mut hist = [0.0_f32; NUM_COLORS];
    let mut total = 0.0_f32;

    let is_transparent = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x >= img_w as i32 || y >= img_h as i32 {
            return true;
        }
        raw[(y as usize * img_w as usize + x as usize) * 4 + 3] < 64
    };

    for y in by..(by + bh) {
        let row = y as usize * img_w as usize;
        for x in bx..(bx + bw) {
            let idx = (row + x as usize) * 4;
            let a = raw[idx + 3];
            if a < 64 {
                continue;
            }
            let r = raw[idx] as f32 * (1.0 / 255.0);
            let g = raw[idx + 1] as f32 * (1.0 / 255.0);
            let b = raw[idx + 2] as f32 * (1.0 / 255.0);
            let max_c = r.max(g).max(b);

            // Downweight 1px dark silhouette outlines common in pixel-art icons so
            // brightly colored sprites with black outlines are not tagged primarily black.
            let ix = x as i32;
            let iy = y as i32;
            let is_border = is_transparent(ix - 1, iy)
                || is_transparent(ix + 1, iy)
                || is_transparent(ix, iy - 1)
                || is_transparent(ix, iy + 1);
            let mut weight = a as f32 * (1.0 / 255.0);
            if is_border && max_c < 0.22 {
                weight *= 0.15;
            }

            let bucket = classify_rgb_color(r, g, b);
            hist[bucket] += weight;
            total += weight;
        }
    }

    if total > 1e-6 {
        let inv = 1.0 / total;
        for h in &mut hist {
            *h *= inv;
        }
    }

    let mut dom = 0_usize;
    let mut best = -1.0_f32;
    for (i, &v) in hist.iter().enumerate() {
        if v > best {
            best = v;
            dom = i;
        }
    }
    (hist, dom)
}

fn classify_rgb_color(r: f32, g: f32, b: f32) -> usize {
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let delta = max_c - min_c;
    let v = max_c;
    let l = 0.5 * (max_c + min_c);
    let s_hsv = if max_c > 1e-6 { delta / max_c } else { 0.0 };
    let s_hsl = if delta > 1e-6 {
        delta / (1.0 - (2.0 * l - 1.0).abs()).max(1e-6)
    } else {
        0.0
    };

    // Achromatic checks: 黑(11), 白(9), 灰(10)
    if v < 0.16 || (l < 0.14 && s_hsl < 0.45) {
        return 11; // 黑
    }
    if l > 0.86 && s_hsl < 0.25 && delta < 0.16 {
        return 9; // 白
    }
    if s_hsv < 0.16 || delta < 0.075 {
        if l < 0.20 {
            return 11; // 黑
        } else if l > 0.82 {
            return 9; // 白
        } else {
            return 10; // 灰
        }
    }

    let mut hue = if (max_c - r).abs() <= 1e-6 {
        60.0 * (((g - b) / delta) % 6.0)
    } else if (max_c - g).abs() <= 1e-6 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    if hue < 0.0 {
        hue += 360.0;
    }

    // Pink (粉, 7)
    if ((hue >= 305.0 || hue < 18.0) && l >= 0.62 && v >= 0.72)
        || (hue >= 322.0 && hue < 350.0 && l >= 0.50)
    {
        return 7;
    }

    // Brown (棕, 8)
    if (hue >= 10.0 && hue < 50.0 && (v < 0.62 || (l < 0.44 && s_hsv < 0.85)))
        || (hue < 15.0 && v < 0.42 && s_hsv < 0.70)
    {
        return 8;
    }

    if !(16.0..342.0).contains(&hue) {
        0 // 红
    } else if hue < 44.0 {
        1 // 橙
    } else if hue < 70.0 {
        if v < 0.50 && hue < 54.0 {
            8 // 棕
        } else {
            2 // 黄
        }
    } else if hue < 162.0 {
        3 // 绿
    } else if hue < 204.0 {
        4 // 青
    } else if hue < 258.0 {
        5 // 蓝
    } else if hue < 322.0 {
        6 // 紫
    } else if l >= 0.50 {
        7 // 粉
    } else {
        6 // 紫
    }
}

fn resolve_color_bucket(name: &str) -> Option<usize> {
    let trimmed = name.trim();
    if let Some(pos) = COLORS.iter().position(|&c| c == trimmed) {
        return Some(pos);
    }
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "红色" | "red" => Some(0),
        "橙色" | "橘" | "橘色" | "orange" => Some(1),
        "黄色" | "金" | "金色" | "yellow" | "gold" => Some(2),
        "绿色" | "green" => Some(3),
        "青色" | "cyan" | "teal" | "aqua" => Some(4),
        "蓝色" | "blue" => Some(5),
        "紫色" | "purple" | "violet" => Some(6),
        "粉色" | "粉红" | "粉红色" | "pink" | "magenta" => Some(7),
        "棕色" | "褐" | "褐色" | "咖啡" | "咖啡色" | "brown" => Some(8),
        "白色" | "white" => Some(9),
        "灰色" | "银" | "银色" | "gray" | "grey" | "silver" => Some(10),
        "黑色" | "black" => Some(11),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!("finder_unit_{prefix}_{pid}_{seq}"));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }

        fn file(&self, name: &str) -> PathBuf {
            self.path.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn save_png(img: &RgbaImage, path: &Path) {
        img.save(path).expect("save synthetic png");
    }

    fn composite_over(bg: &mut RgbaImage, icon: &RgbaImage, dst_x: u32, dst_y: u32, scale: u32) {
        for iy in 0..icon.height() {
            for ix in 0..icon.width() {
                let p = icon.get_pixel(ix, iy).0;
                let a = p[3] as f32 / 255.0;
                if a <= 0.0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let tx = dst_x + ix * scale + dx;
                        let ty = dst_y + iy * scale + dy;
                        if tx >= bg.width() || ty >= bg.height() {
                            continue;
                        }
                        let b = bg.get_pixel(tx, ty).0;
                        let out = Rgba([
                            (p[0] as f32 * a + b[0] as f32 * (1.0 - a)).round() as u8,
                            (p[1] as f32 * a + b[1] as f32 * (1.0 - a)).round() as u8,
                            (p[2] as f32 * a + b[2] as f32 * (1.0 - a)).round() as u8,
                            255,
                        ]);
                        bg.put_pixel(tx, ty, out);
                    }
                }
            }
        }
    }

    fn draw_circle_icon(color: [u8; 3], outline: bool) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 0..32_i32 {
            for x in 0..32_i32 {
                let dx = x as f32 - 15.5;
                let dy = y as f32 - 15.5;
                let r = (dx * dx + dy * dy).sqrt();
                if r <= 11.5 {
                    let px = if outline && r >= 10.2 {
                        Rgba([15, 15, 15, 255])
                    } else {
                        Rgba([color[0], color[1], color[2], 255])
                    };
                    img.put_pixel(x as u32, y as u32, px);
                }
            }
        }
        img
    }

    fn draw_cross_icon(color: [u8; 3]) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 4..28 {
            for x in 12..20 {
                img.put_pixel(x, y, Rgba([color[0], color[1], color[2], 255]));
            }
        }
        for y in 12..20 {
            for x in 4..28 {
                img.put_pixel(x, y, Rgba([color[0], color[1], color[2], 255]));
            }
        }
        img
    }

    fn draw_ring_icon(color: [u8; 3]) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 0..32_i32 {
            for x in 0..32_i32 {
                let dx = x as f32 - 15.5;
                let dy = y as f32 - 15.5;
                let r = (dx * dx + dy * dy).sqrt();
                if (6.5..=12.0).contains(&r) {
                    img.put_pixel(
                        x as u32,
                        y as u32,
                        Rgba([color[0], color[1], color[2], 255]),
                    );
                }
            }
        }
        img
    }

    fn draw_square_icon(color: [u8; 3]) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 4..28 {
            for x in 4..28 {
                img.put_pixel(x, y, Rgba([color[0], color[1], color[2], 255]));
            }
        }
        img
    }

    fn draw_striped_shield_icon(primary: [u8; 3], accent: [u8; 3]) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 4..28 {
            let half_w = if y < 18 { 10 } else { (28 - y).min(10) };
            for x in (16 - half_w)..(16 + half_w) {
                let c = if (x + y) % 6 < 2 { accent } else { primary };
                img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
            }
        }
        img
    }

    fn build_sample_dataset(dir: &TempDir) -> (IconIndex, Vec<(u32, RgbaImage)>) {
        let icons = vec![
            (1, draw_circle_icon([220, 40, 40], true)),
            (2, draw_cross_icon([220, 40, 40])),
            (3, draw_ring_icon([220, 40, 40])),
            (4, draw_square_icon([220, 40, 40])),
            (5, draw_circle_icon([40, 95, 230], true)),
            (6, draw_cross_icon([45, 195, 70])),
            (7, draw_ring_icon([245, 220, 45])),
            (8, draw_striped_shield_icon([145, 50, 215], [240, 235, 220])),
            (9, draw_circle_icon([250, 140, 185], false)),
            (10, draw_square_icon([130, 75, 35])),
            (11, draw_circle_icon([240, 240, 245], true)),
            (12, draw_square_icon([25, 25, 28])),
            (13, draw_cross_icon([35, 210, 220])),
            (14, draw_circle_icon([245, 130, 25], true)),
        ];

        let mut paths = Vec::with_capacity(icons.len());
        for (id, img) in &icons {
            let p = dir.file(&format!("icon_{id}.png"));
            save_png(img, &p);
            paths.push((*id, p));
        }

        (IconIndex::load(&paths), icons)
    }

    #[test]
    fn matches_on_dark_light_and_transparent_backgrounds() {
        let dir = TempDir::new("bg");
        let (index, icons) = build_sample_dataset(&dir);

        // Target: id=3 (red ring with transparent hole)
        let ring = &icons[2].1;

        // 1. Dark background with explicit crop
        let mut dark = RgbaImage::from_pixel(128, 128, Rgba([22, 20, 26, 255]));
        composite_over(&mut dark, ring, 48, 48, 1);
        let dark_path = dir.file("dark.png");
        save_png(&dark, &dark_path);

        let res_dark = index
            .search(&dark_path, Some((48, 48, 32, 32)))
            .expect("dark crop search");
        assert_eq!(res_dark.len(), 12);
        assert_eq!(res_dark[0].0, 3);
        assert!(
            res_dark[0].1 > 0.85,
            "expected high score, got {}",
            res_dark[0].1
        );

        // 2. Light background with explicit crop
        let mut light = RgbaImage::from_pixel(128, 128, Rgba([242, 240, 234, 255]));
        composite_over(&mut light, ring, 48, 48, 1);
        let light_path = dir.file("light.png");
        save_png(&light, &light_path);

        let res_light = index
            .search(&light_path, Some((48, 48, 32, 32)))
            .expect("light crop search");
        assert_eq!(res_light[0].0, 3);
        assert!(
            res_light[0].1 > 0.85,
            "expected high score, got {}",
            res_light[0].1
        );

        // 3. Direct transparent icon screenshot
        let trans_path = dir.file("trans.png");
        save_png(ring, &trans_path);
        let res_trans = index.search(&trans_path, None).expect("transparent search");
        assert_eq!(res_trans[0].0, 3);
        assert!(res_trans[0].1 > 0.95);
    }

    #[test]
    fn distinguishes_same_color_different_shapes() {
        let dir = TempDir::new("shapes");
        let (index, icons) = build_sample_dataset(&dir);

        for target_id in [1_u32, 2, 3, 4] {
            let icon = &icons.iter().find(|(id, _)| *id == target_id).unwrap().1;
            let mut bg = RgbaImage::from_pixel(96, 96, Rgba([30, 32, 38, 255]));
            composite_over(&mut bg, icon, 32, 32, 1);
            let shot = dir.file(&format!("shape_{target_id}.png"));
            save_png(&bg, &shot);

            let res = index
                .search(&shot, Some((32, 32, 32, 32)))
                .expect("shape search");
            assert_eq!(
                res[0].0,
                target_id,
                "expected id {target_id} first, got {:?}",
                &res[..3]
            );
        }
    }

    #[test]
    fn auto_center_multiscale_finds_scaled_and_slightly_offset_icon() {
        let dir = TempDir::new("multiscale");
        let (index, icons) = build_sample_dataset(&dir);

        // Target: id=8 (striped purple shield) scaled 2x inside a 240x180 textured scene.
        let shield = &icons.iter().find(|(id, _)| *id == 8).unwrap().1;
        let mut scene = RgbaImage::from_fn(240, 180, |x, y| {
            let v = 36 + (((x * 7 + y * 13) % 19) as u8);
            Rgba([v, v.saturating_sub(4), v + 5, 255])
        });
        // Center of 240x180 is (120, 90); 2x icon is 64x64 -> place slightly offset at (91, 61).
        composite_over(&mut scene, shield, 91, 61, 2);
        let shot = dir.file("scene_ms.png");
        save_png(&scene, &shot);

        let res = index.search(&shot, None).expect("multiscale search");
        assert_eq!(res.len(), 12);
        assert_eq!(res[0].0, 8, "top results: {:?}", &res[..3]);

        // Verify descending order and 0..=1 bounds.
        for pair in res.windows(2) {
            assert!(pair[0].1 >= pair[1].1);
        }
        for &(_, s) in &res {
            assert!((0.0..=1.0).contains(&s));
        }
    }

    #[test]
    fn by_color_matches_chinese_and_english_names_and_ignores_black_outline() {
        let dir = TempDir::new("color");
        let (index, _) = build_sample_dataset(&dir);

        assert_eq!(COLORS.len(), 12);
        let reds = index.by_color("红");
        assert!(reds.contains(&1));
        assert!(reds.contains(&2));
        assert_eq!(reds, index.by_color("red"));

        let blues = index.by_color("蓝");
        assert!(blues.contains(&5));
        assert!(!blues.contains(&1));

        let blacks = index.by_color("黑");
        assert!(blacks.contains(&12));
        // Outlined bright red/blue/white icons should not be misclassified as black.
        assert!(!blacks.contains(&1));
        assert!(!blacks.contains(&5));
        assert!(!blacks.contains(&11));

        let whites = index.by_color("白");
        assert!(whites.contains(&11));

        assert!(index.by_color("不存在的颜色").is_empty());
    }

    #[test]
    fn validates_crop_bounds_and_rejects_invalid_inputs() {
        let dir = TempDir::new("limits");
        let (index, _) = build_sample_dataset(&dir);

        let shot = dir.file("small.png");
        save_png(
            &RgbaImage::from_pixel(32, 32, Rgba([50, 50, 50, 255])),
            &shot,
        );

        assert!(index.search(&shot, Some((0, 0, 0, 10))).is_err());
        assert!(index.search(&shot, Some((20, 0, 20, 10))).is_err());
        assert!(index.search(&dir.file("missing.png"), None).is_err());

        // Oversized screenshot file rejection (sparse/dummy oversized file).
        let huge = dir.file("huge.png");
        let f = std::fs::File::create(&huge).expect("create huge file");
        f.set_len(MAX_SCREENSHOT_FILE_BYTES + 1)
            .expect("set file len");
        drop(f);
        assert!(index.search(&huge, None).is_err());

        // Empty index still validates screenshot/crop and returns empty Ok on valid input.
        let empty = IconIndex::load(&[(99, dir.file("nonexistent.png"))]);
        assert!(empty
            .search(&shot, None)
            .expect("empty index search")
            .is_empty());
        assert!(empty.search(&shot, Some((0, 0, 0, 5))).is_err());
    }

    #[test]
    fn handles_semi_transparent_and_rectangular_icons_and_loose_crop() {
        let dir = TempDir::new("alpha_rect");

        // Tall sword-like icon (non-square foreground) + semi-transparent aura.
        let mut sword = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 2..30 {
            for x in 14..18 {
                let c = if y < 22 {
                    [210, 220, 235, 255]
                } else {
                    [160, 100, 45, 255]
                };
                sword.put_pixel(x, y, Rgba(c));
            }
        }
        for x in 10..22 {
            sword.put_pixel(x, 21, Rgba([230, 195, 60, 255]));
            sword.put_pixel(x, 22, Rgba([230, 195, 60, 255]));
        }

        // Translucent cyan orb (50% alpha interior).
        let mut ghost = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        for y in 0..32_i32 {
            for x in 0..32_i32 {
                let dx = x as f32 - 15.5;
                let dy = y as f32 - 15.5;
                let r = (dx * dx + dy * dy).sqrt();
                if r <= 11.0 {
                    let a = if r <= 8.0 { 150 } else { 90 };
                    ghost.put_pixel(x as u32, y as u32, Rgba([60, 220, 240, a]));
                }
            }
        }

        let distract = draw_circle_icon([220, 40, 40], true);
        let p1 = dir.file("sword.png");
        let p2 = dir.file("ghost.png");
        let p3 = dir.file("distract.png");
        save_png(&sword, &p1);
        save_png(&ghost, &p2);
        save_png(&distract, &p3);

        // Include a duplicate ID to verify deduplication & skip of invalid path.
        let index = IconIndex::load(&[
            (101, p1.clone()),
            (102, p2.clone()),
            (103, p3.clone()),
            (101, p1),
            (999, dir.file("missing_icon.png")),
        ]);

        // Loose padded crop around the sword on light background.
        let mut light_scene = RgbaImage::from_pixel(120, 120, Rgba([238, 236, 230, 255]));
        composite_over(&mut light_scene, &sword, 44, 44, 1);
        let light_path = dir.file("sword_light.png");
        save_png(&light_scene, &light_path);

        let res_sword = index
            .search(&light_path, Some((30, 30, 60, 60)))
            .expect("loose crop sword");
        assert_eq!(res_sword.len(), 3);
        assert_eq!(res_sword[0].0, 101, "sword results: {res_sword:?}");

        // Translucent orb composited onto both dark and light backgrounds.
        let mut dark_ghost = RgbaImage::from_pixel(96, 96, Rgba([18, 22, 28, 255]));
        composite_over(&mut dark_ghost, &ghost, 32, 32, 1);
        let dg_path = dir.file("ghost_dark.png");
        save_png(&dark_ghost, &dg_path);
        let r_dg = index
            .search(&dg_path, Some((32, 32, 32, 32)))
            .expect("dark ghost");
        assert_eq!(r_dg[0].0, 102, "dark ghost results: {r_dg:?}");

        let mut light_ghost = RgbaImage::from_pixel(96, 96, Rgba([245, 245, 240, 255]));
        composite_over(&mut light_ghost, &ghost, 32, 32, 1);
        let lg_path = dir.file("ghost_light.png");
        save_png(&light_ghost, &lg_path);
        let r_lg = index
            .search(&lg_path, Some((32, 32, 32, 32)))
            .expect("light ghost");
        assert_eq!(r_lg[0].0, 102, "light ghost results: {r_lg:?}");
    }
}

#[test]
fn bundled_icon_index_search() {
    let Some(folder) = std::env::var_os("ATLAS_BUNDLED_ICONS").map(PathBuf::from) else {
        return;
    };
    let inputs = isaac_atlas_core::load_embedded_catalog()
        .unwrap()
        .items
        .iter()
        .map(|x| (x.id, folder.join(format!("{}.png", x.id))))
        .collect::<Vec<_>>();
    let index = IconIndex::load(&inputs);
    assert_eq!(index.entries.len(), 717);
    for k in [1, 118, 395, 562, 689] {
        let file = folder.join(format!("{k}.png"));
        let (w, h) = image::image_dimensions(&file).unwrap();
        let found = index.search(&file, Some((0, 0, w, h))).unwrap();
        assert_eq!(found[0].0, k, "{k}: {found:?}");
    }
}
