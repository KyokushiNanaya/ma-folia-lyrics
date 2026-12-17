// Text shaping and wrapping for Cappella's chat bubbles. The original measures with pretext
// and renders DOM text; this module uses cosmic-text for the same wrapping/padding model and
// exposes per-grapheme positions for the character fade and bubble-size timelines.

use std::collections::HashMap;
use std::rc::Rc;

use cosmic_text::{Attrs, Buffer, Family as CosmicFamily, Metrics, Shaping, Weight, Wrap};
use iced::font::Family as IcedFamily;

use super::message::CAPPELLA_BUBBLE_FONT_WEIGHT;
use super::reveal::BubbleSize;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum FamilyKey {
    Name(String),
    Serif,
    SansSerif,
    Cursive,
    Fantasy,
    Monospace,
}

impl FamilyKey {
    fn from_iced(family: IcedFamily) -> Self {
        match family {
            IcedFamily::Name(name) => Self::Name(name.to_owned()),
            IcedFamily::Serif => Self::Serif,
            IcedFamily::SansSerif => Self::SansSerif,
            IcedFamily::Cursive => Self::Cursive,
            IcedFamily::Fantasy => Self::Fantasy,
            IcedFamily::Monospace => Self::Monospace,
        }
    }

    fn cosmic(&self) -> CosmicFamily<'_> {
        match self {
            Self::Name(name) => CosmicFamily::Name(name.as_str()),
            Self::Serif => CosmicFamily::Serif,
            Self::SansSerif => CosmicFamily::SansSerif,
            Self::Cursive => CosmicFamily::Cursive,
            Self::Fantasy => CosmicFamily::Fantasy,
            Self::Monospace => CosmicFamily::Monospace,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct LayoutKey {
    text: String,
    font_size: u32,
    line_height: u32,
    max_width: u32,
    family: FamilyKey,
    weight: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct GlyphPosition {
    pub x: f32,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct TextLayout {
    pub line_count: usize,
    pub max_width: f32,
    pub grapheme_ranges: Vec<(usize, usize)>,
    pub positions: Vec<Option<GlyphPosition>>,
}

pub struct TextEngine {
    cache: HashMap<LayoutKey, Rc<TextLayout>>,
}

impl TextEngine {
    pub fn new() -> Self {
        Self { cache: HashMap::new() }
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    pub fn layout(
        &mut self,
        text: &str,
        font_size: f64,
        line_height_px: f64,
        max_width: f64,
        family: IcedFamily,
    ) -> Rc<TextLayout> {
        let key = LayoutKey {
            text: text.to_owned(),
            font_size: font_size.to_bits() as u32,
            line_height: line_height_px.to_bits() as u32,
            max_width: max_width.to_bits() as u32,
            family: FamilyKey::from_iced(family),
            weight: CAPPELLA_BUBBLE_FONT_WEIGHT,
        };
        if let Some(layout) = self.cache.get(&key) {
            return layout.clone();
        }
        let layout = Rc::new(self.shape(text, font_size, line_height_px, max_width, &key.family));
        if self.cache.len() > 512 {
            self.cache.clear();
        }
        self.cache.insert(key, layout.clone());
        layout
    }

    fn shape(&self, text: &str, font_size: f64, line_height_px: f64, max_width: f64, family: &FamilyKey) -> TextLayout {
        let metrics = Metrics::new(font_size as f32, line_height_px.round().max(1.0) as f32);
        let attrs = Attrs::new().family(family.cosmic()).weight(Weight(CAPPELLA_BUBBLE_FONT_WEIGHT));
        let mut shared =
            iced::advanced::graphics::text::font_system().write().unwrap_or_else(std::sync::PoisonError::into_inner);
        let font_system = shared.raw();
        let mut buffer = Buffer::new(font_system, metrics);
        buffer.set_wrap(font_system, Wrap::WordOrGlyph);
        buffer.set_size(font_system, Some(max_width.max(1.0) as f32), None);
        buffer.set_text(font_system, text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(font_system, false);

        let grapheme_ranges: Vec<(usize, usize)> =
            folia_lyrics::graphemes(text).into_iter().map(|range| (range.start, range.end)).collect();
        let mut positions: Vec<Option<GlyphPosition>> = vec![None; grapheme_ranges.len()];
        let mut line_count = 0usize;
        let mut max_line_width = 0.0_f32;
        for (line_index, run) in buffer.layout_runs().enumerate() {
            line_count = line_count.max(line_index + 1);
            max_line_width = max_line_width.max(run.line_w);
            let mut grapheme_index = 0usize;
            for glyph in run.glyphs {
                while grapheme_index < grapheme_ranges.len() && grapheme_ranges[grapheme_index].1 <= glyph.start {
                    grapheme_index += 1;
                }
                if grapheme_index >= grapheme_ranges.len() {
                    break;
                }
                let (start, end) = grapheme_ranges[grapheme_index];
                if (glyph.start < end && glyph.end > start || glyph.start >= start && glyph.start < end)
                    && positions[grapheme_index].is_none()
                {
                    positions[grapheme_index] = Some(GlyphPosition { x: glyph.x, line: line_index });
                }
            }
        }
        TextLayout { line_count: line_count.max(1), max_width: max_line_width, grapheme_ranges, positions }
    }

    pub fn measure_bubble(
        &mut self,
        text: &str,
        family: IcedFamily,
        font_size: f64,
        line_height_px: f64,
        max_text_width: f64,
        padding_x: f64,
        padding_y: f64,
    ) -> BubbleSize {
        let safe_text = if text.is_empty() { " " } else { text };
        let layout = self.layout(safe_text, font_size, line_height_px, max_text_width.max(1.0), family);
        let text_width = f64::from(layout.max_width).max(font_size);
        let text_height = layout.line_count.max(1) as f64 * line_height_px;
        BubbleSize {
            width: (text_width.min(max_text_width) + padding_x * 2.0 + 2.0).ceil(),
            height: (text_height + padding_y * 2.0 + 2.0).ceil(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_measurement_adds_padding_and_border() {
        let mut engine = TextEngine::new();
        let size = engine.measure_bubble("Hello", IcedFamily::SansSerif, 20.0, 29.0, 400.0, 16.0, 12.0);
        assert!(size.width >= 34.0 && size.height >= 55.0);
        assert!(size.width < 200.0);
    }

    #[test]
    fn long_text_wraps_and_increases_height() {
        let mut engine = TextEngine::new();
        let short = engine.measure_bubble("hello", IcedFamily::SansSerif, 20.0, 29.0, 80.0, 10.0, 10.0);
        let long =
            engine.measure_bubble("hello world this line is long", IcedFamily::SansSerif, 20.0, 29.0, 80.0, 10.0, 10.0);
        assert!(long.height > short.height);
        assert!(long.width <= 80.0 + 20.0 + 2.0 + 0.01);
    }

    #[test]
    fn first_glyph_starts_at_the_line_origin() {
        let mut engine = TextEngine::new();
        let layout = engine.layout("ABC", 20.0, 29.0, 400.0, IcedFamily::SansSerif);
        let first = layout.positions[0].unwrap_or(GlyphPosition { x: f32::NAN, line: usize::MAX });
        assert!(first.x.abs() < 0.01, "first glyph x was {}", first.x);
        assert_eq!(first.line, 0);
    }
}
