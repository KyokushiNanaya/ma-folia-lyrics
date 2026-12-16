// Adapts Music Assistant's LRC and plain-text metadata to ma-folia-lyrics' existing lyric model.

use folia_core::Lyrics;
use folia_lyrics::{Format, parse};

#[derive(Debug)]
pub enum TimedText {
    Synced(Lyrics),
    Plain(String),
    Waiting,
}

pub fn from_metadata(lrc: Option<&str>, plain: Option<&str>) -> TimedText {
    if let Some(lrc) = lrc.map(str::trim).filter(|text| !text.is_empty())
        && let Some(lyrics) = parse_lrc(lrc)
    {
        return TimedText::Synced(lyrics);
    }
    plain
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map_or(TimedText::Waiting, |text| TimedText::Plain(text.to_owned()))
}

fn parse_lrc(source: &str) -> Option<Lyrics> {
    let (offset_ms, expanded) = prepare(source);
    let format = Format::detect(&expanded);
    if !matches!(format, Format::Lrc | Format::EnhancedLrc) {
        return None;
    }
    let mut lyrics = parse(format, &expanded, "", "");
    if lyrics.lines.is_empty() {
        return None;
    }
    if offset_ms != 0 {
        shift(&mut lyrics, -(offset_ms as f64) / 1000.0);
    }
    Some(lyrics)
}

fn prepare(source: &str) -> (i64, String) {
    let mut offset_ms = 0_i64;
    let mut expanded = String::with_capacity(source.len() + 64);
    for raw in source.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if let Some(value) = offset_value(trimmed) {
            offset_ms = value;
            continue;
        }
        let (tags, remainder) = leading_time_tags(line);
        if tags.len() > 1 && !remainder.trim().is_empty() && !has_later_time_tag(remainder) {
            for tag in tags {
                expanded.push_str(tag);
                expanded.push_str(remainder);
                expanded.push('\n');
            }
        } else {
            expanded.push_str(line);
            expanded.push('\n');
        }
    }
    (offset_ms, expanded)
}

fn offset_value(line: &str) -> Option<i64> {
    let lower = line.to_ascii_lowercase();
    let value = lower.strip_prefix("[offset:")?.strip_suffix(']')?.trim();
    value.parse::<i64>().ok()
}

fn is_time_tag(tag: &str) -> bool {
    let Some(content) = tag.strip_prefix('[').and_then(|tag| tag.strip_suffix(']')) else { return false };
    !content.is_empty()
        && content.contains(':')
        && content.bytes().all(|byte| byte.is_ascii_digit() || matches!(byte, b':' | b'.' | b','))
}

fn leading_time_tags(mut line: &str) -> (Vec<&str>, &str) {
    let mut tags = Vec::new();
    while let Some(close) = line.find(']') {
        let candidate = &line[..=close];
        if !is_time_tag(candidate) {
            break;
        }
        tags.push(candidate);
        line = &line[close + 1..];
    }
    (tags, line)
}

fn has_later_time_tag(text: &str) -> bool {
    text.match_indices('[').any(|(at, _)| text[at..].find(']').is_some_and(|close| is_time_tag(&text[at..=at + close])))
}

fn shift(lyrics: &mut Lyrics, seconds: f64) {
    for line in &mut lyrics.lines {
        line.start = (line.start + seconds).max(0.0);
        line.end = (line.end + seconds).max(line.start + 0.001);
        for word in &mut line.words {
            word.start = (word.start + seconds).max(0.0);
            word.end = (word.end + seconds).max(word.start + 0.001);
        }
        for voice in &mut line.background_vocals {
            voice.start = (voice.start + seconds).max(0.0);
            voice.end = (voice.end + seconds).max(voice.start + 0.001);
            for word in &mut voice.words {
                word.start = (word.start + seconds).max(0.0);
                word.end = (word.end + seconds).max(word.start + 0.001);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_lrc_gets_estimated_word_times_and_is_not_marked_word_timed() {
        let parsed = from_metadata(Some("[00:01.00]Hello world\n[00:03.00]Again"), None);
        assert!(matches!(parsed, TimedText::Synced(_)));
        if let TimedText::Synced(lyrics) = parsed {
            assert_eq!(lyrics.lines.len(), 2);
            assert!(!lyrics.word_timed);
            assert!(lyrics.lines.first().is_some_and(|line| !line.words.is_empty()));
        }
    }

    #[test]
    fn enhanced_lrc_keeps_real_word_times() {
        let parsed = from_metadata(Some("[00:01.00]<00:01.00>One <00:01.60>two\n[00:03.00]Three"), None);
        assert!(matches!(parsed, TimedText::Synced(_)));
        if let TimedText::Synced(lyrics) = parsed {
            assert!(lyrics.word_timed);
            assert!(lyrics.lines.first().is_some_and(|line| line.words.len() == 2));
        }
    }

    #[test]
    fn repeated_line_stamps_and_offset_are_applied() {
        let parsed = from_metadata(Some("[offset:500]\n[00:02.00][00:04.00]Chorus"), None);
        assert!(matches!(parsed, TimedText::Synced(_)));
        if let TimedText::Synced(lyrics) = parsed {
            let starts: Vec<f64> = lyrics.lines.iter().map(|line| line.start).collect();
            assert_eq!(starts.len(), 2);
            assert!((starts[0] - 1.5).abs() < 0.001);
            assert!((starts[1] - 3.5).abs() < 0.001);
        }
    }

    #[test]
    fn plain_text_never_invents_timing_and_garbage_is_waiting() {
        assert!(
            matches!(from_metadata(Some("not a timestamp"), Some("line one\nline two")), TimedText::Plain(text) if text.starts_with("line one"))
        );
        assert!(matches!(from_metadata(Some("[broken"), None), TimedText::Waiting));
        assert!(matches!(from_metadata(None, None), TimedText::Waiting));
    }
}
