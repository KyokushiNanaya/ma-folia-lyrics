// Metaphor's glyph source (`metaphorGlyphs.ts`): each glyph is rasterised once at 72 em into a
// 128x128 alpha cell through the shared iced font system, then blurred three box passes into two
// channels — tight (radius 1, the crisp cut glyph) and wide (radius 6, the halo that connects
// neighbours and condenses at the onset). Dense CJK/kana/hangul are rasterised at weight <= 500
// and their wide channel is scaled by 0.6. Notes use the italic serif system face.
//
// The original rasterises with a 2D canvas and stores a shared atlas; this port keeps the same
// per-cell bytes and samples each cell bilinearly in the field pass.

use std::collections::HashMap;
use std::sync::{Arc, PoisonError};

use iced::Font;
use iced::advanced::graphics::text::cosmic_text::{
    Buffer, Metrics, Shaping, SwashCache, SwashContent, SwashImage, Wrap,
};
use iced::advanced::graphics::text::{font_system, to_attributes};
use iced::font::Weight;

/// Upstream glyph cell constants: 72 px em, 28 px padding, 128 px cell.
pub const GLYPH_EM: f64 = 72.0;
pub const GLYPH_PAD: f64 = 28.0;
pub const GLYPH_CELL: usize = 128;
/// World height of one glyph cell: `CELL / EM`.
pub const GLYPH_WORLD: f64 = GLYPH_CELL as f64 / GLYPH_EM;
/// Baseline in the cell: `PAD + EM * 0.86`.
const BASELINE: f64 = GLYPH_PAD + GLYPH_EM * 0.86;
const TIGHT_RADIUS: usize = 1;
const WIDE_RADIUS: usize = 6;
const WIDE_GAIN: f32 = 1.5;
const DENSE_WEIGHT: u16 = 500;
const DENSE_WIDE: f32 = 0.6;
const ADVANCE_LIMIT: usize = 800;
const CELL_LIMIT: usize = 400;

#[derive(Clone, Debug)]
pub struct GlyphCell {
    /// 128x128 tight channel, 0..255 (radius-1 three-pass box blur of the alpha mask).
    pub tight: Box<[u8]>,
    /// 128x128 wide channel, 0..255 (radius-6 blur, already multiplied by the dense gain).
    pub wide: Box<[u8]>,
    #[allow(dead_code)]
    pub dense: bool,
}

/// Upstream scales the wide channel of dense CJK/kana/hangul by 0.6.
pub fn wide_gain(dense: bool) -> f32 {
    if dense { WIDE_GAIN * DENSE_WIDE } else { WIDE_GAIN }
}

impl GlyphCell {
    fn sample_channel(channel: &[u8], qx: f32, qy: f32) -> f32 {
        // Quad coordinates (-1..1): x right, y up (the atlas row 0 is the glyph's top).
        let u = (qx + 1.0) * 0.5 * GLYPH_CELL as f32;
        let v = (1.0 - qy) * 0.5 * GLYPH_CELL as f32;
        let tx = u - 0.5;
        let ty = v - 0.5;
        let x0 = tx.floor();
        let y0 = ty.floor();
        let fx = tx - x0;
        let fy = ty - y0;
        let max = GLYPH_CELL as i32 - 1;
        let ix0 = (x0 as i32).clamp(0, max) as usize;
        let ix1 = (x0 as i32 + 1).clamp(0, max) as usize;
        let iy0 = (y0 as i32).clamp(0, max) as usize;
        let iy1 = (y0 as i32 + 1).clamp(0, max) as usize;
        let at = |x: usize, y: usize| -> f32 { f32::from(channel.get(y * GLYPH_CELL + x).copied().unwrap_or(0)) };
        let top = at(ix0, iy0) + (at(ix1, iy0) - at(ix0, iy0)) * fx;
        let bottom = at(ix0, iy1) + (at(ix1, iy1) - at(ix0, iy1)) * fx;
        (top + (bottom - top) * fy) / 255.0
    }

    pub fn sample(&self, qx: f32, qy: f32) -> (f32, f32) {
        (Self::sample_channel(&self.tight, qx, qy), Self::sample_channel(&self.wide, qx, qy))
    }

    pub fn sample_wide(&self, qx: f32, qy: f32) -> f32 {
        Self::sample_channel(&self.wide, qx, qy)
    }
}

fn weight_number(weight: Weight) -> u16 {
    match weight {
        Weight::Thin => 100,
        Weight::ExtraLight => 200,
        Weight::Light => 300,
        Weight::Normal => 400,
        Weight::Medium => 500,
        Weight::Semibold => 600,
        Weight::Bold => 700,
        Weight::ExtraBold => 800,
        Weight::Black => 900,
    }
}

/// Dense CJK/kana/hangul are drawn at no heavier than Medium (500).
fn dense_render_font(font: Font, dense: bool) -> Font {
    if dense && weight_number(font.weight) > DENSE_WEIGHT { Font { weight: Weight::Medium, ..font } } else { font }
}

/// Dense CJK/Kana/Hangul ranges (`DENSE_CHAR` in `metaphorGlyphs.ts`).
pub fn is_dense_char(c: char) -> bool {
    matches!(
        c,
        '\u{2e80}'..='\u{2fdf}'
            | '\u{3040}'..='\u{30ff}'
            | '\u{3400}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7af}'
            | '\u{f900}'..='\u{faff}'
    )
}

/// One direction of the upstream three-pass box blur (sliding window, out-of-bounds is 0).
fn blur_lines(source: &[f32], target: &mut [f32], radius: usize, step: usize, line_step: usize) {
    let window = (radius * 2 + 1) as f32;
    for line in 0..GLYPH_CELL {
        let base = line * line_step;
        let mut sum = 0.0_f32;
        for index in 0..=radius {
            sum += source.get(base + index * step).copied().unwrap_or(0.0);
        }
        for index in 0..GLYPH_CELL {
            if let Some(slot) = target.get_mut(base + index * step) {
                *slot = sum / window;
            }
            let add = index + radius + 1;
            if add < GLYPH_CELL {
                sum += source.get(base + add * step).copied().unwrap_or(0.0);
            }
            if index >= radius {
                sum -= source.get(base + (index - radius) * step).copied().unwrap_or(0.0);
            }
        }
    }
}

fn blur(buffer: &mut [f32], scratch: &mut [f32], radius: usize) {
    for _ in 0..3 {
        blur_lines(buffer, scratch, radius, 1, GLYPH_CELL);
        blur_lines(scratch, buffer, radius, GLYPH_CELL, 1);
    }
}

fn blit_alpha(alpha: &mut [u8], x: i32, y: i32, image: &SwashImage) {
    let place = image.placement;
    let width = place.width as i32;
    let height = place.height as i32;
    for row in 0..height {
        for col in 0..width {
            let dx = x + place.left + col;
            let dy = y - place.top + row;
            if dx < 0 || dy < 0 || dx >= GLYPH_CELL as i32 || dy >= GLYPH_CELL as i32 {
                continue;
            }
            let src = (row as u32 * place.width + col as u32) as usize;
            let coverage = match image.content {
                SwashContent::Mask => image.data.get(src).copied().unwrap_or(0),
                SwashContent::Color => image.data.get(src * 4 + 3).copied().unwrap_or(0),
                SwashContent::SubpixelMask => {
                    let at = src.saturating_mul(3);
                    let r = u16::from(image.data.get(at).copied().unwrap_or(0));
                    let g = u16::from(image.data.get(at + 1).copied().unwrap_or(0));
                    let b = u16::from(image.data.get(at + 2).copied().unwrap_or(0));
                    ((r + g + b) / 3) as u8
                }
            };
            if let Some(slot) = alpha.get_mut(dy as usize * GLYPH_CELL + dx as usize)
                && coverage > *slot
            {
                *slot = coverage;
            }
        }
    }
}

pub struct TextEngine {
    advances: HashMap<Font, HashMap<String, f64>>,
    advance_count: usize,
    cells: HashMap<(Font, bool), HashMap<String, Arc<GlyphCell>>>,
    cell_count: usize,
    swash: SwashCache,
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine {
    pub fn new() -> Self {
        Self {
            advances: HashMap::new(),
            advance_count: 0,
            cells: HashMap::new(),
            cell_count: 0,
            swash: SwashCache::new(),
        }
    }

    fn drop_advances(&mut self) {
        if self.advance_count >= ADVANCE_LIMIT {
            self.advances.clear();
            self.advance_count = 0;
        }
    }

    fn drop_cells(&mut self) {
        if self.cell_count >= CELL_LIMIT {
            self.cells.clear();
            self.cell_count = 0;
        }
    }

    /// Advance width of `text` in em units, measured with the unmodified theme font.
    pub fn advance(&mut self, font: Font, text: &str) -> f64 {
        if let Some(width) = self.advances.get(&font).and_then(|map| map.get(text)) {
            return *width;
        }
        let mut shared = font_system().write().unwrap_or_else(PoisonError::into_inner);
        let system = shared.raw();
        let attrs = to_attributes(font);
        let mut buffer = Buffer::new(system, Metrics::new(GLYPH_EM as f32, GLYPH_EM as f32 * 1.2));
        buffer.set_wrap(system, Wrap::None);
        buffer.set_size(system, None, None);
        buffer.set_text(system, text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(system, false);
        let width = buffer.layout_runs().map(|run| run.line_w).fold(0.0_f32, f32::max);
        let advance = (f64::from(width) / GLYPH_EM).max(0.2);
        self.drop_advances();
        self.advances.entry(font).or_default().insert(text.to_owned(), advance);
        self.advance_count += 1;
        advance
    }

    /// The cached 128x128 tight/wide glyph cell. `dense_allowed` applies the CJK weight and wide
    /// gain rule (lyrics), while notes pass false.
    pub fn cell(&mut self, font: Font, text: &str, dense_allowed: bool) -> Arc<GlyphCell> {
        if let Some(cell) = self.cells.get(&(font, dense_allowed)).and_then(|map| map.get(text)) {
            return Arc::clone(cell);
        }
        let cell = Arc::new(self.build_cell(font, text, dense_allowed));
        self.drop_cells();
        self.cells.entry((font, dense_allowed)).or_default().insert(text.to_owned(), Arc::clone(&cell));
        self.cell_count += 1;
        cell
    }

    fn build_cell(&mut self, font: Font, text: &str, dense_allowed: bool) -> GlyphCell {
        let dense = dense_allowed && text.chars().any(is_dense_char);
        let render_font = dense_render_font(font, dense);
        let alpha = {
            let mut shared = font_system().write().unwrap_or_else(PoisonError::into_inner);
            let system = shared.raw();
            let attrs = to_attributes(render_font);
            let mut buffer = Buffer::new(system, Metrics::new(GLYPH_EM as f32, GLYPH_EM as f32 * 1.2));
            buffer.set_wrap(system, Wrap::None);
            buffer.set_size(system, None, None);
            buffer.set_text(system, text, &attrs, Shaping::Advanced, None);
            buffer.shape_until_scroll(system, false);
            let width = buffer.layout_runs().map(|run| run.line_w).fold(0.0_f32, f32::max);
            let origin_x = GLYPH_CELL as f32 * 0.5 - width * 0.5;
            let baseline = BASELINE.round() as i32;
            let mut alpha = vec![0u8; GLYPH_CELL * GLYPH_CELL];
            for run in buffer.layout_runs() {
                for glyph in run.glyphs {
                    let physical = glyph.physical((origin_x, 0.0), 1.0);
                    let Some(image) = self.swash.get_image_uncached(system, physical.cache_key) else {
                        continue;
                    };
                    blit_alpha(&mut alpha, physical.x, baseline + physical.y, &image);
                }
            }
            alpha
        };

        let mut work: Vec<f32> = alpha.iter().map(|value| f32::from(*value) / 255.0).collect();
        let mut wide = work.clone();
        let mut scratch = vec![0.0_f32; GLYPH_CELL * GLYPH_CELL];
        blur(&mut work, &mut scratch, TIGHT_RADIUS);
        blur(&mut wide, &mut scratch, WIDE_RADIUS);
        let gain = wide_gain(dense);
        let tight: Box<[u8]> = work.iter().map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8).collect();
        let wide: Box<[u8]> = wide.iter().map(|value| ((value * gain).clamp(0.0, 1.0) * 255.0).round() as u8).collect();
        GlyphCell { tight, wide, dense }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_advances_are_positive_and_space_is_wide_enough() {
        let mut engine = TextEngine::new();
        let font = Font::DEFAULT;
        let a = engine.advance(font, "A");
        let space = engine.advance(font, " ");
        assert!(a >= 0.2);
        assert!(space >= 0.2);
        let cjk = engine.advance(font, "隐");
        assert!(cjk >= 0.2);
    }

    #[test]
    fn glyph_cells_are_128_square_with_two_channels() {
        let mut engine = TextEngine::new();
        let cell = engine.cell(Font::DEFAULT, "A", true);
        assert_eq!(cell.tight.len(), GLYPH_CELL * GLYPH_CELL);
        assert_eq!(cell.wide.len(), GLYPH_CELL * GLYPH_CELL);
        assert!(!cell.dense);
        assert!(cell.tight.iter().any(|value| *value > 0));
        assert!(cell.wide.iter().any(|value| *value > 0));
        let again = engine.cell(Font::DEFAULT, "A", true);
        assert_eq!(&*cell.tight, &*again.tight);
    }

    #[test]
    fn dense_chars_use_the_light_weight_and_fainter_wide_channel() {
        assert!(wide_gain(true) < wide_gain(false));
        assert!((wide_gain(true) - 0.9).abs() < 1e-6);
        let mut engine = TextEngine::new();
        let bold = Font { weight: Weight::Bold, ..Font::DEFAULT };
        let cell = engine.cell(bold, "隐", true);
        assert!(cell.dense);
        assert!(cell.wide.iter().any(|value| *value > 0));
        assert_eq!(dense_render_font(bold, true).weight, Weight::Medium);
        assert_eq!(dense_render_font(bold, false).weight, Weight::Bold);
        assert_eq!(dense_render_font(Font { weight: Weight::Normal, ..Font::DEFAULT }, true).weight, Weight::Normal);
        let note = engine.cell(Font::DEFAULT, "隐", false);
        assert!(!note.dense);
    }

    #[test]
    fn notes_rasterise_italic_serif_at_the_same_cell_size() {
        let mut engine = TextEngine::new();
        let note_font = Font {
            family: iced::font::Family::Serif,
            weight: Weight::Medium,
            style: iced::font::Style::Italic,
            ..Font::DEFAULT
        };
        let cell = engine.cell(note_font, "x", false);
        assert_eq!(cell.tight.len(), GLYPH_CELL * GLYPH_CELL);
        assert!(cell.wide.iter().any(|value| *value > 0));
    }

    #[test]
    fn dense_range_matches_the_original_regex() {
        assert!(is_dense_char('漢'));
        assert!(is_dense_char('あ'));
        assert!(is_dense_char('한'));
        assert!(!is_dense_char('A'));
        assert!(!is_dense_char('é'));
    }

    #[test]
    fn box_blur_spreads_a_single_pixel_and_preserves_a_flat_field() {
        let mut flat = vec![1.0_f32; GLYPH_CELL * GLYPH_CELL];
        let mut scratch = vec![0.0_f32; GLYPH_CELL * GLYPH_CELL];
        blur(&mut flat, &mut scratch, TIGHT_RADIUS);
        // Interior stays flat; the cell's outside is treated as zero by the box blur, so edges dim.
        for y in 8..GLYPH_CELL - 8 {
            for x in 8..GLYPH_CELL - 8 {
                let value = flat[y * GLYPH_CELL + x];
                assert!((value - 1.0).abs() < 1e-4, "interior blur {value}");
            }
        }
        assert!(flat[0] < 1.0);

        let mut impulse = vec![0.0_f32; GLYPH_CELL * GLYPH_CELL];
        impulse[(GLYPH_CELL / 2) * GLYPH_CELL + GLYPH_CELL / 2] = 1.0;
        let mut scratch = vec![0.0_f32; GLYPH_CELL * GLYPH_CELL];
        blur(&mut impulse, &mut scratch, TIGHT_RADIUS);
        let center = impulse[(GLYPH_CELL / 2) * GLYPH_CELL + GLYPH_CELL / 2];
        assert!(center > 0.0);
        // The three box passes spread the impulse symmetrically and conserve its mass.
        let sum: f32 = impulse.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3);
        let mirror = impulse[(GLYPH_CELL / 2) * GLYPH_CELL + GLYPH_CELL / 2 + 2];
        let opposite = impulse[(GLYPH_CELL / 2) * GLYPH_CELL + GLYPH_CELL / 2 - 2];
        assert!((mirror - opposite).abs() < 1e-6);
    }

    #[test]
    fn bilinear_sampling_clamps_outside_the_cell() {
        let mut cell = GlyphCell {
            tight: vec![0u8; GLYPH_CELL * GLYPH_CELL].into_boxed_slice(),
            wide: vec![0u8; GLYPH_CELL * GLYPH_CELL].into_boxed_slice(),
            dense: false,
        };
        // Set the top-left texel and verify samples at the far corners clamp to it or zero.
        cell.tight[0] = 255;
        assert!(cell.sample(-1.0, 1.0).0 > 0.9);
        assert_eq!(cell.sample(1.0, -1.0).0, 0.0);
        assert_eq!(cell.sample(-2.0, 3.0).0, cell.sample(-1.0, 1.0).0);
    }
}
