// Text shaping for Fume's article. The original measures with pretext (canvas) and draws with
// Canvas 2D text; this module shapes with the iced font system's cosmic-text so measurement and
// iced's own `fill_text` agree, exposes per-grapheme positions for the camera focus and glyph runs,
// and reproduces the single-line font-size search of `chooseSingleLineFontPx`.

use std::collections::HashMap;
use std::rc::Rc;

use cosmic_text::{Attrs, Buffer, Family as CosmicFamily, Metrics, Shaping, Weight as CosmicWeight, Wrap};
use iced::Font;
use iced::font::{Family as IcedFamily, Weight};

use super::reveal::Variant;
use crate::Typography;

/// The body face is the original's weight 640 fallback, the hero face its 780 fallback, mapped to
/// the nearest weight iced can render (semibold and extra bold).
const BODY_FALLBACK_WEIGHT: Weight = Weight::Semibold;
const HERO_FALLBACK_WEIGHT: Weight = Weight::ExtraBold;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShapeFont {
    pub family: IcedFamily,
    pub weight: u16,
}

impl ShapeFont {
    fn from_font(font: Font) -> Self {
        Self { family: font.family, weight: weight_number(font.weight) }
    }

    fn cosmic_family(self) -> CosmicFamily<'static> {
        match self.family {
            IcedFamily::Name(name) => CosmicFamily::Name(name),
            IcedFamily::Serif => CosmicFamily::Serif,
            IcedFamily::SansSerif => CosmicFamily::SansSerif,
            IcedFamily::Cursive => CosmicFamily::Cursive,
            IcedFamily::Fantasy => CosmicFamily::Fantasy,
            IcedFamily::Monospace => CosmicFamily::Monospace,
        }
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

/// The two faces Fume sets its lyrics in. `resolveThemeFontWeight(theme, 780 / 640)` reads the
/// project's typography weight override first; the original's theme weight field has no other
/// equivalent here.
#[derive(Clone, Copy, Debug)]
pub struct FumeFonts {
    pub body: Font,
    pub hero: Font,
}

impl FumeFonts {
    pub fn font(&self, variant: Variant) -> Font {
        match variant {
            Variant::Body => self.body,
            Variant::Hero => self.hero,
        }
    }

    pub fn shape(&self, variant: Variant) -> ShapeFont {
        ShapeFont::from_font(self.font(variant))
    }
}

pub fn resolve_fonts(typography: Typography) -> FumeFonts {
    let body_weight = typography.weight.unwrap_or(BODY_FALLBACK_WEIGHT);
    let hero_weight = typography.weight.unwrap_or(HERO_FALLBACK_WEIGHT);
    FumeFonts {
        body: typography.font(Font { weight: body_weight, ..Font::DEFAULT }),
        hero: typography.font(Font { weight: hero_weight, ..Font::DEFAULT }),
    }
}

/// One visual line of shaped text, with per-grapheme offsets from the line's left edge.
#[derive(Debug, Clone)]
pub struct PreparedLine {
    pub text: String,
    /// Inclusive global grapheme index where the line starts.
    pub start: usize,
    /// Exclusive global grapheme index where the line ends.
    pub end: usize,
    /// Left edge of each grapheme relative to the line origin.
    pub glyph_x: Vec<f64>,
    /// Advance of each grapheme within the line.
    pub glyph_advance: Vec<f64>,
    pub width: f64,
}

#[derive(Debug, Clone, Default)]
pub struct PreparedText {
    pub lines: Vec<PreparedLine>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct RefKey {
    text: String,
    font: ShapeFont,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct LayoutKey {
    text: String,
    font: ShapeFont,
    px: u32,
    width: u32,
}

/// Reference size of the linear natural-width table. Cosmic-text advances scale linearly with the
/// required pixel size, so one shaping answers every candidate of the font-size search.
const REFERENCE_PX: f64 = 24.0;
const REF_LIMIT: usize = 1024;
const LAYOUT_LIMIT: usize = 256;

#[derive(Default)]
pub struct TextEngine {
    refs: HashMap<RefKey, f64>,
    layouts: HashMap<LayoutKey, Rc<PreparedText>>,
}

impl TextEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Natural width of `text` on one line at `px`, trailing hanging whitespace left out.
    pub fn natural_width(&mut self, text: &str, font: ShapeFont, px: f64) -> f64 {
        if px <= 0.0 {
            return 0.0;
        }
        let trimmed = trim_hanging_end(text);
        if trimmed.is_empty() {
            return 0.0;
        }
        let key = RefKey { text: trimmed.to_owned(), font };
        let reference = match self.refs.get(&key) {
            Some(width) => *width,
            None => {
                let width = measure_natural(trimmed, font);
                if self.refs.len() >= REF_LIMIT {
                    self.refs.clear();
                }
                self.refs.insert(key, width);
                width
            }
        };
        reference * px / REFERENCE_PX
    }

    /// Whether `text` fits on one line at `px` within `width` (`fitsOnOneLine`:
    /// `countLines(prepared, width) <= 1`). A hard line break always makes more than one line; a
    /// run with no break opportunity (a single unbreakable word) stays on one overflowing line.
    pub fn fits_on_one_line(&mut self, text: &str, font: ShapeFont, px: f64, width: f64) -> bool {
        if text.contains('\n') {
            return false;
        }
        if !has_break_opportunity(trim_hanging_end(text)) {
            return true;
        }
        self.natural_width(text, font, px) <= width
    }

    /// Wrapped line count of `text` at `px` within `width`.
    pub fn line_count(&mut self, text: &str, font: ShapeFont, px: f64, width: f64) -> usize {
        self.layout_wrapped(text, font, px, width).lines.len().max(1)
    }

    /// Lays `text` out with word wrapping at `width` (`layoutWithLines`).
    pub fn layout_wrapped(&mut self, text: &str, font: ShapeFont, px: f64, width: f64) -> Rc<PreparedText> {
        let key = LayoutKey { text: text.to_owned(), font, px: (px as f32).to_bits(), width: (width as f32).to_bits() };
        if let Some(layout) = self.layouts.get(&key) {
            return layout.clone();
        }
        let layout = Rc::new(shape_wrapped(text, font, px, width));
        if self.layouts.len() >= LAYOUT_LIMIT {
            self.layouts.clear();
        }
        self.layouts.insert(key, layout.clone());
        layout
    }
}

fn trim_hanging_end(text: &str) -> &str {
    text.trim_end_matches(folia_lyrics::is_js_space)
}

/// Whether the line breaker may break `text` somewhere, so that a too-wide text wraps to at least
/// two lines instead of overflowing on one.
fn has_break_opportunity(text: &str) -> bool {
    text.chars().any(|c| folia_lyrics::is_js_space(c) || c == '-' || c == '/') || super::math::is_cjk(text)
}

fn measure_natural(text: &str, font: ShapeFont) -> f64 {
    let mut shared =
        iced::advanced::graphics::text::font_system().write().unwrap_or_else(std::sync::PoisonError::into_inner);
    let font_system = shared.raw();
    let metrics = Metrics::new(REFERENCE_PX as f32, (REFERENCE_PX * 1.2) as f32);
    let mut buffer = Buffer::new(font_system, metrics);
    buffer.set_wrap(font_system, Wrap::None);
    buffer.set_size(font_system, None, None);
    let attrs = Attrs::new().family(font.cosmic_family()).weight(CosmicWeight(font.weight));
    buffer.set_text(font_system, text, &attrs, Shaping::Advanced, None);
    buffer.layout_runs().map(|run| f64::from(run.line_w)).fold(0.0_f64, |widest, width| widest.max(width))
}

fn shape_wrapped(text: &str, font: ShapeFont, px: f64, width: f64) -> PreparedText {
    let px = (px.max(0.01)) as f32;
    let width = (width.max(0.0)) as f32;
    let graphemes = folia_lyrics::graphemes(text);
    if graphemes.is_empty() {
        return PreparedText::default();
    }
    let mut line_offsets = Vec::new();
    {
        let mut base = 0usize;
        for part in text.split('\n') {
            line_offsets.push(base);
            base += part.len() + 1;
        }
    }

    let mut shared =
        iced::advanced::graphics::text::font_system().write().unwrap_or_else(std::sync::PoisonError::into_inner);
    let font_system = shared.raw();
    let metrics = Metrics::new(px, (px * 1.2).max(0.01));
    let mut buffer = Buffer::new(font_system, metrics);
    buffer.set_wrap(font_system, Wrap::Word);
    buffer.set_size(font_system, Some(width), None);
    let attrs = Attrs::new().family(font.cosmic_family()).weight(CosmicWeight(font.weight));
    buffer.set_text(font_system, text, &attrs, Shaping::Advanced, None);

    let mut lines = Vec::new();
    for run in buffer.layout_runs() {
        let glyphs = run.glyphs;
        if glyphs.is_empty() {
            continue;
        }
        let base = line_offsets.get(run.line_i).copied().unwrap_or(0);
        let mut min_byte = usize::MAX;
        let mut max_byte = 0usize;
        for glyph in glyphs {
            min_byte = min_byte.min(base + glyph.start);
            max_byte = max_byte.max(base + glyph.end);
        }
        if min_byte >= max_byte {
            continue;
        }
        let start = graphemes.partition_point(|range| range.end <= min_byte);
        let end = graphemes.partition_point(|range| range.start < max_byte);
        if start >= end {
            continue;
        }
        let origin = glyphs.first().map_or(0.0_f32, |glyph| glyph.x);
        let count = end - start;
        let mut glyph_x = vec![0.0_f64; count];
        let mut cursor = 0usize;
        for (local, range) in graphemes[start..end].iter().enumerate() {
            while cursor < glyphs.len() && base + glyphs[cursor].end <= range.start {
                cursor += 1;
            }
            let x = if let Some(glyph) = glyphs.get(cursor) {
                if base + glyph.start <= range.start && range.start < base + glyph.end {
                    glyph.x
                } else if cursor > 0 {
                    let previous = &glyphs[cursor - 1];
                    previous.x + previous.w
                } else {
                    glyph.x
                }
            } else {
                let last = &glyphs[glyphs.len() - 1];
                last.x + last.w
            };
            glyph_x[local] = f64::from(x - origin);
        }

        let mut ink_right = 0.0_f32;
        let mut has_ink = false;
        for glyph in glyphs {
            let cluster = text.get(base + glyph.start..base + glyph.end).unwrap_or("");
            if !cluster.chars().all(folia_lyrics::is_js_space) {
                has_ink = true;
                ink_right = ink_right.max(glyph.x + glyph.w);
            }
        }
        let width = if has_ink { f64::from(ink_right - origin) } else { f64::from(run.line_w) };
        let mut glyph_advance = vec![0.0_f64; count];
        for (local, advance) in glyph_advance.iter_mut().enumerate() {
            let current = glyph_x.get(local).copied().unwrap_or(0.0);
            let next = if local + 1 < count { glyph_x.get(local + 1).copied().unwrap_or(width) } else { width };
            *advance = (next - current).max(0.0);
        }
        let byte_start = graphemes[start].start;
        let byte_end = graphemes[end - 1].end;
        let line_text = text.get(byte_start..byte_end).unwrap_or("").to_owned();
        lines.push(PreparedLine { text: line_text, start, end, glyph_x, glyph_advance, width });
    }
    PreparedText { lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> ShapeFont {
        resolve_fonts(Typography::default()).shape(Variant::Body)
    }

    #[test]
    fn natural_width_is_linear_in_font_size() {
        let mut engine = TextEngine::new();
        let font = font();
        let small = engine.natural_width("alpha beta gamma", font, 24.0);
        let large = engine.natural_width("alpha beta gamma", font, 48.0);
        assert!(small > 0.0);
        assert!((large - small * 2.0).abs() <= small * 0.002, "widths {small} and {large}");
        assert_eq!(engine.natural_width("", font, 24.0), 0.0);
    }

    #[test]
    fn wrapping_splits_words_and_tracks_grapheme_offsets() {
        let mut engine = TextEngine::new();
        let font = font();
        let single = engine.layout_wrapped("hello world", font, 24.0, 1000.0);
        assert_eq!(single.lines.len(), 1);
        assert_eq!(single.lines[0].text, "hello world");
        assert_eq!(single.lines[0].start, 0);
        assert_eq!(single.lines[0].end, 11);
        let offsets = &single.lines[0].glyph_x;
        assert_eq!(offsets.len(), 11);
        assert!(offsets.windows(2).all(|pair| pair[0] <= pair[1]), "glyph offsets must not go backwards");
        assert!(offsets[0].abs() < 0.01);
        assert!(single.lines[0].width > offsets[10]);
        assert!(engine.fits_on_one_line("hello world", font, 24.0, 1000.0));
        assert!(engine.fits_on_one_line("hello world", font, 12.0, 1000.0));
        assert!(!engine.fits_on_one_line("hello world", font, 24.0, 10.0));
        // An unbreakable word stays on one overflowing line, like the original's line counter.
        assert!(engine.fits_on_one_line("supercalifragilisticexpialidocious", font, 24.0, 10.0));
        // A break opportunity makes an over-wide line wrap.
        assert!(!engine.fits_on_one_line("supercalifragilistic expialidocious", font, 24.0, 10.0));
        let wrapped = engine.layout_wrapped("hello world hello world hello world", font, 24.0, 120.0);
        assert!(wrapped.lines.len() > 1, "a long line wraps to more than one line");
        assert_eq!(engine.line_count("hello world hello world hello world", font, 24.0, 120.0), wrapped.lines.len());
        let mut previous_end = 0;
        for line in &wrapped.lines {
            assert!(line.start >= previous_end);
            assert!(line.end > line.start);
            assert_eq!(line.glyph_x.len(), line.end - line.start);
            assert_eq!(line.glyph_advance.len(), line.end - line.start);
            previous_end = line.end;
        }
    }

    #[test]
    fn hard_line_breaks_never_fit_on_one_line() {
        let mut engine = TextEngine::new();
        let font = font();
        assert!(!engine.fits_on_one_line("a\nb", font, 10.0, 10_000.0));
        let layout = engine.layout_wrapped("a\nb", font, 24.0, 1000.0);
        assert_eq!(layout.lines.len(), 2);
        assert_eq!(layout.lines[0].text, "a");
        assert_eq!(layout.lines[1].text, "b");
    }

    #[test]
    fn cjk_graphemes_get_positions() {
        let mut engine = TextEngine::new();
        let font = font();
        let layout = engine.layout_wrapped("浮名 test", font, 24.0, 1000.0);
        assert_eq!(layout.lines.len(), 1);
        assert_eq!(layout.lines[0].end, 7);
        assert!(layout.lines[0].glyph_x.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(layout.lines[0].glyph_x[1] > layout.lines[0].glyph_x[0]);
    }
}
