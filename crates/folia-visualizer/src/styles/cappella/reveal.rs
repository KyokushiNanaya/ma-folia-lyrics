// Cappella's per-character bubble reveal plan, ported from upstream `cappellaReveal.ts`.

use folia_core::{Line, Word};

use super::message::{CAPPELLA_WIDTH_LOOKAHEAD_SECONDS, DEFAULT_CHAR_FADE_MS, MIN_CHAR_FADE_MS};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleSize {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug)]
pub struct PreparedBubbleMetrics {
    pub characters: Vec<String>,
    pub sizes: Vec<BubbleSize>,
    pub reveal_times: Vec<f64>,
    pub bubble_target_times: Vec<f64>,
    pub fade_durations_ms: Vec<f64>,
    pub timestamp_ready_time: f64,
}

#[derive(Clone, Copy, Debug)]
struct GraphemeTiming {
    start_time: f64,
    end_time: f64,
}

pub fn split_characters(text: &str) -> Vec<String> {
    folia_lyrics::graphemes(text).into_iter().filter_map(|range| text.get(range).map(str::to_owned)).collect()
}

fn even_timings(text: &str, start: f64, end: f64) -> Vec<GraphemeTiming> {
    let characters = split_characters(text);
    if characters.is_empty() {
        return Vec::new();
    }
    let count = characters.len() as f64;
    let duration = (end - start).max(0.0);
    let unit = duration / count;
    (0..characters.len())
        .map(|index| GraphemeTiming {
            start_time: start + unit * index as f64,
            end_time: if index + 1 == characters.len() { end } else { start + unit * (index + 1) as f64 },
        })
        .collect()
}

fn find_sequence(source: &[String], target: &[String], from: usize) -> Option<usize> {
    if target.is_empty() {
        return Some(from);
    }
    if target.len() > source.len() {
        return None;
    }
    (from..=source.len() - target.len()).find(|&index| source[index..index + target.len()] == *target)
}

fn word_timings(word: &Word) -> Vec<GraphemeTiming> {
    even_timings(&word.text, word.start, word.end)
}

fn line_timeline(line: &Line) -> Vec<GraphemeTiming> {
    let characters = split_characters(&line.text);
    if characters.is_empty() {
        return Vec::new();
    }
    if line.words.is_empty() {
        return even_timings(&line.text, line.start, line.end);
    }
    let mut timeline: Vec<Option<GraphemeTiming>> = vec![None; characters.len()];
    let mut cursor = 0usize;
    let mut last_resolved = line.start;
    for word in &line.words {
        let graphemes = split_characters(&word.text);
        if graphemes.is_empty() {
            continue;
        }
        let matched = find_sequence(&characters, &graphemes, cursor);
        let start = matched.unwrap_or(cursor);
        let end = (start + graphemes.len()).min(characters.len());
        for gap in cursor..start.min(timeline.len()) {
            timeline[gap] = Some(GraphemeTiming { start_time: word.start, end_time: word.start });
        }
        let timings = word_timings(word);
        for local in 0..end.saturating_sub(start) {
            let timing = timings.get(local).copied().or_else(|| {
                graphemes.get(local).and_then(|grapheme| even_timings(grapheme, word.start, word.end).first().copied())
            });
            let Some(timing) = timing else { continue };
            if start + local < timeline.len() {
                timeline[start + local] = Some(timing);
            }
            last_resolved = last_resolved.max(timing.end_time);
        }
        cursor = cursor.max(end);
    }
    for slot in &mut timeline {
        if slot.is_none() {
            *slot = Some(GraphemeTiming { start_time: last_resolved, end_time: last_resolved });
        }
    }
    timeline.into_iter().flatten().collect()
}

struct WordRange {
    start: usize,
    end: usize,
}

fn word_text_ranges(line: &Line) -> Vec<Option<WordRange>> {
    let mut ranges = Vec::with_capacity(line.words.len());
    let mut search_cursor = 0usize;
    for word in &line.words {
        let found = line.text.get(search_cursor..).and_then(|rest| rest.find(&word.text));
        let Some(relative) = found else {
            ranges.push(None);
            continue;
        };
        let start = search_cursor + relative;
        let end = start + word.text.len();
        ranges.push(Some(WordRange { start, end }));
        search_cursor = end;
    }
    ranges
}

fn grapheme_count(prefix: &str) -> usize {
    split_characters(prefix).len()
}

pub fn build_character_reveal_times(line: &Line, characters: &[String]) -> Vec<f64> {
    let mut reveal_times = vec![f64::INFINITY; characters.len()];
    let timeline = line_timeline(line);
    if timeline.len() == characters.len() {
        for (index, timing) in timeline.iter().enumerate() {
            reveal_times[index] = timing.start_time;
        }
        return reveal_times;
    }
    let ranges = word_text_ranges(line);
    let mut previous_word_end = 0usize;
    let mut last_resolved = line.start;
    let mut has_resolved = false;
    for (index, word) in line.words.iter().enumerate() {
        let Some(range) = ranges.get(index).and_then(|range| range.as_ref()) else { continue };
        let start_character = grapheme_count(&line.text[..range.start]);
        let end_character = grapheme_count(&line.text[..range.end]);
        let timings = word_timings(word);
        for character_index in previous_word_end..start_character.min(reveal_times.len()) {
            reveal_times[character_index] = word.start;
        }
        for (character_index, timing) in timings.iter().enumerate() {
            let target = start_character + character_index;
            if target >= reveal_times.len() {
                continue;
            }
            reveal_times[target] = timing.start_time;
            last_resolved = last_resolved.max(timing.start_time);
            has_resolved = true;
        }
        previous_word_end = end_character;
    }
    let trailing = if has_resolved { last_resolved } else { line.end };
    for value in reveal_times.iter_mut().skip(previous_word_end) {
        *value = trailing;
    }
    reveal_times
}

pub fn build_character_fade_durations_ms(line: &Line, characters: &[String]) -> Vec<f64> {
    let mut fade = vec![DEFAULT_CHAR_FADE_MS; characters.len()];
    let timeline = line_timeline(line);
    if timeline.len() == characters.len() {
        for (index, timing) in timeline.iter().enumerate() {
            fade[index] = ((timing.end_time - timing.start_time) * 1000.0).max(MIN_CHAR_FADE_MS);
        }
        return fade;
    }
    let ranges = word_text_ranges(line);
    for (index, word) in line.words.iter().enumerate() {
        let Some(range) = ranges.get(index).and_then(|range| range.as_ref()) else { continue };
        let start_character = grapheme_count(&line.text[..range.start]);
        let timings = word_timings(word);
        for (character_index, timing) in timings.iter().enumerate() {
            let target = start_character + character_index;
            if target >= fade.len() {
                break;
            }
            fade[target] = ((timing.end_time - timing.start_time) * 1000.0).max(MIN_CHAR_FADE_MS);
        }
    }
    fade
}

pub fn timestamp_ready_time(line: &Line, reveal_times: &[f64], fade_durations_ms: &[f64]) -> f64 {
    if reveal_times.is_empty() {
        return line.end;
    }
    reveal_times.iter().enumerate().fold(line.start, |latest, (index, time)| {
        if !time.is_finite() {
            return latest;
        }
        let fade = fade_durations_ms.get(index).copied().unwrap_or(DEFAULT_CHAR_FADE_MS);
        latest.max(time + fade / 1000.0)
    })
}

pub fn character_count_at_time(reveal_times: &[f64], current_time: f64) -> usize {
    let mut low = 0usize;
    let mut high = reveal_times.len();
    while low < high {
        let mid = (low + high) / 2;
        if reveal_times[mid] <= current_time {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low
}

pub fn bubble_target_character_count(metrics: &PreparedBubbleMetrics, current_time: f64) -> usize {
    character_count_at_time(&metrics.bubble_target_times, current_time)
}

pub fn build_prepared_metrics(line: &Line, mut measure: impl FnMut(&str) -> BubbleSize) -> PreparedBubbleMetrics {
    let characters = split_characters(&line.text);
    let reveal_times = build_character_reveal_times(line, &characters);
    let fade_durations_ms = build_character_fade_durations_ms(line, &characters);
    let timestamp_ready_time = timestamp_ready_time(line, &reveal_times, &fade_durations_ms);
    let bubble_target_times: Vec<f64> =
        reveal_times.iter().map(|time| time - CAPPELLA_WIDTH_LOOKAHEAD_SECONDS).collect();
    let mut sizes = Vec::with_capacity(characters.len() + 1);
    for visible_count in 0..=characters.len() {
        let text: String = characters[..visible_count].concat();
        sizes.push(measure(&text));
    }
    PreparedBubbleMetrics {
        characters,
        sizes,
        reveal_times,
        bubble_target_times,
        fade_durations_ms,
        timestamp_ready_time,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_search_matches_the_prefix_reveal() {
        let times = [0.0, 0.5, 1.0, 1.5];
        assert_eq!(character_count_at_time(&times, -1.0), 0);
        assert_eq!(character_count_at_time(&times, 0.5), 2);
        assert_eq!(character_count_at_time(&times, 9.0), 4);
    }

    #[test]
    fn even_line_timeline_reveals_each_grapheme_in_order() {
        let line = Line { start: 1.0, end: 3.0, text: "abc".to_owned(), words: Vec::new(), ..Line::default() };
        let characters = split_characters(&line.text);
        let times = build_character_reveal_times(&line, &characters);
        assert_eq!(times.len(), 3);
        assert!((times[0] - 1.0).abs() < 1e-9);
        assert!((times[2] - (1.0 + 4.0 / 3.0)).abs() < 1e-9);
        let fade = build_character_fade_durations_ms(&line, &characters);
        assert_eq!(fade.len(), 3);
        assert!(fade.iter().all(|value| *value >= MIN_CHAR_FADE_MS));
    }
}
