// LRC timing plus the layout and grapheme helpers shared with ma-folia-lyrics' styles.

mod align;
mod clock;
mod graphemes;
mod hints;
mod layout;
mod lrc;
mod paragraphs;
mod sentences;
mod words;

pub use graphemes::{GraphemeTiming, WordSpan, grapheme_timeline, graphemes, word_spans};
pub use hints::{LinePhases, RenderHints, Reveal, Transition, active_line};
pub use layout::{LayoutUnit, display_words, layout_units};
pub use paragraphs::{
    ParagraphBoundary, ParagraphDraft, ParagraphKind, ParagraphParams, StructureLine, classify, count_word_like,
    draft_paragraphs, gap_threshold, metadata_changed, split_oversized, structure_lines,
};
pub use sentences::{is_js_space, split_sentences};
pub use words::spread;

use folia_core::Lyrics;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Lrc,
    EnhancedLrc,
}

impl Format {
    /// Guesses the format of text-based lyrics from their content.
    pub fn detect(content: &str) -> Format {
        let content = content.trim_start_matches('\u{feff}').trim();
        if !clock::scan(content, '<', '>').is_empty() || content.lines().any(has_inline_word_tags) {
            Format::EnhancedLrc
        } else {
            Format::Lrc
        }
    }
}

/// Parses `content` in `format`, matching optional translation and romanization tracks to its lines.
pub fn parse(format: Format, content: &str, translation: &str, romanization: &str) -> Lyrics {
    match format {
        Format::Lrc => lrc::parse(content, translation, romanization),
        Format::EnhancedLrc => lrc::parse_enhanced(content, translation, romanization),
    }
}

/// Lines of a lyric file without a byte order mark or carriage returns.
fn text_lines(content: &str) -> std::str::Lines<'_> {
    content.trim_start_matches('\u{feff}').lines()
}

/// `[mm:ss.xx]word[mm:ss.xx]…`: a timed line whose text is followed by another tag.
fn has_inline_word_tags(line: &str) -> bool {
    let line = line.trim_start();
    let tags = clock::scan(line, '[', ']');
    match tags.as_slice() {
        [first, second, ..] => {
            let between = &line[first.end..second.start];
            first.start == 0 && !between.is_empty() && !between.contains(['[', ']', '\n'])
        }
        _ => false,
    }
}
