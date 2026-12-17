// The Fume article layout (`fumeArticleLayout.ts`): picks each line's body/hero variant, searches
// the best column count and density scale for the target page height, places blocks deterministically
// and prepares the per-line glyph runs the stage draws.

use std::cmp::Ordering;

use folia_core::Line;
use folia_lyrics::RenderHints;

use super::math::{clamp, js_number, js_round, seeded, split_graphemes};
use super::reveal::{Variant, WordRange, build_word_ranges_from_words};
use super::text::{ShapeFont, TextEngine};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Viewport {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PaperBounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// One laid-out visual line of a block.
#[derive(Clone, Debug)]
pub struct RenderLine {
    pub text: String,
    /// Inclusive global grapheme index of the line inside the block.
    pub start: usize,
    /// Exclusive global grapheme index of the line inside the block.
    pub end: usize,
    pub graphemes: Vec<String>,
    /// Left edge of each grapheme relative to the line's left edge.
    pub glyph_x: Vec<f64>,
    /// Advance of each grapheme in the line.
    pub glyph_advance: Vec<f64>,
    pub left: f64,
    pub top: f64,
    pub width: f64,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub source_line_index: usize,
    pub line: Line,
    pub variant: Variant,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub font_px: f64,
    pub line_height: f64,
    pub graphemes: Vec<String>,
    pub word_ranges: Vec<WordRange>,
    pub word_range_index_by_offset: Vec<i32>,
    pub color_range_index_by_offset: Vec<i32>,
    pub render_lines: Vec<RenderLine>,
}

#[derive(Clone, Debug)]
pub struct Article {
    pub width: f64,
    pub height: f64,
    pub paper_bounds: PaperBounds,
    /// Blocks in placement (shuffled) order, the order the stage draws them.
    pub blocks: Vec<Block>,
    /// For each source line index, its block index when the line has a block.
    pub block_by_source_line: Vec<Option<usize>>,
    /// Block indices sorted by source line index.
    pub chronological: Vec<usize>,
    #[allow(dead_code)]
    pub first_renderable_start_time: f64,
    pub last_chronological_render_end_time: f64,
}

/// Geometry-affecting inputs of the layout.
pub struct LayoutInput<'a> {
    pub theme_name: &'a str,
    pub body_font: ShapeFont,
    pub hero_font: ShapeFont,
    pub lyrics_font_scale: f64,
    pub hero_scale: f64,
}

impl LayoutInput<'_> {
    fn font(&self, variant: Variant) -> ShapeFont {
        match variant {
            Variant::Body => self.body_font,
            Variant::Hero => self.hero_font,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Metrics {
    width: f64,
    height: f64,
    paper_bounds: PaperBounds,
}

struct AttemptResult {
    metrics: Metrics,
    article: Option<Article>,
}

#[derive(Clone)]
struct AttemptOptions {
    paper_width: f64,
    columns: usize,
    gap: f64,
    density_scale: f64,
    seed_key: String,
}

/// `countRenderableGraphemes`: graphemes that are not only whitespace.
pub fn count_renderable_graphemes(text: &str) -> usize {
    split_graphemes(text).iter().filter(|grapheme| !grapheme.trim().is_empty()).count()
}

fn choose_natural_block_variant(line: &Line, index: usize, total: usize) -> Variant {
    let grapheme_count = count_renderable_graphemes(&line.text);
    if grapheme_count == 0 {
        return Variant::Body;
    }
    if line.is_chorus && grapheme_count <= 22 {
        return Variant::Hero;
    }
    let short_enough = (4..=28).contains(&grapheme_count);
    let centered = (index as f64 - total as f64 / 2.0).abs() / total.max(1) as f64;
    let random = seeded(&format!("{}:{}", line.text, index));
    if short_enough && centered < 0.72 && ((index + 1) % 6 == 0 || random > 0.965) {
        Variant::Hero
    } else {
        Variant::Body
    }
}

fn choose_fallback_hero_block_index(entries: &[(usize, &Line)]) -> Option<usize> {
    if entries.is_empty() {
        return None;
    }
    let has_natural_hero = entries.iter().enumerate().any(|(block_index, (_, line))| {
        choose_natural_block_variant(line, block_index, entries.len()) == Variant::Hero
    });
    if has_natural_hero {
        return None;
    }
    let mut best_index: Option<usize> = None;
    let mut best_score = f64::NEG_INFINITY;
    for (block_index, (_, line)) in entries.iter().enumerate() {
        let grapheme_count = count_renderable_graphemes(&line.text);
        if grapheme_count == 0 {
            continue;
        }
        let comfortable = (4..=28).contains(&grapheme_count);
        let acceptable = grapheme_count <= 36;
        if !comfortable && !acceptable {
            continue;
        }
        let centered = (block_index as f64 - entries.len() as f64 / 2.0).abs() / entries.len().max(1) as f64;
        let center_score = 1.0 - centered;
        let length_score = if (6..=22).contains(&grapheme_count) {
            1.0
        } else if grapheme_count <= 28 {
            0.72
        } else {
            0.36
        };
        let chorus_score = if line.is_chorus { 0.28 } else { 0.0 };
        let stable_jitter = seeded(&format!("{}:{}:fallback-hero", line.text, block_index)) * 0.04;
        let score = center_score * 0.62 + length_score * 0.34 + chorus_score + stable_jitter;
        if score > best_score {
            best_score = score;
            best_index = Some(block_index);
        }
    }
    if best_index.is_some() {
        return best_index;
    }
    let mut shortest_index: Option<usize> = None;
    let mut shortest_count = usize::MAX;
    for (block_index, (_, line)) in entries.iter().enumerate() {
        let grapheme_count = count_renderable_graphemes(&line.text);
        if grapheme_count > 0 && grapheme_count < shortest_count {
            shortest_count = grapheme_count;
            shortest_index = Some(block_index);
        }
    }
    shortest_index
}

fn choose_block_variant(line: &Line, index: usize, total: usize, forced_hero_index: Option<usize>) -> Variant {
    if forced_hero_index == Some(index) { Variant::Hero } else { choose_natural_block_variant(line, index, total) }
}

/// `chooseSingleLineFontPx`: binary search for the largest single-line size that still fits.
fn choose_single_line_font_px(
    engine: &mut TextEngine,
    text: &str,
    variant: Variant,
    font: ShapeFont,
    width: f64,
    lyrics_font_scale: f64,
    density_scale: f64,
    hero_scale: f64,
) -> (f64, usize) {
    let hero = variant == Variant::Hero;
    let (base_low, base_high) = if hero { (18.0, 58.0) } else { (10.0, 30.0) };
    let mut low = base_low;
    let mut high = base_high;
    let mut best: Option<f64> = None;
    let multiplier = lyrics_font_scale * density_scale * if hero { hero_scale } else { 1.0 };
    for _ in 0..8 {
        let mid = (low + high) / 2.0;
        let candidate = mid * multiplier;
        if engine.fits_on_one_line(text, font, candidate, width) {
            best = Some(candidate);
            low = mid;
        } else {
            high = mid;
        }
    }
    if let Some(best) = best {
        return (best, 1);
    }
    let fallback = base_low * multiplier;
    let count = engine.line_count(text, font, fallback, width);
    (fallback, count)
}

fn build_rendered_block(
    engine: &mut TextEngine,
    line: &Line,
    line_index: usize,
    variant: Variant,
    font: ShapeFont,
    block_width: f64,
    inner_width: f64,
    font_px: f64,
    line_height: f64,
    block_height: f64,
    x: f64,
    y: f64,
) -> Block {
    let graphemes = split_graphemes(&line.text);
    let prepared = engine.layout_wrapped(&line.text, font, font_px, inner_width);
    let word_ranges = build_word_ranges_from_words(line, &graphemes);
    let mut word_range_index_by_offset = vec![-1_i32; graphemes.len()];
    for (range_index, range) in word_ranges.iter().enumerate() {
        for offset in range.start..range.end.min(graphemes.len()) {
            if let Some(slot) = word_range_index_by_offset.get_mut(offset) {
                *slot = range_index as i32;
            }
        }
    }
    let color_range_index_by_offset = word_range_index_by_offset.clone();
    let hero = variant == Variant::Hero;
    let mut render_lines = Vec::with_capacity(prepared.lines.len());
    for (visual_index, prepared_line) in prepared.lines.iter().enumerate() {
        let start = prepared_line.start.min(graphemes.len());
        let end = prepared_line.end.min(graphemes.len()).max(start);
        let count = end - start;
        let line_width = prepared_line.width;
        let mut glyph_x = prepared_line.glyph_x.clone();
        glyph_x.resize(count, 0.0);
        let mut glyph_advance = prepared_line.glyph_advance.clone();
        glyph_advance.resize(count, 0.0);
        for (local, advance) in glyph_advance.iter_mut().enumerate() {
            let current = glyph_x.get(local).copied().unwrap_or(0.0);
            let next =
                if local + 1 < count { glyph_x.get(local + 1).copied().unwrap_or(line_width) } else { line_width };
            *advance = (next - current).max(0.0);
        }
        let left = if hero { ((block_width - line_width) * 0.08).max(0.0) } else { 0.0 };
        let top = visual_index as f64 * line_height;
        let line_graphemes = graphemes.get(start..end).map(|slice| slice.to_vec()).unwrap_or_default();
        render_lines.push(RenderLine {
            text: prepared_line.text.clone(),
            start,
            end,
            graphemes: line_graphemes,
            glyph_x,
            glyph_advance,
            left,
            top,
            width: line_width,
        });
    }
    Block {
        source_line_index: line_index,
        line: line.clone(),
        variant,
        x,
        y,
        width: block_width,
        height: block_height,
        font_px,
        line_height,
        graphemes,
        word_ranges,
        word_range_index_by_offset,
        color_range_index_by_offset,
        render_lines,
    }
}

fn build_attempt(
    lines: &[Line],
    viewport: Viewport,
    input: &LayoutInput<'_>,
    options: &AttemptOptions,
    engine: &mut TextEngine,
    render_details: bool,
) -> Option<AttemptResult> {
    if viewport.width <= 0.0 || viewport.height <= 0.0 || lines.is_empty() {
        return None;
    }
    let paper_width = options.paper_width;
    let columns = options.columns;
    let gap = options.gap;
    let density_scale = options.density_scale;
    let horizontal_margin = (viewport.width * 0.86).max(280.0);
    let vertical_margin = (viewport.height * 0.82).max(220.0);
    let column_width = (paper_width - gap * (columns as f64 - 1.0)) / columns as f64;

    let mut entries: Vec<(usize, &Line)> =
        lines.iter().enumerate().filter(|(_, line)| !line.text.trim().is_empty()).collect();
    entries.sort_by(|(left_index, left_line), (right_index, right_line)| {
        let left = seeded(&format!("{}:{}:{}", options.seed_key, left_index, left_line.text));
        let right = seeded(&format!("{}:{}:{}", options.seed_key, right_index, right_line.text));
        left.partial_cmp(&right).unwrap_or(Ordering::Equal)
    });

    let forced_hero_index = choose_fallback_hero_block_index(&entries);
    let mut blocks: Vec<Block> = Vec::new();
    let mut column_heights = vec![vertical_margin; columns];
    let mut body_column_tie_cursor = 0usize;
    let mut hero_placement_tie_cursor = 0usize;

    for (block_index, (source_index, line)) in entries.iter().enumerate() {
        let variant = choose_block_variant(line, block_index, entries.len(), forced_hero_index);
        let hero = variant == Variant::Hero;
        let hero_span_columns = if hero { columns.min(if columns <= 1 { 1 } else { 2 }) } else { 1 };
        let hero_span_width = if hero_span_columns > 1 {
            column_width * hero_span_columns as f64 + gap * (hero_span_columns as f64 - 1.0)
        } else {
            paper_width
        };
        let block_width = if hero {
            if hero_span_columns == 1 {
                paper_width
            } else if columns == 2 {
                column_width * 1.5 + gap * 0.5
            } else {
                hero_span_width
            }
        } else {
            column_width
        };
        let inner_width = block_width.max(120.0);
        let font = input.font(variant);
        let (font_px, line_count) = choose_single_line_font_px(
            engine,
            &line.text,
            variant,
            font,
            inner_width,
            input.lyrics_font_scale,
            density_scale,
            input.hero_scale,
        );
        let line_height = js_round(font_px * if hero { 1.02 } else { 1.06 });
        let block_gap = if hero { js_round(line_height * 0.2).max(6.0) } else { js_round(line_height * 0.08).max(2.0) };
        let block_height = line_count as f64 * line_height;

        let x: f64;
        let y: f64;
        if hero {
            if hero_span_columns == 1 {
                y = column_heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                x = horizontal_margin;
                if let Some(first) = column_heights.first_mut() {
                    *first = y + block_height + block_gap;
                }
            } else {
                let mut best_height = f64::INFINITY;
                let mut candidate_starts: Vec<usize> = Vec::new();
                for start_column in 0..=(columns - hero_span_columns) {
                    let mut covered_height = 0.0_f64;
                    for column_index in start_column..start_column + hero_span_columns {
                        covered_height = covered_height.max(column_heights.get(column_index).copied().unwrap_or(0.0));
                    }
                    if covered_height < best_height {
                        best_height = covered_height;
                        candidate_starts = vec![start_column];
                    } else if covered_height == best_height {
                        candidate_starts.push(start_column);
                    }
                }
                let target_start = if candidate_starts.is_empty() {
                    0
                } else {
                    candidate_starts[hero_placement_tie_cursor % candidate_starts.len()]
                };
                hero_placement_tie_cursor += 1;
                y = best_height;
                x = horizontal_margin
                    + target_start as f64 * (column_width + gap)
                    + ((hero_span_width - block_width) * 0.5).max(0.0);
                for column_index in target_start..target_start + hero_span_columns {
                    if let Some(height) = column_heights.get_mut(column_index) {
                        *height = y + block_height + block_gap;
                    }
                }
            }
        } else {
            let mut min_height = column_heights.first().copied().unwrap_or(0.0);
            let mut candidate_columns = vec![0usize];
            for column_index in 1..columns {
                let height = column_heights.get(column_index).copied().unwrap_or(0.0);
                if height < min_height {
                    min_height = height;
                    candidate_columns.clear();
                    candidate_columns.push(column_index);
                } else if height == min_height {
                    candidate_columns.push(column_index);
                }
            }
            let target_column = if candidate_columns.is_empty() {
                0
            } else {
                candidate_columns[body_column_tie_cursor % candidate_columns.len()]
            };
            body_column_tie_cursor += 1;
            x = horizontal_margin + target_column as f64 * (column_width + gap);
            y = column_heights.get(target_column).copied().unwrap_or(0.0);
            if let Some(height) = column_heights.get_mut(target_column) {
                *height = y + block_height + block_gap;
            }
        }

        if render_details {
            blocks.push(build_rendered_block(
                engine,
                line,
                *source_index,
                variant,
                font,
                block_width,
                inner_width,
                font_px,
                line_height,
                block_height,
                x,
                y,
            ));
        }
    }

    let tallest_column = column_heights.iter().copied().fold(0.0_f64, f64::max);
    let article_height = tallest_column + vertical_margin;
    let metrics = Metrics {
        width: paper_width + horizontal_margin * 2.0,
        height: article_height,
        paper_bounds: PaperBounds {
            left: horizontal_margin,
            top: vertical_margin,
            right: horizontal_margin + paper_width,
            bottom: (article_height - vertical_margin).max(vertical_margin),
        },
    };
    if !render_details {
        return Some(AttemptResult { metrics, article: None });
    }

    let mut chronological: Vec<usize> = (0..blocks.len()).collect();
    chronological.sort_by_key(|index| blocks.get(*index).map_or(usize::MAX, |block| block.source_line_index));
    let mut block_by_source_line = vec![None; lines.len()];
    for &block_index in &chronological {
        if let Some(block) = blocks.get(block_index)
            && let Some(slot) = block_by_source_line.get_mut(block.source_line_index)
        {
            *slot = Some(block_index);
        }
    }
    let first_renderable_start_time =
        chronological.first().and_then(|&index| blocks.get(index)).map_or(f64::INFINITY, |block| block.line.start);
    let last_chronological_render_end_time = chronological
        .last()
        .and_then(|&index| blocks.get(index))
        .map_or(f64::NEG_INFINITY, |block| RenderHints::of(&block.line).render_end);
    let article = Article {
        width: metrics.width,
        height: metrics.height,
        paper_bounds: metrics.paper_bounds,
        blocks,
        block_by_source_line,
        chronological,
        first_renderable_start_time,
        last_chronological_render_end_time,
    };
    Some(AttemptResult { metrics, article: Some(article) })
}

/// `buildArticleLayout`: tries every column count and density scale and keeps the article that
/// lands closest to the target height.
pub fn build_article_layout(
    lines: &[Line],
    viewport: Viewport,
    input: &LayoutInput<'_>,
    engine: &mut TextEngine,
) -> Option<Article> {
    if viewport.width <= 0.0 || viewport.height <= 0.0 || lines.is_empty() {
        return None;
    }
    let paper_width = clamp((viewport.width * 1.95).max(viewport.width + 520.0), 920.0, 2400.0);
    let viewport_height = viewport.height.max(240.0);
    let max_columns: usize = if paper_width >= 1120.0 {
        4
    } else if paper_width >= 760.0 {
        3
    } else if paper_width >= 500.0 {
        2
    } else {
        1
    };
    let target_height = viewport_height * 2.45;
    let layout_seed_key = input.theme_name;
    let mut best_options: Option<AttemptOptions> = None;
    let mut best_score = f64::INFINITY;

    for columns in (1..=max_columns).rev() {
        let mut low = 0.82;
        let mut high = 1.42;
        let gap_ratio = if columns >= 4 {
            0.0065
        } else if columns == 3 {
            0.0085
        } else {
            0.0115
        };
        let gap = clamp(js_round(paper_width * gap_ratio), 6.0, 14.0);
        let seed_key = format!("{}:{}:{}", layout_seed_key, columns, js_number(paper_width));
        for _ in 0..8 {
            let density_scale = (low + high) / 2.0;
            let options = AttemptOptions { paper_width, columns, gap, density_scale, seed_key: seed_key.clone() };
            let Some(result) = build_attempt(lines, viewport, input, &options, engine, false) else {
                continue;
            };
            let layout_height = result.metrics.height;
            let coverage_penalty = (layout_height - target_height).abs();
            let overflow_penalty =
                if layout_height < target_height { 0.0 } else { (layout_height - target_height) * 0.14 };
            let score = coverage_penalty + overflow_penalty;
            if score < best_score {
                best_score = score;
                best_options = Some(options);
            }
            if layout_height < target_height {
                low = density_scale;
            } else {
                high = density_scale;
            }
        }
    }

    let options = best_options?;
    let result = build_attempt(lines, viewport, input, &options, engine, true)?;
    result.article
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Typography;
    use crate::styles::fume::text::resolve_fonts;
    use folia_core::Word;

    fn line(text: &str, start: f64, end: f64, chorus: bool) -> Line {
        Line {
            words: text
                .split_whitespace()
                .enumerate()
                .map(|(index, word)| {
                    let share = (end - start) / text.split_whitespace().count().max(1) as f64;
                    Word {
                        text: word.to_owned(),
                        start: start + index as f64 * share,
                        end: start + (index + 1) as f64 * share,
                    }
                })
                .collect(),
            start,
            end,
            text: text.to_owned(),
            is_chorus: chorus,
            ..Line::default()
        }
    }

    fn input(line_count: usize) -> (Vec<Line>, LayoutInput<'static>, TextEngine) {
        let fonts = resolve_fonts(Typography::default());
        let lines = vec![line("alpha beta gamma", 0.0, 3.0, false); line_count];
        let input = LayoutInput {
            theme_name: "Midnight Default",
            body_font: fonts.shape(Variant::Body),
            hero_font: fonts.shape(Variant::Hero),
            lyrics_font_scale: 1.0,
            hero_scale: 1.0,
        };
        (lines, input, TextEngine::new())
    }

    #[test]
    fn one_short_line_becomes_a_single_hero_block() {
        let (lines, input, mut engine) = input(1);
        let viewport = Viewport { width: 1280.0, height: 720.0 };
        let article = build_article_layout(&lines, viewport, &input, &mut engine);
        assert!(article.is_some());
        let Some(article) = article else { return };
        assert_eq!(article.blocks.len(), 1);
        let block = &article.blocks[0];
        assert_eq!(block.variant, Variant::Hero);
        assert_eq!(block.source_line_index, 0);
        assert_eq!(block.word_ranges.len(), 3);
        assert_eq!(block.graphemes.len(), 16);
        assert_eq!(block.render_lines.len(), 1);
        assert_eq!(block.render_lines[0].text, "alpha beta gamma");
        assert_eq!((block.render_lines[0].start, block.render_lines[0].end), (0, 16));
        assert_eq!(article.chronological, vec![0]);
        assert_eq!(article.block_by_source_line, vec![Some(0)]);
        assert!((article.width - (2400.0 + 2.0 * 1280.0 * 0.86)).abs() < 1e-9);
        assert!((article.paper_bounds.left - 1280.0 * 0.86).abs() < 1e-9);
        assert_eq!(block.height, block.line_height);
        assert!(block.font_px > 0.0);
        assert!(block.width > 0.0 && block.width <= article.paper_bounds.right - article.paper_bounds.left);
    }

    #[test]
    fn empty_lines_are_filtered_and_short_lines_without_a_natural_hero_pick_one() {
        let (mut lines, input, mut engine) = input(3);
        lines.push(line("   ", 3.0, 4.0, false));
        let viewport = Viewport { width: 1280.0, height: 720.0 };
        let article = build_article_layout(&lines, viewport, &input, &mut engine);
        assert!(article.is_some());
        let Some(article) = article else { return };
        assert_eq!(article.blocks.len(), 3);
        assert_eq!(article.block_by_source_line.len(), 4);
        assert_eq!(article.block_by_source_line[3], None);
        let heroes = article.blocks.iter().filter(|block| block.variant == Variant::Hero).count();
        assert!(heroes >= 1, "short lines always produce at least the fallback hero");
        let chronological: Vec<usize> =
            article.chronological.iter().map(|&index| article.blocks[index].source_line_index).collect();
        assert_eq!(chronological, vec![0, 1, 2]);
    }

    #[test]
    fn long_lines_keep_a_hero_and_a_wrapping_body_block() {
        let long =
            "this is a very long lyric line that has no comfortable hero length at all because it keeps going on "
                .repeat(3);
        let longest =
            format!("{long} and this second half keeps the body block wrapping over more than one line easily");
        let fonts = resolve_fonts(Typography::default());
        let lines = vec![line(&long, 0.0, 4.0, false), line(&longest, 4.0, 8.0, false)];
        let input = LayoutInput {
            theme_name: "Midnight Default",
            body_font: fonts.shape(Variant::Body),
            hero_font: fonts.shape(Variant::Hero),
            lyrics_font_scale: 1.0,
            hero_scale: 1.0,
        };
        let mut engine = TextEngine::new();
        let viewport = Viewport { width: 1280.0, height: 720.0 };
        let article = build_article_layout(&lines, viewport, &input, &mut engine);
        assert!(article.is_some());
        let Some(article) = article else { return };
        assert_eq!(article.blocks.len(), 2);
        let heroes = article.blocks.iter().filter(|block| block.variant == Variant::Hero).count();
        let bodies = article.blocks.iter().filter(|block| block.variant == Variant::Body).count();
        assert_eq!(heroes, 1);
        assert_eq!(bodies, 1);
        let body = article.blocks.iter().find(|block| block.variant == Variant::Body).unwrap_or(&article.blocks[0]);
        assert!(
            body.render_lines.len() > 1,
            "the long body block wraps: variant={:?} font={} width={} height={} lines={} chars={}",
            body.variant,
            body.font_px,
            body.width,
            body.height,
            body.render_lines.len(),
            body.line.text.chars().count()
        );
        assert_eq!(body.line.text, longest);
    }

    #[test]
    fn layout_is_deterministic() {
        let (lines, input, mut engine) = input(2);
        let viewport = Viewport { width: 1280.0, height: 720.0 };
        let first = build_article_layout(&lines, viewport, &input, &mut engine);
        let second = build_article_layout(&lines, viewport, &input, &mut engine);
        assert!(first.is_some() && second.is_some());
        let (Some(first), Some(second)) = (first, second) else { return };
        assert_eq!(first.blocks.len(), second.blocks.len());
        for (left, right) in first.blocks.iter().zip(&second.blocks) {
            assert_eq!(left.variant, right.variant);
            assert_eq!(left.x.to_bits(), right.x.to_bits());
            assert_eq!(left.y.to_bits(), right.y.to_bits());
            assert_eq!(left.font_px.to_bits(), right.font_px.to_bits());
            assert_eq!(left.line_height.to_bits(), right.line_height.to_bits());
        }
        assert_eq!(first.height.to_bits(), second.height.to_bits());
    }

    #[test]
    fn zero_size_viewport_or_no_lines_has_no_article() {
        let (lines, input, mut engine) = input(1);
        let empty_viewport = Viewport { width: 0.0, height: 720.0 };
        assert!(build_article_layout(&lines, empty_viewport, &input, &mut engine).is_none());
        let viewport = Viewport { width: 1280.0, height: 720.0 };
        assert!(build_article_layout(&[], viewport, &input, &mut engine).is_none());
    }

    #[test]
    fn letter_and_chorus_variants_follow_the_original_rules() {
        let chorus = line("hi", 0.0, 1.0, true);
        assert_eq!(choose_natural_block_variant(&chorus, 0, 1), Variant::Hero);
        let short = line("hi", 0.0, 1.0, false);
        assert_eq!(choose_natural_block_variant(&short, 0, 1), Variant::Body);
        assert_eq!(choose_block_variant(&short, 0, 1, Some(0)), Variant::Hero);
        assert_eq!(count_renderable_graphemes("  a  "), 1);
        assert_eq!(count_renderable_graphemes("   "), 0);
    }
}
