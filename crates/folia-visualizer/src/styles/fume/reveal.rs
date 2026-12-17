// Lyric timing and text styles of upstream Fume (`fumeReveal.ts`, `fumeTextStyle.ts`,
// `fumeBlockFrame.ts`): word ranges, printed glyph counts, passed style and fade, and the
// per-block frame timing decisions.

use folia_core::{AnimationIntensity, Line, Rgb, Theme, Word};
use folia_lyrics::{RenderHints, is_js_space};

use super::layout::Block;
use super::math::{clamp, ease_in_cubic, split_graphemes};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Body,
    Hero,
}

#[derive(Clone, Debug)]
pub struct WordRange {
    #[allow(dead_code)]
    pub word_index: usize,
    pub word: Word,
    pub start: usize,
    pub end: usize,
    #[allow(dead_code)]
    pub color_start: usize,
    #[allow(dead_code)]
    pub color_end: usize,
}

/// `buildWordRangesFromWords`: maps the line's timed words onto the grapheme stream, attaching
/// the whitespace that follows each word to that word's range.
pub fn build_word_ranges_from_words(line: &Line, graphemes: &[String]) -> Vec<WordRange> {
    if line.words.is_empty() || graphemes.is_empty() {
        return Vec::new();
    }
    let ranged_words: Vec<&Word> = line.words.iter().filter(|word| !split_graphemes(&word.text).is_empty()).collect();
    if ranged_words.is_empty() {
        return Vec::new();
    }
    let mut ranges = Vec::with_capacity(ranged_words.len());
    let mut cursor = 0usize;
    for (word_index, word) in ranged_words.into_iter().enumerate() {
        let word_len = split_graphemes(&word.text).len();
        let start = cursor.min(graphemes.len());
        let mut end = (start + word_len).min(graphemes.len());
        while end < graphemes.len() && graphemes[end].chars().any(is_js_space) {
            end += 1;
        }
        ranges.push(WordRange { word_index, word: word.clone(), start, end, color_start: start, color_end: end });
        cursor = end;
    }
    ranges
}

fn resolve_word_reveal_progress(range: &WordRange, time: f64) -> f64 {
    if range.word.end <= range.word.start {
        return if time >= range.word.end { 1.0 } else { 0.0 };
    }
    let duration = (range.word.end - range.word.start).max(0.08);
    clamp((time - range.word.start) / duration, 0.0, 1.0)
}

fn resolve_printed_glyphs_in_range(range: &WordRange, time: f64) -> usize {
    let length = range.end.saturating_sub(range.start);
    if length == 0 {
        return 0;
    }
    if time < range.word.start {
        return 0;
    }
    // This application's words carry no per-syllable timing, so the original's timed-glyph branch
    // never runs here and the reveal is the even word reveal.
    let progress = resolve_word_reveal_progress(range, time);
    if progress >= 1.0 {
        return length;
    }
    let floor = if progress > 0.0 { 1.0 } else { 0.0 };
    clamp((progress * length as f64 + 0.2).floor(), floor, length as f64) as usize
}

/// `resolveLinePassCutoffTime`.
pub fn resolve_line_pass_cutoff_time(line: &Line, next_line_start_time: Option<f64>) -> f64 {
    let render_end_time = RenderHints::of(line).render_end;
    match next_line_start_time {
        Some(next) if next.is_finite() => render_end_time.min(next),
        _ => render_end_time,
    }
}

/// `resolveVisualProgressWithCutoff`.
pub fn resolve_visual_progress_with_cutoff(started_at: f64, duration: f64, current_time: f64, cutoff_time: f64) -> f64 {
    let nominal_end = started_at + duration.max(0.001);
    let effective_end = (started_at + 0.001).max(nominal_end.min(cutoff_time));
    clamp((current_time - started_at) / (effective_end - started_at).max(0.001), 0.0, 1.0)
}

/// `resolvePrintedGraphemeCount`.
pub fn resolve_printed_grapheme_count(
    line: &Line,
    word_ranges: &[WordRange],
    grapheme_count: usize,
    time: f64,
) -> usize {
    if grapheme_count == 0 {
        return 0;
    }
    if time < line.start {
        return 0;
    }
    if time >= line.end {
        return grapheme_count;
    }
    if word_ranges.is_empty() {
        let duration = (line.end - line.start).max(0.12);
        let progress = clamp((time - line.start) / duration, 0.0, 1.0);
        let extra = if progress > 0.0 { 1.0 } else { 0.0 };
        return clamp((progress * grapheme_count as f64 + extra).floor(), 0.0, grapheme_count as f64) as usize;
    }
    let mut printed = 0usize;
    for range in word_ranges {
        let partial = resolve_printed_glyphs_in_range(range, time);
        printed = range.start + partial;
        if partial < range.end.saturating_sub(range.start) {
            return printed.min(grapheme_count);
        }
    }
    printed.min(grapheme_count)
}

/// `resolvePrintedGraphemeProgress`.
pub fn resolve_printed_grapheme_progress(
    line: &Line,
    word_ranges: &[WordRange],
    grapheme_count: usize,
    time: f64,
) -> f64 {
    if grapheme_count == 0 {
        return 0.0;
    }
    if time < line.start {
        return 0.0;
    }
    if time >= line.end {
        return grapheme_count as f64;
    }
    if word_ranges.is_empty() {
        let duration = (line.end - line.start).max(0.12);
        let progress = clamp((time - line.start) / duration, 0.0, 1.0);
        return clamp(progress * grapheme_count as f64, 0.0, grapheme_count as f64);
    }
    let mut printed = 0.0_f64;
    for range in word_ranges {
        if time < range.word.start {
            return clamp(printed, 0.0, grapheme_count as f64);
        }
        let progress = resolve_word_reveal_progress(range, time);
        let length = range.end.saturating_sub(range.start) as f64;
        printed = range.start as f64 + progress * length;
        if progress < 1.0 {
            return clamp(printed, 0.0, grapheme_count as f64);
        }
    }
    clamp(printed, 0.0, grapheme_count as f64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldStyle {
    Standard,
    Dimmed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassedStyle {
    pub opacity: f64,
    pub glow_multiplier: f64,
    pub shadow_alpha_base: f64,
    pub shadow_alpha_trail: f64,
}

/// `resolvePassedTextStyle`.
pub fn resolve_passed_text_style(variant: Variant, text_hold_style: HoldStyle) -> PassedStyle {
    if text_hold_style == HoldStyle::Dimmed {
        PassedStyle {
            opacity: if variant == Variant::Hero { 0.11 } else { 0.075 },
            glow_multiplier: 0.0,
            shadow_alpha_base: 0.0,
            shadow_alpha_trail: 0.0,
        }
    } else {
        PassedStyle {
            opacity: if variant == Variant::Hero { 0.74 } else { 0.58 },
            glow_multiplier: 1.0,
            shadow_alpha_base: 0.1,
            shadow_alpha_trail: 0.16,
        }
    }
}

/// `resolvePassedDimAmount`.
pub fn resolve_passed_dim_amount(current_time: f64, passed_at: f64, fade_duration: f64) -> f64 {
    if !current_time.is_finite() || !passed_at.is_finite() || !fade_duration.is_finite() || fade_duration <= 0.0 {
        return 1.0;
    }
    let passed_age = (current_time - passed_at).max(0.0);
    ease_in_cubic(clamp(passed_age / fade_duration, 0.0, 1.0))
}

/// `resolveFumePassedFadeDuration`: how long a dimmed passed line takes to fade to its dim look.
pub fn resolve_fume_passed_fade_duration(lines: &[Line], text_hold_ratio: f64) -> f64 {
    if text_hold_ratio >= 1.0 {
        return f64::INFINITY;
    }
    let mut timed_lines: Vec<(f64, f64)> = lines
        .iter()
        .map(|line| (line.start, RenderHints::of(line).render_end))
        .filter(|(start, end)| start.is_finite() && end.is_finite() && *end >= *start)
        .collect();
    timed_lines.sort_by(|left, right| left.0.partial_cmp(&right.0).unwrap_or(std::cmp::Ordering::Equal));
    if timed_lines.len() <= 1 {
        return clamp(8.0 * text_hold_ratio, 2.4, 130.0);
    }
    let first = timed_lines[0];
    let last = timed_lines[timed_lines.len() - 1];
    let total_duration = (last.1 - first.0).max(0.0);
    clamp(total_duration * text_hold_ratio, 2.4, 130.0)
}

fn cjk_word_color(text: &str) -> bool {
    text.chars().any(|c| {
        ('\u{4e00}'..='\u{9fa5}').contains(&c)
            || ('\u{3040}'..='\u{30ff}').contains(&c)
            || ('\u{ac00}'..='\u{d7af}').contains(&c)
    })
}

fn normalize_word_color_token(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').flat_map(char::to_lowercase).collect()
}

/// `resolveWordColor(wordText, theme.wordColors, theme.accentColor, { cjkMatchMode: 'bidirectional-contains' })`.
pub fn resolve_active_color(word_text: &str, theme: &Theme) -> Rgb {
    if theme.word_colors.is_empty() {
        return theme.accent;
    }
    let clean_current = word_text.trim();
    if clean_current.is_empty() {
        return theme.accent;
    }
    let current_is_cjk = cjk_word_color(clean_current);
    for entry in &theme.word_colors {
        let target = entry.word.trim();
        if target.is_empty() {
            continue;
        }
        let matched = if current_is_cjk {
            target.contains(clean_current) || clean_current.contains(target)
        } else {
            let normalized_current = normalize_word_color_token(clean_current);
            !normalized_current.is_empty()
                && target
                    .split_whitespace()
                    .map(normalize_word_color_token)
                    .any(|word| !word.is_empty() && word == normalized_current)
        };
        if matched {
            return folia_core::parse_color(&entry.color).unwrap_or(theme.accent);
        }
    }
    theme.accent
}

/// `resolveFumeGlowBases`: how strongly active glyphs glow and how much glow passed text keeps.
pub fn resolve_fume_glow_bases(animation_intensity: AnimationIntensity, glow_intensity: f64) -> (f64, f64) {
    let active = match animation_intensity {
        AnimationIntensity::Chaotic => 1.15,
        AnimationIntensity::Calm => 0.72,
        AnimationIntensity::Normal => 0.92,
    };
    let passed = match animation_intensity {
        AnimationIntensity::Chaotic => 0.95,
        AnimationIntensity::Calm => 0.35,
        AnimationIntensity::Normal => 0.62,
    };
    (active * glow_intensity, passed * glow_intensity)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaticState {
    Waiting,
    Passed,
}

#[derive(Clone, Copy, Debug)]
pub struct BlockTiming {
    pub waiting_opacity: f64,
    pub active_opacity: f64,
    pub effective_text_hold_style: HoldStyle,
    pub passed_style: PassedStyle,
    pub transition_passed_style: PassedStyle,
    pub baseline_offset: f64,
    pub line_end_time: f64,
    pub line_pass_cutoff_time: f64,
    pub has_reveal_completed: bool,
    pub has_pass_cutoff_reached: bool,
    pub line_duration: f64,
    pub color_trail_duration: f64,
    pub static_state: Option<StaticState>,
}

/// `resolveFumeBlockTiming`.
pub fn resolve_block_timing(
    block: &Block,
    time: f64,
    next_line_start_time: Option<f64>,
    text_hold_ratio: f64,
) -> BlockTiming {
    let hero = block.variant == Variant::Hero;
    let waiting_opacity = if hero { 0.06 } else { 0.035 };
    let active_opacity = if hero { 0.985 } else { 0.92 };
    let effective_text_hold_style = if text_hold_ratio >= 1.0 { HoldStyle::Standard } else { HoldStyle::Dimmed };
    let passed_style = resolve_passed_text_style(block.variant, effective_text_hold_style);
    let transition_passed_style = resolve_passed_text_style(block.variant, HoldStyle::Standard);
    let baseline_offset = block.line_height * if super::math::is_cjk(&block.line.text) { 0.52 } else { 0.5 };
    let line_end_time = RenderHints::of(&block.line).render_end;
    let line_pass_cutoff_time = resolve_line_pass_cutoff_time(&block.line, next_line_start_time);
    let has_reveal_completed = time >= block.line.end;
    let has_pass_cutoff_reached = time >= line_pass_cutoff_time;
    let line_duration = (line_end_time - block.line.start).max(0.18);
    let color_trail_duration = clamp(line_duration * if hero { 0.42 } else { 0.52 }, 0.45, 1.45);
    let static_state = if time < block.line.start {
        Some(StaticState::Waiting)
    } else if time >= line_end_time + color_trail_duration {
        Some(StaticState::Passed)
    } else {
        None
    };
    BlockTiming {
        waiting_opacity,
        active_opacity,
        effective_text_hold_style,
        passed_style,
        transition_passed_style,
        baseline_offset,
        line_end_time,
        line_pass_cutoff_time,
        has_reveal_completed,
        has_pass_cutoff_reached,
        line_duration,
        color_trail_duration,
        static_state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use folia_core::WordColor;

    fn line(text: &str, start: f64, end: f64, words: &[(&str, f64, f64)]) -> Line {
        Line {
            words: words
                .iter()
                .map(|(text, start, end)| Word { text: (*text).to_owned(), start: *start, end: *end })
                .collect(),
            start,
            end,
            text: text.to_owned(),
            ..Line::default()
        }
    }

    #[test]
    fn word_ranges_cover_words_and_following_whitespace() {
        let text = "alpha beta gamma";
        let graphemes = split_graphemes(text);
        let line = line(text, 0.0, 3.0, &[("alpha", 0.0, 1.0), ("beta", 1.0, 2.0), ("gamma", 2.0, 3.0)]);
        let ranges = build_word_ranges_from_words(&line, &graphemes);
        assert_eq!(ranges.len(), 3);
        assert_eq!((ranges[0].start, ranges[0].end), (0, 6));
        assert_eq!((ranges[1].start, ranges[1].end), (6, 11));
        assert_eq!((ranges[2].start, ranges[2].end), (11, 16));
        assert_eq!(ranges[2].color_start, ranges[2].start);
        assert!(build_word_ranges_from_words(&line, &[]).is_empty());
    }

    #[test]
    fn printed_graphemes_follow_the_word_timing() {
        let text = "alpha beta";
        let graphemes = split_graphemes(text);
        let line = line(text, 0.0, 2.0, &[("alpha", 0.0, 1.0), ("beta", 1.0, 2.0)]);
        let ranges = build_word_ranges_from_words(&line, &graphemes);
        assert_eq!(resolve_printed_grapheme_count(&line, &ranges, graphemes.len(), -0.5), 0);
        assert_eq!(resolve_printed_grapheme_count(&line, &ranges, graphemes.len(), 0.5), 3);
        assert_eq!(resolve_printed_grapheme_count(&line, &ranges, graphemes.len(), 1.0), 6);
        assert_eq!(resolve_printed_grapheme_count(&line, &ranges, graphemes.len(), 1.5), 8);
        assert_eq!(resolve_printed_grapheme_count(&line, &ranges, graphemes.len(), 2.0), 10);
        let progress = resolve_printed_grapheme_progress(&line, &ranges, graphemes.len(), 0.5);
        assert!((progress - 3.0).abs() < 1e-9, "progress was {progress}");
        assert_eq!(resolve_printed_grapheme_progress(&line, &[], 0, 0.5), 0.0);
    }

    #[test]
    fn printed_graphemes_fall_back_to_even_progress_without_words() {
        let line = line("hello world", 1.0, 2.0, &[]);
        let graphemes = split_graphemes("hello world");
        assert_eq!(resolve_printed_grapheme_count(&line, &[], graphemes.len(), 1.0), 0);
        assert_eq!(resolve_printed_grapheme_count(&line, &[], graphemes.len(), 1.5), 6);
        assert_eq!(resolve_printed_grapheme_count(&line, &[], graphemes.len(), 2.0), 11);
        assert!((resolve_printed_grapheme_progress(&line, &[], graphemes.len(), 1.5) - 5.5).abs() < 1e-9);
    }

    #[test]
    fn pass_cutoff_is_the_earlier_of_render_end_and_next_start() {
        let line = line("alpha", 0.0, 2.0, &[]);
        let render_end = RenderHints::of(&line).render_end;
        assert_eq!(resolve_line_pass_cutoff_time(&line, None), render_end);
        assert_eq!(resolve_line_pass_cutoff_time(&line, Some(1.25)), 1.25);
        assert_eq!(resolve_line_pass_cutoff_time(&line, Some(100.0)), render_end);
        assert_eq!(resolve_line_pass_cutoff_time(&line, Some(f64::INFINITY)), render_end);
    }

    #[test]
    fn visual_progress_with_cutoff_never_passes_the_cutoff() {
        assert_eq!(resolve_visual_progress_with_cutoff(0.0, 1.0, 0.5, 0.25), 1.0);
        assert_eq!(resolve_visual_progress_with_cutoff(0.0, 1.0, 0.25, 0.25), 1.0);
        assert_eq!(resolve_visual_progress_with_cutoff(0.0, 1.0, -1.0, 0.25), 0.0);
        assert!((resolve_visual_progress_with_cutoff(0.0, 1.0, 0.125, 0.25) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn passed_fade_duration_follows_text_hold_ratio() {
        assert!(resolve_fume_passed_fade_duration(&[], 1.0).is_infinite());
        let lines = vec![line("a", 0.0, 10.0, &[]), line("b", 10.0, 40.0, &[])];
        let duration = resolve_fume_passed_fade_duration(&lines, 0.5);
        assert!((2.4..=130.0).contains(&duration));
        assert_eq!(resolve_fume_passed_fade_duration(&[], 0.5), 4.0);
        assert_eq!(resolve_fume_passed_fade_duration(&lines, 0.0), 2.4);
    }

    #[test]
    fn passed_dim_amount_eases_in_and_handles_infinite_fades() {
        assert_eq!(resolve_passed_dim_amount(5.0, 0.0, f64::INFINITY), 1.0);
        assert_eq!(resolve_passed_dim_amount(0.0, 0.0, 10.0), 0.0);
        assert_eq!(resolve_passed_dim_amount(10.0, 0.0, 10.0), 1.0);
        assert_eq!(resolve_passed_dim_amount(20.0, 10.0, 10.0), 1.0);
    }

    #[test]
    fn passed_styles_match_the_original_holds() {
        let standard = resolve_passed_text_style(Variant::Hero, HoldStyle::Standard);
        assert_eq!(standard.opacity, 0.74);
        assert_eq!(standard.glow_multiplier, 1.0);
        let dimmed = resolve_passed_text_style(Variant::Body, HoldStyle::Dimmed);
        assert_eq!(dimmed.opacity, 0.075);
        assert_eq!(dimmed.glow_multiplier, 0.0);
    }

    #[test]
    fn block_timing_marks_waiting_live_and_passed_states() {
        let block = Block {
            source_line_index: 0,
            line: line("alpha", 0.0, 1.0, &[]),
            variant: Variant::Body,
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 20.0,
            font_px: 20.0,
            line_height: 20.0,
            graphemes: split_graphemes("alpha"),
            word_ranges: Vec::new(),
            word_range_index_by_offset: Vec::new(),
            color_range_index_by_offset: Vec::new(),
            render_lines: Vec::new(),
        };
        let waiting = resolve_block_timing(&block, -0.5, None, 1.0);
        assert_eq!(waiting.static_state, Some(StaticState::Waiting));
        let live = resolve_block_timing(&block, 1.2, None, 1.0);
        assert_eq!(live.static_state, None);
        assert!(live.has_reveal_completed);
        assert_eq!(live.effective_text_hold_style, HoldStyle::Standard);
        let passed = resolve_block_timing(&block, 100.0, None, 0.5);
        assert_eq!(passed.static_state, Some(StaticState::Passed));
        assert_eq!(passed.effective_text_hold_style, HoldStyle::Dimmed);
        assert!((passed.baseline_offset - 10.0).abs() < 1e-9);
    }

    #[test]
    fn active_color_uses_bidirectional_cjk_matching_and_whole_english_words() {
        let theme = Theme {
            word_colors: vec![
                WordColor { word: "光".to_owned(), color: "#ff0000".to_owned() },
                WordColor { word: "hello".to_owned(), color: "#00ff00".to_owned() },
            ],
            ..Theme::MIDNIGHT
        };
        assert_eq!(resolve_active_color("星光", &theme), Rgb::hex(0xff0000));
        assert_eq!(resolve_active_color("hello", &theme), Rgb::hex(0x00ff00));
        assert_eq!(resolve_active_color("HELLO!", &theme), Rgb::hex(0x00ff00));
        assert_eq!(resolve_active_color("shell", &theme), theme.accent);
        assert_eq!(resolve_active_color("", &theme), theme.accent);
        assert_eq!(resolve_active_color("hello", &Theme::MIDNIGHT), Theme::MIDNIGHT.accent);
    }

    #[test]
    fn glow_bases_follow_animation_intensity() {
        let (active, passed) = resolve_fume_glow_bases(AnimationIntensity::Normal, 1.0);
        assert!((active - 0.92).abs() < 1e-12);
        assert!((passed - 0.62).abs() < 1e-12);
        let (active, passed) = resolve_fume_glow_bases(AnimationIntensity::Chaotic, 2.0);
        assert!((active - 2.3).abs() < 1e-12);
        assert!((passed - 1.9).abs() < 1e-12);
    }
}
