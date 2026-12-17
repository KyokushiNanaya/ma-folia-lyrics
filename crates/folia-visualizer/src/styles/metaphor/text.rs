// Shared-iced-font shaping and cached vector outlines for Metaphor. Upstream rasterises each
// glyph into a 128x128 two-channel atlas and draws it as a textured quad; this port keeps the
// same shaping/measurement font system and renders cached vector glyph outlines so canvas
// transforms (camera roll, shot zoom, glyph melt) apply to the ink.

use std::collections::HashMap;
use std::sync::PoisonError;

use iced::Font;
use iced::advanced::graphics::text::cosmic_text::{
    Attrs, Buffer, CacheKey, Command, Metrics, Shaping, SwashCache, Wrap,
};
use iced::advanced::graphics::text::{font_system, to_attributes};
use iced::font::Weight;
use iced::widget::canvas::Path;

/// Upstream glyph cell em size: 72 px glyph height in a 128 px cell (28 px padding).
pub const GLYPH_EM: f64 = 72.0;
/// Baseline offset from the em-box centre: `(PAD + EM * 0.86 - CELL / 2) / EM = 0.36`.
const BASELINE_CENTER: f64 = 0.36;
const DENSE_WEIGHT: u16 = 500;
const CACHE_LIMIT: usize = 2048;

#[derive(Clone, Copy)]
struct GlyphDraw {
    cache_key: CacheKey,
    pen_x: f32,
}

pub struct GlyphInfo {
    pub advance: f64,
    pub path: Option<Path>,
    pub dense: bool,
}

pub struct TextEngine {
    cache: HashMap<(Font, bool), HashMap<String, GlyphInfo>>,
    swash: SwashCache,
    entries: usize,
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEngine {
    pub fn new() -> Self {
        Self { cache: HashMap::new(), swash: SwashCache::new(), entries: 0 }
    }

    pub fn clear(&mut self) {
        self.cache.clear();
        self.entries = 0;
    }

    pub fn ensure(&mut self, font: Font, text: &str, dense_allowed: bool) {
        if self.cache.get(&(font, dense_allowed)).is_some_and(|map| map.contains_key(text)) {
            return;
        }
        if self.entries >= CACHE_LIMIT {
            self.clear();
        }
        let info = self.build(font, text, dense_allowed);
        self.cache.entry((font, dense_allowed)).or_default().insert(text.to_owned(), info);
        self.entries += 1;
    }

    pub fn info(&self, font: Font, text: &str, dense_allowed: bool) -> Option<&GlyphInfo> {
        self.cache.get(&(font, dense_allowed)).and_then(|map| map.get(text))
    }

    pub fn advance(&mut self, font: Font, text: &str, dense_allowed: bool) -> f64 {
        self.ensure(font, text, dense_allowed);
        self.info(font, text, dense_allowed).map_or(0.2, |info| info.advance)
    }

    fn build(&mut self, font: Font, text: &str, dense_allowed: bool) -> GlyphInfo {
        let dense = dense_allowed && text.chars().any(is_dense_char);
        let outline_font = if dense && weight_number(font.weight) > DENSE_WEIGHT {
            Font { weight: Weight::Medium, ..font }
        } else {
            font
        };
        let mut shared = font_system().write().unwrap_or_else(PoisonError::into_inner);
        let system = shared.raw();
        let attrs = to_attributes(font);
        let (measure_width, glyphs) = shape_glyphs(&mut *system, text, &attrs);
        let (outline_width, outline_glyphs) = if outline_font != font {
            let outline_attrs = to_attributes(outline_font);
            let (width, glyphs) = shape_glyphs(&mut *system, text, &outline_attrs);
            (width, glyphs)
        } else {
            (measure_width, glyphs)
        };
        let centered_width = if outline_width > 0.001 { outline_width } else { measure_width };
        let mut had_commands = false;
        let path = Path::new(|builder| {
            for glyph in &outline_glyphs {
                let Some(commands) = self.swash.get_outline_commands_uncached(&mut *system, glyph.cache_key) else {
                    continue;
                };
                for command in commands.iter() {
                    match *command {
                        Command::MoveTo(point) => {
                            had_commands = true;
                            builder.move_to(local_point(point.x, point.y, glyph.pen_x, centered_width));
                        }
                        Command::LineTo(point) => {
                            builder.line_to(local_point(point.x, point.y, glyph.pen_x, centered_width));
                        }
                        Command::QuadTo(control, to) => {
                            builder.quadratic_curve_to(
                                local_point(control.x, control.y, glyph.pen_x, centered_width),
                                local_point(to.x, to.y, glyph.pen_x, centered_width),
                            );
                        }
                        Command::CurveTo(control_a, control_b, to) => {
                            builder.bezier_curve_to(
                                local_point(control_a.x, control_a.y, glyph.pen_x, centered_width),
                                local_point(control_b.x, control_b.y, glyph.pen_x, centered_width),
                                local_point(to.x, to.y, glyph.pen_x, centered_width),
                            );
                        }
                        Command::Close => builder.close(),
                    }
                }
            }
        });
        let advance = (f64::from(measure_width) / GLYPH_EM).max(0.2);
        GlyphInfo { advance, path: had_commands.then_some(path), dense }
    }
}

fn local_point(x: f32, y: f32, pen_x: f32, centered_width: f32) -> iced::Point {
    iced::Point::new(
        ((f64::from(pen_x + x - centered_width / 2.0)) / GLYPH_EM) as f32,
        (BASELINE_CENTER - f64::from(y) / GLYPH_EM) as f32,
    )
}

fn shape_glyphs(
    system: &mut iced::advanced::graphics::text::cosmic_text::FontSystem,
    text: &str,
    attrs: &Attrs<'_>,
) -> (f32, Vec<GlyphDraw>) {
    let mut buffer = Buffer::new(system, Metrics::new(GLYPH_EM as f32, GLYPH_EM as f32 * 1.2));
    buffer.set_wrap(system, Wrap::None);
    buffer.set_size(system, None, None);
    buffer.set_text(system, text, attrs, Shaping::Advanced, None);
    let mut width = 0.0_f32;
    let mut glyphs = Vec::new();
    for run in buffer.layout_runs() {
        width = width.max(run.line_w);
        for glyph in run.glyphs {
            let physical = glyph.physical((0.0, 0.0), 1.0);
            glyphs.push(GlyphDraw { cache_key: physical.cache_key, pen_x: glyph.x + glyph.font_size * glyph.x_offset });
        }
    }
    (width, glyphs)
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

/// Dense CJK/Kana/Hangul ranges: the original rasterises these at weight <= 500 and with a
/// fainter wide halo.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_advances_are_positive_and_space_is_wide_enough() {
        let mut engine = TextEngine::new();
        let font = Font::DEFAULT;
        let a = engine.advance(font, "A", true);
        let space = engine.advance(font, " ", true);
        assert!(a >= 0.2);
        assert!(space >= 0.2);
        let cjk = engine.advance(font, "隐", true);
        assert!(cjk >= 0.2);
    }

    #[test]
    fn outlines_are_cached_and_dense_chars_are_marked() {
        let mut engine = TextEngine::new();
        let font = Font::DEFAULT;
        engine.ensure(font, "A", true);
        let info = engine.info(font, "A", true);
        assert!(info.is_some());
        if let Some(info) = info {
            assert!(info.path.is_some());
            assert!(!info.dense);
        }
        engine.ensure(font, "隐", true);
        assert!(engine.info(font, "隐", true).is_some_and(|info| info.dense));
        engine.ensure(font, "隐", false);
        assert!(engine.info(font, "隐", false).is_some_and(|info| !info.dense));
        assert!(engine.info(font, "A", true).is_some_and(|info| info.path.is_some()));
    }

    #[test]
    fn dense_range_matches_the_original_regex() {
        assert!(is_dense_char('漢'));
        assert!(is_dense_char('あ'));
        assert!(is_dense_char('한'));
        assert!(!is_dense_char('A'));
        assert!(!is_dense_char('é'));
    }
}
