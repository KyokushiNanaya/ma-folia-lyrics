// CPU rendering of the faithful Tune layers: the ASCII grid shader's output, the 48×48 actor
// sheet scaled like Pixi's sprite, and the bitmap lyric banners.

use cosmic_text::{Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight};

use super::actor::ActorPaint;
use super::grid::Grid;
use super::keywords::Tones;
use super::lyrics::Banner;
use super::stage::Stage;

pub type Rgb3 = [f32; 3];

#[derive(Clone, Copy)]
pub struct Palette {
    pub paper: Rgb3,
    pub ink: Rgb3,
    pub light: bool,
}

pub fn palette_from_theme(theme: &folia_core::Theme) -> Palette {
    let paper = [
        f32::from(theme.background.r) / 255.0,
        f32::from(theme.background.g) / 255.0,
        f32::from(theme.background.b) / 255.0,
    ];
    let ink =
        [f32::from(theme.primary.r) / 255.0, f32::from(theme.primary.g) / 255.0, f32::from(theme.primary.b) / 255.0];
    let luma = 0.2126 * paper[0] + 0.7152 * paper[1] + 0.0722 * paper[2];
    Palette { paper, ink, light: luma > 0.5 }
}

pub struct AsciiAtlas {
    pub width: usize,
    pub height: usize,
    pub alpha: Vec<u8>,
}

/// Recreates the 128 × 12 by 24 glyph atlas from `display.ts`: each printable ASCII code's
/// character drawn at 20px in Consolas/monospace at the resolved weight, centered at x=6 and
/// baseline-middle y=12, with maxWidth 12.
pub fn build_ascii_atlas(weight: u16) -> Option<AsciiAtlas> {
    let width = 128 * 12;
    let height = 24;
    let mut alpha = vec![0u8; width * height];
    let mut font_system = FontSystem::new();
    let has_consolas = font_system
        .db()
        .faces()
        .any(|face| face.families.iter().any(|(name, _)| name.eq_ignore_ascii_case("Consolas")));
    let family = if has_consolas { Family::Name("Consolas") } else { Family::Monospace };
    let attrs = Attrs::new().family(family).weight(Weight(weight));
    let metrics = Metrics::new(20.0, 24.0);
    let mut cache = SwashCache::new();
    for code in 33u32..=126 {
        let ch = char::from_u32(code)?;
        let mut buffer = Buffer::new(&mut font_system, metrics);
        buffer.set_size(&mut font_system, Some(12.0), Some(24.0));
        buffer.set_text(&mut font_system, &ch.to_string(), &attrs, Shaping::Advanced, Some(Align::Center));
        buffer.shape_until_scroll(&mut font_system, false);
        let x_offset = (code * 12) as i32;
        buffer.draw(&mut font_system, &mut cache, Color::rgb(255, 255, 255), |x, y, w, h, color| {
            let a = (color.0 >> 24) as u8;
            let cell_x = x_offset + x;
            if cell_x < x_offset || cell_x >= x_offset + 12 || !(0..24).contains(&y) {
                return;
            }
            for dy in 0..h.min(1) {
                for dx in 0..w.min(1) {
                    let px = cell_x + dx as i32;
                    let py = y + dy as i32;
                    if px >= 0 && py >= 0 && px < width as i32 && py < height as i32 {
                        let index = (py as usize) * width + px as usize;
                        alpha[index] = alpha[index].max(a);
                    }
                }
            }
        });
    }
    Some(AsciiAtlas { width, height, alpha })
}

fn sample_atlas(atlas: &AsciiAtlas, x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (atlas.width - 1) as f32);
    let y = y.clamp(0.0, (atlas.height - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(atlas.width - 1);
    let y1 = (y0 + 1).min(atlas.height - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let at = |xx: usize, yy: usize| f32::from(atlas.alpha[yy * atlas.width + xx]) / 255.0;
    let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
    let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
    top * (1.0 - fy) + bottom * fy
}

fn block_alpha(code: u8, y: f32) -> f32 {
    if code < 253 {
        0.0
    } else if code > 254 {
        1.0
    } else if code > 253 {
        if y >= 0.5 { 1.0 } else { 0.0 }
    } else if y < 0.5 {
        1.0
    } else {
        0.0
    }
}

fn mix_rgb(a: Rgb3, b: Rgb3, t: f32) -> Rgb3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct BackgroundJob<'a> {
    pub grid: &'a Grid,
    pub width: u32,
    pub height: u32,
    pub palette: Palette,
    pub accent: Rgb3,
    pub prism: bool,
    pub atlas: &'a AsciiAtlas,
    pub actor: Option<(&'a ActorPaint, &'a Stage)>,
}

pub fn render_background(job: &BackgroundJob<'_>) -> Vec<u8> {
    let width = job.width.max(1);
    let height = job.height.max(1);
    let grid = job.grid;
    let cols = grid.cols as f32;
    let rows = grid.rows as f32;
    let light_amount = if job.palette.light { 1.0_f32 } else { 0.0_f32 };
    let accent_base = [
        job.accent[0] * (1.0 - 0.45 * light_amount),
        job.accent[1] * (1.0 - 0.45 * light_amount),
        job.accent[2] * (1.0 - 0.45 * light_amount),
    ];
    let mut out = vec![0u8; (width * height * 4) as usize];
    for py in 0..height {
        let v = (py as f32 + 0.5) / height as f32 * rows;
        let cy = (v.floor() as i32).clamp(0, grid.rows - 1);
        let ly = v - cy as f32;
        for px in 0..width {
            let u = (px as f32 + 0.5) / width as f32 * cols;
            let cx = (u.floor() as i32).clamp(0, grid.cols - 1);
            let lx = u - cx as f32;
            let index = ((cy * grid.cols + cx) * 4) as usize;
            let code = grid.data[index];
            let light = f32::from(grid.data[index + 1]) / 255.0;
            let blue = f32::from(grid.data[index + 2]) / 255.0;
            let a = if (33..=126).contains(&code) {
                let atlas_x = (f32::from(code) + lx) * 12.0 - 0.5;
                let atlas_y = ly * 24.0 - 0.5;
                sample_atlas(job.atlas, atlas_x, atlas_y)
            } else if code >= 253 {
                block_alpha(code, ly)
            } else {
                0.0
            } * light;
            let accent = if job.prism && blue > 0.0 {
                let t = smoothstep(0.56, 1.0, blue);
                let prism = mix_rgb([0.35, 0.88, 1.0], [1.0, 0.53, 0.93], t);
                [
                    prism[0] * (1.0 - 0.45 * light_amount),
                    prism[1] * (1.0 - 0.45 * light_amount),
                    prism[2] * (1.0 - 0.45 * light_amount),
                ]
            } else {
                accent_base
            };
            let ink = mix_rgb(job.palette.ink, accent, (blue * 1.2).min(1.0));
            let rgb = mix_rgb(job.palette.paper, ink, a);
            let out_index = ((py * width + px) * 4) as usize;
            out[out_index] = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[out_index + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[out_index + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            out[out_index + 3] = 255;
        }
    }
    if let Some((actor, stage)) = job.actor {
        composite_actor(&mut out, width, height, actor, stage, grid);
    }
    out
}

fn composite_actor(buffer: &mut [u8], width: u32, height: u32, actor: &ActorPaint, stage: &Stage, grid: &Grid) {
    let scale = f64::from(width.min(height)) / 115.0;
    let pos_x = super::grid::js_round(stage.x * f64::from(width) / f64::from(grid.cols)) as f64;
    let pos_y = super::grid::js_round(stage.y * f64::from(height) / f64::from(grid.rows)) as f64;
    let left = pos_x - 0.5 * f64::from(super::actor::SHEET) * scale;
    let top = pos_y - f64::from(actor.anchor) * scale;
    let right = left + f64::from(super::actor::SHEET) * scale;
    let bottom = top + f64::from(super::actor::SHEET) * scale;
    let x0 = left.floor().max(0.0) as i32;
    let x1 = right.ceil().min(f64::from(width)) as i32;
    let y0 = top.floor().max(0.0) as i32;
    let y1 = bottom.ceil().min(f64::from(height)) as i32;
    for py in y0..y1 {
        let sy = ((f64::from(py) + 0.5 - top) / scale).floor() as i32;
        if !(0..super::actor::SHEET).contains(&sy) {
            continue;
        }
        for px in x0..x1 {
            let sx = ((f64::from(px) + 0.5 - left) / scale).floor() as i32;
            if !(0..super::actor::SHEET).contains(&sx) {
                continue;
            }
            let src_index = ((sy * super::actor::SHEET + sx) * 4) as usize;
            let alpha = actor.pixels[src_index + 3];
            if alpha == 0 {
                continue;
            }
            let a = f32::from(alpha) / 255.0;
            let dst_index = ((py as u32 * width + px as u32) * 4) as usize;
            for channel in 0..3 {
                let src = f32::from(actor.pixels[src_index + channel]);
                let dst = f32::from(buffer[dst_index + channel]);
                buffer[dst_index + channel] = (src * a + dst * (1.0 - a)).round() as u8;
            }
        }
    }
}

const SCALE: f64 = 4.0;

/// Paints one lyric banner into an RGBA texture (4× per bitmap pixel), like `lyricLayer.ts`.
pub fn paint_banner(item: &Banner, height: i32, tones: &Tones) -> (u32, u32, Vec<u8>) {
    let rows = 2 * height;
    let width_px = ((item.width * SCALE + SCALE).floor() as i64).max(1) as u32;
    let height_px = ((rows as f64 * SCALE).floor() as i64).max(1) as u32;
    let mut pixels = vec![0u8; (width_px * height_px * 4) as usize];
    let colors = tones.of(item);
    let fallback = tones.ink;
    for (letter_index, letter) in item.letters.iter().enumerate() {
        let hex = colors.as_ref().and_then(|list| list.get(letter_index).copied()).unwrap_or(fallback);
        let color = [((hex >> 16) & 255) as u8, ((hex >> 8) & 255) as u8, (hex & 255) as u8, 255];
        for pixel in &letter.glyph.pixels {
            let draw = |row: i32, buffer: &mut [u8]| {
                let x_px = ((letter.offset + f64::from(pixel.x)) * SCALE).floor() as i32;
                let y_px = (f64::from(row) * SCALE).floor() as i32;
                let block = SCALE as i32;
                for dy in 0..block {
                    let y = y_px + dy;
                    if y < 0 || y >= height_px as i32 {
                        continue;
                    }
                    for dx in 0..block {
                        let x = x_px + dx;
                        if x < 0 || x >= width_px as i32 {
                            continue;
                        }
                        let index = ((y as u32 * width_px + x as u32) * 4) as usize;
                        buffer[index..index + 4].copy_from_slice(&color);
                    }
                }
            };
            if pixel.block != 254 {
                draw(pixel.row * 2, &mut pixels);
            }
            if pixel.block != 253 {
                draw(pixel.row * 2 + 1, &mut pixels);
            }
        }
    }
    (width_px, height_px, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_and_scene_background_have_visible_ink() {
        let atlas = build_ascii_atlas(500);
        assert!(atlas.is_some(), "atlas must build");
        let Some(atlas) = atlas else { return };
        assert!(atlas.alpha.iter().any(|value| *value > 0), "atlas must contain glyph pixels");
        let mut grid = Grid::new(213, 60);
        let _stage = super::super::scenes::draw_scene(&mut grid, 0, 1.0, 1.0, None, None);
        let filled = grid.data.chunks_exact(4).filter(|cell| cell[0] != 0 || cell[2] != 0).count();
        assert!(filled > 100, "scene must fill cells, got {filled}");
        let palette = Palette { paper: [0.035, 0.035, 0.043], ink: [0.95, 0.95, 0.96], light: false };
        let pixels = render_background(&BackgroundJob {
            grid: &grid,
            width: 640,
            height: 360,
            palette,
            accent: [1.0, 1.0, 1.0],
            prism: false,
            atlas: &atlas,
            actor: None,
        });
        let bright = pixels.chunks_exact(4).filter(|pixel| pixel[0] > 40 || pixel[1] > 40 || pixel[2] > 40).count();
        assert!(bright > 50, "background must show ink, got {bright}");
    }
}
