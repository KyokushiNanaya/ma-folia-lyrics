// Metaphor's composition layout (`metaphorLayout.ts`): a line is split into segmented tokens with
// per-grapheme timings, then placed in em-sized world coordinates (block, stair, hero, column,
// scatter, justify). The camera later fits these world bounds to the stage.

use folia_core::Line;

use super::math::{Rng, clamp};
use super::program::Composition;

pub const LINE_HEIGHT: f64 = 1.14;
const COLUMN_MAX: usize = 6;
const COLUMN_PITCH: f64 = 1.08;
const COLUMN_GAP: f64 = 1.3;
const JUSTIFY_MAX: f64 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub const fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self { x0, y0, x1, y1 }
    }
}

#[derive(Clone, Debug)]
pub struct TokenChar {
    pub char: String,
    pub t0: f64,
    #[allow(dead_code)]
    pub t1: f64,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub text: String,
    pub chars: Vec<TokenChar>,
    pub word_like: bool,
    pub space: bool,
}

#[derive(Clone, Debug)]
pub struct Glyph {
    pub char: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub rot: f64,
    pub t0: f64,
    #[allow(dead_code)]
    pub t1: f64,
    pub word: usize,
    pub accent: bool,
    pub tint: Option<String>,
    pub seed: f64,
}

#[derive(Clone, Debug)]
pub struct WordRect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub t0: f64,
    pub t1: f64,
}

#[derive(Clone, Debug)]
pub struct Layout {
    #[allow(dead_code)]
    pub composition: Composition,
    pub glyphs: Vec<Glyph>,
    pub words: Vec<WordRect>,
    pub bounds: Rect,
}

impl Layout {
    pub fn empty(composition: Composition, bounds: Rect) -> Self {
        Self { composition, glyphs: Vec::new(), words: Vec::new(), bounds }
    }
}

fn is_space_only(text: &str) -> bool {
    !text.is_empty() && text.chars().all(char::is_whitespace)
}

struct Segment {
    text: String,
    start: usize,
    end: usize,
    word_like: bool,
}

fn segments(text: &str) -> Vec<Segment> {
    let ranges = folia_lyrics::graphemes(text);
    folia_lyrics::word_spans(text)
        .into_iter()
        .filter_map(|span| {
            let first = ranges.get(span.start)?;
            let last = ranges.get(span.end.checked_sub(1)?)?;
            let slice = text.get(first.start..last.end)?;
            Some(Segment { text: slice.to_owned(), start: span.start, end: span.end, word_like: !span.blank })
        })
        .collect()
}

pub fn build_tokens(line: &Line) -> Vec<Token> {
    let timeline = folia_lyrics::grapheme_timeline(line);
    let ranges = folia_lyrics::graphemes(&line.text);
    let grapheme_text = |index: usize| -> String {
        ranges.get(index).and_then(|range| line.text.get(range.clone())).map(str::to_owned).unwrap_or_default()
    };
    let mut tokens: Vec<Token> = Vec::new();
    let mut cursor = 0usize;
    for part in segments(&line.text) {
        let count = part.end.saturating_sub(part.start);
        let mut chars = Vec::new();
        for offset in 0..count {
            let index = cursor + offset;
            if let Some(timing) = timeline.get(index) {
                let char = grapheme_text(index);
                if !char.is_empty() {
                    chars.push(TokenChar { char, t0: timing.start, t1: timing.end });
                }
            }
        }
        cursor += count;
        if chars.is_empty() {
            continue;
        }
        let space = is_space_only(&part.text);
        tokens.push(Token { text: part.text, chars, word_like: part.word_like, space });
    }
    if cursor < timeline.len() {
        let mut rest = Vec::new();
        for index in cursor..timeline.len() {
            if let Some(timing) = timeline.get(index) {
                let char = grapheme_text(index);
                if !char.is_empty() {
                    rest.push(TokenChar { char, t0: timing.start, t1: timing.end });
                }
            }
        }
        if !rest.is_empty() {
            if let Some(last) = tokens.last_mut() {
                last.chars.extend(rest);
            } else {
                let text: String = rest.iter().map(|item| item.char.as_str()).collect();
                tokens.push(Token { text, chars: rest, word_like: true, space: false });
            }
        }
    }
    tokens
}

pub fn build_text_tokens(text: &str, time: f64) -> Vec<Token> {
    segments(text)
        .into_iter()
        .filter_map(|part| {
            let chars: Vec<TokenChar> = folia_lyrics::graphemes(&part.text)
                .into_iter()
                .filter_map(|range| {
                    part.text.get(range).map(|char| TokenChar { char: char.to_owned(), t0: time, t1: time })
                })
                .collect();
            if chars.is_empty() {
                return None;
            }
            let space = is_space_only(&part.text);
            Some(Token { text: part.text, chars, word_like: part.word_like, space })
        })
        .collect()
}

fn token_advance(token: &Token, measure: &mut dyn FnMut(&str) -> f64) -> f64 {
    token.chars.iter().map(|item| measure(item.char.as_str())).sum()
}

#[derive(Clone, Debug)]
struct Placed {
    token_index: usize,
    index: usize,
    x: f64,
    y: f64,
    size: f64,
    rot: f64,
    width: f64,
}

#[derive(Clone, Debug)]
struct SlotGlyph {
    char: String,
    t0: f64,
    t1: f64,
    x: f64,
    y: f64,
    size: f64,
    rot: f64,
    half: f64,
}

fn wrap_rows(tokens: &[Token], widths: &[f64], max_width: f64) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row: Vec<usize> = Vec::new();
    let mut width = 0.0_f64;
    for (index, token) in tokens.iter().enumerate() {
        let token_width = widths.get(index).copied().unwrap_or(0.0);
        if row.is_empty() && token.space {
            continue;
        }
        if !row.is_empty() && !token.space && width + token_width > max_width {
            rows.push(row);
            row = Vec::new();
            width = 0.0;
        }
        row.push(index);
        width += token_width;
    }
    if !row.is_empty() {
        rows.push(row);
    }
    rows.into_iter()
        .map(|mut indices| {
            while indices.last().is_some_and(|index| tokens.get(*index).is_some_and(|token| token.space)) {
                indices.pop();
            }
            indices
        })
        .filter(|indices| !indices.is_empty())
        .collect()
}

fn row_width(row: &[usize], widths: &[f64], sizes: &[f64]) -> f64 {
    row.iter().map(|index| widths.get(*index).copied().unwrap_or(0.0) * sizes.get(*index).copied().unwrap_or(1.0)).sum()
}

#[allow(clippy::too_many_arguments)]
fn place_rows(
    rows: &[Vec<usize>],
    tokens: &[Token],
    widths: &[f64],
    sizes: &[f64],
    row_left: &mut dyn FnMut(f64, usize) -> f64,
    token_rot: &mut dyn FnMut(usize) -> f64,
) -> Vec<Placed> {
    let mut placed = Vec::new();
    let mut top = 0.0_f64;
    for (row_index, row) in rows.iter().enumerate() {
        let height =
            row.iter().map(|index| sizes.get(*index).copied().unwrap_or(1.0)).fold(0.0_f64, f64::max) * LINE_HEIGHT;
        let mut x = row_left(row_width(row, widths, sizes), row_index);
        for index in row {
            let size = sizes.get(*index).copied().unwrap_or(1.0);
            let width = widths.get(*index).copied().unwrap_or(0.0) * size;
            if tokens.get(*index).is_some() {
                placed.push(Placed {
                    token_index: *index,
                    index: *index,
                    x,
                    y: top - height / 2.0,
                    size,
                    rot: token_rot(*index),
                    width,
                });
            }
            x += width;
        }
        top -= height;
    }
    placed
}

fn place_block(tokens: &[Token], widths: &[f64], total: f64) -> Vec<Placed> {
    let sizes = vec![1.0; tokens.len()];
    let rows = wrap_rows(tokens, widths, clamp((total * 2.2).sqrt(), 3.5, 11.0));
    place_rows(&rows, tokens, widths, &sizes, &mut |width, _| -width / 2.0, &mut |_| 0.0)
}

fn place_stair(tokens: &[Token], widths: &[f64], total: f64, rng: &mut Rng) -> Vec<Placed> {
    let sizes = vec![1.0; tokens.len()];
    let rows = wrap_rows(tokens, widths, clamp((total * 1.4).sqrt(), 3.0, 8.0));
    let step = 0.7 + rng.next() * 0.6;
    place_rows(&rows, tokens, widths, &sizes, &mut |_, row_index| row_index as f64 * step, &mut |_| 0.0)
}

fn place_hero(tokens: &[Token], widths: &[f64], total: f64) -> Vec<Placed> {
    let mut hero: Option<usize> = None;
    for (index, token) in tokens.iter().enumerate() {
        if token.word_like
            && hero.is_none_or(|current| {
                widths.get(index).copied().unwrap_or(0.0) >= widths.get(current).copied().unwrap_or(0.0)
            })
        {
            hero = Some(index);
        }
    }
    let Some(hero) = hero else {
        return place_block(tokens, widths, total);
    };
    let hero_width_raw = widths.get(hero).copied().unwrap_or(0.0);
    let hero_size = clamp(7.0 / hero_width_raw.max(0.5), 1.6, 3.0);
    let hero_width = hero_width_raw * hero_size;
    let sizes: Vec<f64> =
        widths.iter().enumerate().map(|(index, _)| if index == hero { hero_size } else { 1.0 }).collect();
    let side_width = hero_width.max(4.5);
    let before = wrap_rows(tokens.get(..hero).unwrap_or(&[]), widths.get(..hero).unwrap_or(&[]), side_width);
    let after = wrap_rows(tokens.get(hero + 1..).unwrap_or(&[]), widths.get(hero + 1..).unwrap_or(&[]), side_width)
        .into_iter()
        .map(|row| row.into_iter().map(|index| index + hero + 1).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let before_len = before.len();
    let mut rows = before;
    rows.push(vec![hero]);
    rows.extend(after);
    place_rows(
        &rows,
        tokens,
        widths,
        &sizes,
        &mut |width, row_index| {
            if row_index <= before_len { 0.0 } else { hero_width - width }
        },
        &mut |_| 0.0,
    )
}

fn place_scatter(tokens: &[Token], widths: &[f64], total: f64, rng: &mut Rng) -> Vec<Placed> {
    let sizes: Vec<f64> =
        tokens.iter().map(|token| if token.word_like { 0.8 + rng.next() * 0.8 } else { 1.0 }).collect();
    let scaled: Vec<f64> =
        widths.iter().enumerate().map(|(index, width)| width * sizes.get(index).copied().unwrap_or(1.0)).collect();
    let rows = wrap_rows(tokens, &scaled, clamp((total * 2.0).sqrt(), 3.5, 9.0));
    let rots: Vec<f64> = tokens.iter().map(|token| if token.space { 0.0 } else { (rng.next() - 0.5) * 0.18 }).collect();
    let shifts: Vec<f64> = rows.iter().map(|_| (rng.next() - 0.5) * 2.2).collect();
    place_rows(
        &rows,
        tokens,
        widths,
        &sizes,
        &mut |width, row_index| -width / 2.0 + shifts.get(row_index).copied().unwrap_or(0.0),
        &mut |index| rots.get(index).copied().unwrap_or(0.0),
    )
}

fn place_justify(tokens: &[Token], widths: &[f64], total: f64) -> Vec<Placed> {
    let rows = wrap_rows(tokens, widths, clamp((total * 1.5).sqrt(), 3.0, 8.0));
    let unit = vec![1.0; tokens.len()];
    let row_widths: Vec<f64> = rows.iter().map(|row| row_width(row, widths, &unit)).collect();
    let target = row_widths.iter().copied().fold(0.0_f64, f64::max);
    let mut sizes = unit.clone();
    for (row_index, row) in rows.iter().enumerate() {
        let size = clamp(target / row_widths.get(row_index).copied().unwrap_or(1.0).max(0.5), 1.0, JUSTIFY_MAX);
        for index in row {
            if let Some(slot) = sizes.get_mut(*index) {
                *slot = size;
            }
        }
    }
    place_rows(
        &rows,
        tokens,
        widths,
        &sizes,
        &mut |width, row_index| {
            if row_index % 2 == 0 { -target / 2.0 } else { target / 2.0 - width }
        },
        &mut |_| 0.0,
    )
}

fn push_word(
    glyphs: &mut Vec<Glyph>,
    words: &mut Vec<WordRect>,
    rng: &mut Rng,
    slots: &[SlotGlyph],
    accent: bool,
    tint: Option<String>,
) {
    if slots.is_empty() {
        return;
    }
    let word = words.len();
    let mut rect = WordRect {
        x0: f64::INFINITY,
        y0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
        t0: f64::INFINITY,
        t1: f64::NEG_INFINITY,
    };
    for slot in slots {
        rect.x0 = rect.x0.min(slot.x - slot.half);
        rect.x1 = rect.x1.max(slot.x + slot.half);
        rect.y0 = rect.y0.min(slot.y - slot.size * 0.55);
        rect.y1 = rect.y1.max(slot.y + slot.size * 0.55);
        rect.t0 = rect.t0.min(slot.t0);
        rect.t1 = rect.t1.max(slot.t1);
        glyphs.push(Glyph {
            char: slot.char.clone(),
            x: slot.x,
            y: slot.y,
            size: slot.size,
            rot: slot.rot,
            t0: slot.t0,
            t1: slot.t1,
            word,
            accent,
            tint: tint.clone(),
            seed: rng.next(),
        });
    }
    words.push(rect);
}

pub fn build_layout(
    tokens: &[Token],
    composition: Composition,
    measure: &mut dyn FnMut(&str) -> f64,
    tints: Option<&[Option<String>]>,
    rng: &mut Rng,
) -> Layout {
    let mut widths: Vec<f64> = Vec::with_capacity(tokens.len());
    for token in tokens {
        widths.push(token_advance(token, &mut *measure));
    }
    let total: f64 = widths.iter().sum();
    let token_tints: Vec<Option<String>> = tokens
        .iter()
        .enumerate()
        .map(
            |(index, token)| {
                if token.space { None } else { tints.and_then(|list| list.get(index)).cloned().flatten() }
            },
        )
        .collect();
    let accents: Vec<bool> = tokens
        .iter()
        .enumerate()
        .map(|(index, token)| !token.space && token_tints.get(index).is_some_and(|tint| tint.is_some()))
        .collect();
    let mut glyphs: Vec<Glyph> = Vec::new();
    let mut words: Vec<WordRect> = Vec::new();

    if composition == Composition::Column {
        let mut cells: Vec<(usize, TokenChar)> = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            if token.space {
                continue;
            }
            for item in &token.chars {
                cells.push((index, item.clone()));
            }
        }
        let columns = 1usize.max(cells.len().div_ceil(COLUMN_MAX));
        let per_column = cells.len().div_ceil(columns);
        let mut grouped: Vec<(usize, Vec<SlotGlyph>)> = Vec::new();
        for (order, (token_index, item)) in cells.into_iter().enumerate() {
            let column = order / per_column.max(1);
            let slot = SlotGlyph {
                char: item.char,
                t0: item.t0,
                t1: item.t1,
                x: -(column as f64) * COLUMN_GAP,
                y: -((order % per_column.max(1)) as f64) * COLUMN_PITCH - column as f64 * 0.5,
                size: 1.0,
                rot: 0.0,
                half: 0.5,
            };
            let position = grouped.iter().position(|(index, _)| *index == token_index);
            if let Some(position) = position
                && let Some((_, list)) = grouped.get_mut(position)
            {
                list.push(slot);
            } else {
                grouped.push((token_index, vec![slot]));
            }
        }
        for (token_index, slots) in grouped {
            push_word(
                &mut glyphs,
                &mut words,
                rng,
                &slots,
                accents.get(token_index).copied().unwrap_or(false),
                token_tints.get(token_index).cloned().flatten(),
            );
        }
    } else {
        let placed = match composition {
            Composition::Block => place_block(tokens, &widths, total),
            Composition::Stair => place_stair(tokens, &widths, total, rng),
            Composition::Hero => place_hero(tokens, &widths, total),
            Composition::Scatter => place_scatter(tokens, &widths, total, rng),
            Composition::Justify => place_justify(tokens, &widths, total),
            Composition::Column => Vec::new(),
        };
        for placed in placed {
            let Some(token) = tokens.get(placed.token_index) else { continue };
            if token.space {
                continue;
            }
            let center_x = placed.x + placed.width / 2.0;
            let cos = placed.rot.cos();
            let sin = placed.rot.sin();
            let mut pen = placed.x;
            let mut slots = Vec::with_capacity(token.chars.len());
            for item in &token.chars {
                let advance = measure(item.char.as_str()) * placed.size;
                let dx = pen + advance / 2.0 - center_x;
                pen += advance;
                slots.push(SlotGlyph {
                    char: item.char.clone(),
                    t0: item.t0,
                    t1: item.t1,
                    x: center_x + dx * cos,
                    y: placed.y + dx * sin,
                    size: placed.size,
                    rot: placed.rot,
                    half: advance / 2.0,
                });
            }
            push_word(
                &mut glyphs,
                &mut words,
                rng,
                &slots,
                accents.get(placed.index).copied().unwrap_or(false),
                token_tints.get(placed.index).cloned().flatten(),
            );
        }
    }

    if words.is_empty() {
        return Layout::empty(composition, Rect::new(-1.0, -0.5, 1.0, 0.5));
    }
    let mut bounds = Rect::new(f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for word in &words {
        bounds.x0 = bounds.x0.min(word.x0);
        bounds.y0 = bounds.y0.min(word.y0);
        bounds.x1 = bounds.x1.max(word.x1);
        bounds.y1 = bounds.y1.max(word.y1);
    }
    let cx = (bounds.x0 + bounds.x1) / 2.0;
    let cy = (bounds.y0 + bounds.y1) / 2.0;
    for glyph in &mut glyphs {
        glyph.x -= cx;
        glyph.y -= cy;
    }
    for word in &mut words {
        word.x0 -= cx;
        word.x1 -= cx;
        word.y0 -= cy;
        word.y1 -= cy;
    }
    Layout {
        composition,
        glyphs,
        words,
        bounds: Rect::new(bounds.x0 - cx, bounds.y0 - cy, bounds.x1 - cx, bounds.y1 - cy),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::styles::metaphor::math::Rng;
    use folia_core::Word;

    fn line(text: &str) -> Line {
        let words: Vec<&str> = text.split_whitespace().collect();
        let step = 3.0 / words.len().max(1) as f64;
        Line {
            text: text.to_owned(),
            start: 0.0,
            end: 3.0,
            words: words
                .into_iter()
                .enumerate()
                .map(|(index, word)| Word {
                    text: word.to_owned(),
                    start: index as f64 * step,
                    end: (index + 1) as f64 * step,
                })
                .collect(),
            ..Line::default()
        }
    }

    fn constant_measure(text: &str) -> f64 {
        if text.chars().all(char::is_whitespace) { 0.35 } else { 1.0 }
    }

    #[test]
    fn layout_keeps_timing_order_and_centres_bounds() {
        let line = line("a wide line of words that will need several rows");
        let tokens = build_tokens(&line);
        let mut measure = |text: &str| constant_measure(text);
        let mut rng = Rng::new("metaphor-layout");
        let layout = build_layout(&tokens, Composition::Scatter, &mut measure, None, &mut rng);
        assert!(layout.words.len() >= 2);
        assert!(!layout.glyphs.is_empty());
        let mut last = 0.0;
        for glyph in &layout.glyphs {
            assert!(glyph.t0 >= last - 1e-9);
            last = glyph.t0;
        }
        let cx = (layout.bounds.x0 + layout.bounds.x1) / 2.0;
        let cy = (layout.bounds.y0 + layout.bounds.y1) / 2.0;
        assert!(cx.abs() < 1e-9 && cy.abs() < 1e-9);
        assert!(layout.bounds.x1 > layout.bounds.x0 && layout.bounds.y1 > layout.bounds.y0);
    }

    #[test]
    fn column_composition_places_columns_right_to_left() {
        let line = line("一二三四五六七八");
        let tokens = build_tokens(&line);
        let mut measure = |text: &str| constant_measure(text);
        let mut rng = Rng::new("metaphor-column");
        let layout = build_layout(&tokens, Composition::Column, &mut measure, None, &mut rng);
        assert_eq!(layout.glyphs.len(), 8);
        let first = &layout.glyphs[0];
        let last = &layout.glyphs[7];
        assert!(first.x > last.x - 1e-9);
    }

    #[test]
    fn keyword_tint_marks_glyph_as_accent() {
        let line = line("hello world");
        let tokens = build_tokens(&line);
        let tints = vec![Some("#ff0000".to_owned()), None];
        let mut measure = |text: &str| constant_measure(text);
        let mut rng = Rng::new("metaphor-tint");
        let layout = build_layout(&tokens, Composition::Block, &mut measure, Some(&tints), &mut rng);
        assert!(layout.glyphs.iter().any(|glyph| glyph.accent && glyph.tint.is_some()));
        assert!(layout.glyphs.iter().any(|glyph| !glyph.accent && glyph.tint.is_none()));
    }
}
