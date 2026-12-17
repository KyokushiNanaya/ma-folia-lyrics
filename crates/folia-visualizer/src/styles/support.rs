// Small shared helpers for the lyric styles ported after the original nine:
// timed word fallbacks, measured wrapping and deterministic colour mixing.

use folia_core::{Line, Rgb, Word};
use iced::Font;

/// The line's timed words, estimating them evenly when the source has none.
pub fn timed_words(line: &Line) -> Vec<Word> {
    if !line.words.is_empty() {
        return line.words.clone();
    }
    if line.text.trim().is_empty() {
        return Vec::new();
    }
    folia_lyrics::spread(&line.text, line.start, line.end.max(line.start + 0.05))
}

/// One measured word placed on a wrapped row. Positions are relative to the row's left edge.
#[derive(Debug, Clone)]
pub struct PlacedWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub x: f32,
    pub width: f32,
}

/// A wrapped row of measured words.
#[derive(Debug, Clone, Default)]
pub struct WordRow {
    pub words: Vec<PlacedWord>,
    pub width: f32,
}

/// Measures words with `font` at `px` and wraps them at `max_width`.
/// `space` is the extra gap between words; it is not appended to their text.
pub fn wrap_words(words: &[Word], font: Font, px: f32, max_width: f32, space: f32) -> Vec<WordRow> {
    let mut rows: Vec<WordRow> = Vec::new();
    let mut current = WordRow::default();
    let mut cursor = 0.0_f32;
    for word in words {
        let text = word.text.trim();
        if text.is_empty() {
            continue;
        }
        let width = crate::measure(text, px, font, f32::INFINITY).width.max(1.0);
        if !current.words.is_empty() && cursor + width > max_width {
            current.width = cursor - space;
            rows.push(std::mem::take(&mut current));
            cursor = 0.0;
        }
        current.words.push(PlacedWord { text: text.to_owned(), start: word.start, end: word.end, x: cursor, width });
        cursor += width + space;
    }
    if !current.words.is_empty() {
        current.width = cursor - space;
        rows.push(current);
    }
    rows
}

/// Width of `text` on one line at `px`.
pub fn text_width(text: &str, font: Font, px: f32) -> f32 {
    crate::measure(text, px, font, f32::INFINITY).width
}

/// Linear blend of two theme colours in sRGB.
pub fn mix(first: Rgb, second: Rgb, amount: f64) -> Rgb {
    first.mix(second, amount as f32)
}

/// Shifts `rgb` towards white or black by `amount` (`positive` lightens).
pub fn shade(rgb: Rgb, amount: f64) -> Rgb {
    let target = if amount >= 0.0 { Rgb { r: 255, g: 255, b: 255 } } else { Rgb { r: 0, g: 0, b: 0 } };
    rgb.mix(target, amount.abs() as f32)
}

/// Ease-out-back curve for pop-in without importing a full spring.
pub fn pop(progress: f64) -> f64 {
    let p = progress.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (p - 1.0).powi(3) + c1 * (p - 1.0).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_words_fall_back_evenly_and_wrap_within_width() {
        let line = Line { text: "one two three four".to_owned(), start: 1.0, end: 3.0, ..Line::default() };
        let words = timed_words(&line);
        assert_eq!(words.len(), 4);
        assert!(words.windows(2).all(|pair| pair[0].start <= pair[1].start));
        let rows = wrap_words(&words, crate::BOLD, 20.0, 70.0, 4.0);
        assert!(rows.len() >= 2);
        assert!(rows.iter().all(|row| row.width <= 70.5 || row.words.len() == 1));
    }
}
