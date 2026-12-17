// Whole-song scene timing shared by the ported shot-based styles: paragraphs, instrumental gaps,
// intro/outro coverage and repeat-based chorus inference. Pure data, so it is testable without a GPU.

use folia_core::{Line, Lyrics};
use folia_lyrics::{ParagraphKind, ParagraphParams};

/// One stretch of the song that a style can dress as a scene or shot.
#[derive(Debug, Clone)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub kind: SegmentKind,
    /// Index of the first lyric line covered, or the nearest line for a gap.
    pub first_line: usize,
    pub line_count: usize,
}

impl Segment {
    pub fn is_lyric(&self) -> bool {
        self.line_count > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentKind {
    Intro,
    Paragraph(ParagraphKind),
    Instrumental,
    Outro,
}

impl SegmentKind {
    pub fn id(self) -> u8 {
        match self {
            Self::Intro => 0,
            Self::Instrumental => 1,
            Self::Paragraph(kind) => match kind {
                ParagraphKind::Breath => 2,
                ParagraphKind::Verse => 3,
                ParagraphKind::Lift => 4,
                ParagraphKind::Chorus => 5,
                ParagraphKind::Break => 6,
                ParagraphKind::Outro => 7,
            },
            Self::Outro => 8,
        }
    }

    pub fn is_chorus(self) -> bool {
        matches!(self, Self::Paragraph(ParagraphKind::Chorus))
    }
}

/// The compiled timing of one song.
#[derive(Debug, Clone, Default)]
pub struct SongProgram {
    pub segments: Vec<Segment>,
    pub end: f64,
    pub chorus: Vec<bool>,
    pub seed: u32,
}

impl SongProgram {
    pub fn build(lyrics: &Lyrics, seed_text: &str, tail_seconds: f64) -> Self {
        let seed = crate::seed::hash(seed_text);
        let chorus = infer_chorus(&lyrics.lines);
        if lyrics.lines.is_empty() {
            return Self { segments: Vec::new(), end: 0.0, chorus, seed };
        }
        let structure = folia_lyrics::structure_lines(&lyrics.lines);
        let params = ParagraphParams::DEFAULT;
        let threshold = folia_lyrics::gap_threshold(&lyrics.lines, &params);
        let drafts = folia_lyrics::draft_paragraphs(&structure, threshold, &params);
        let total = drafts.len();
        let mut segments: Vec<Segment> = Vec::new();
        let first_start = lyrics.lines.first().map_or(0.0, |line| line.start);
        if first_start > 0.75 {
            segments.push(Segment {
                start: 0.0,
                end: first_start,
                kind: SegmentKind::Intro,
                first_line: 0,
                line_count: 0,
            });
        }
        for (index, draft) in drafts.iter().enumerate() {
            let Some(first) = draft.lines.first() else { continue };
            let Some(last) = draft.lines.last() else { continue };
            let start = first.line.start;
            let end = last.render_end.max(last.line.end);
            let inferred = draft.lines.iter().any(|line| chorus.get(line.source_index).copied().unwrap_or(false));
            let mut kind = ParagraphKind::Chorus;
            if !inferred {
                kind = folia_lyrics::classify(&draft.lines, index, total);
            }
            if let Some(previous) = segments.last_mut()
                && previous.is_lyric()
                && start - previous.end > 2.6
            {
                let gap_start = previous.end;
                segments.push(Segment {
                    start: gap_start,
                    end: start,
                    kind: SegmentKind::Instrumental,
                    first_line: first.source_index,
                    line_count: 0,
                });
            } else if let Some(previous) = segments.last_mut() {
                previous.end = previous.end.max(start);
            }
            segments.push(Segment {
                start,
                end,
                kind: SegmentKind::Paragraph(kind),
                first_line: first.source_index,
                line_count: draft.lines.len(),
            });
        }
        let full_end = segments.last().map_or(first_start, |segment| segment.end.max(segments_end(&lyrics.lines)));
        let end = full_end.max(tail_seconds + lyrics.lines.last().map_or(0.0, |line| line.end.max(line.start)));
        if let Some(last) = segments.last_mut() {
            last.end = end;
        }
        Self { segments, end, chorus, seed }
    }

    pub fn segment_at(&self, time: f64) -> Option<(usize, &Segment)> {
        if self.segments.is_empty() {
            return None;
        }
        let time = time.max(0.0);
        if let Some(index) = self.segments.iter().position(|segment| time < segment.end) {
            return self.segments.get(index).map(|segment| (index, segment));
        }
        self.segments.last().map(|segment| (self.segments.len() - 1, segment))
    }

    pub fn segment_start(&self, index: usize) -> f64 {
        self.segments.get(index).map_or(0.0, |segment| segment.start)
    }

    pub fn segment_end(&self, index: usize) -> f64 {
        self.segments.get(index).map_or(self.end, |segment| segment.end)
    }

    /// Index of the first line in a segment's range that has started, clamped into the range.
    pub fn active_line(&self, segment: &Segment, time: f64, lyrics: &Lyrics) -> Option<usize> {
        if !segment.is_lyric() {
            return None;
        }
        let range = segment.first_line..(segment.first_line + segment.line_count).min(lyrics.lines.len());
        if range.is_empty() {
            return None;
        }
        let started = lyrics.lines[range.clone()].iter().rposition(|line| line.start <= time);
        Some(range.start + started.unwrap_or(0))
    }

    /// Stable hash seed for one segment and salt.
    pub fn scene_seed(&self, segment_index: usize, salt: u32) -> u32 {
        crate::seed::mix(self.seed ^ (segment_index as u32).wrapping_mul(0x9e37_79b9), salt.wrapping_add(0x51ed_270b))
    }
}

/// One style's last compiled program, rebuilt only when the song or seed changes.
#[derive(Default)]
pub struct CachedProgram {
    key: u64,
    program: SongProgram,
}

impl CachedProgram {
    pub fn get(&mut self, lyrics: &Lyrics, seed_text: &str) -> &SongProgram {
        let key = program_key(lyrics, seed_text);
        if key != self.key || self.program.segments.is_empty() && !lyrics.lines.is_empty() {
            self.key = key;
            self.program = SongProgram::build(lyrics, seed_text, 6.0);
        }
        &self.program
    }
}

fn program_key(lyrics: &Lyrics, seed_text: &str) -> u64 {
    let mut key = (u64::from(crate::seed::hash(seed_text)) << 32) | lyrics.lines.len() as u64;
    for line in &lyrics.lines {
        let text = crate::seed::hash(&line.text);
        key = key.rotate_left(7) ^ u64::from(text);
        key = key.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        key ^= line.start.to_bits().rotate_left(13) ^ line.end.to_bits().rotate_left(29);
        key ^= u64::from(line.is_chorus) << 3;
    }
    key
}

fn segments_end(lines: &[Line]) -> f64 {
    lines.last().map_or(0.0, |line| line.end.max(line.start))
}

/// Marks lines whose normalized text repeats elsewhere in the song, the same text-based guess
/// upstream styles use for LRC sources that carry no explicit chorus markers.
pub fn infer_chorus(lines: &[Line]) -> Vec<bool> {
    let mut output = vec![false; lines.len()];
    let usable = lines
        .iter()
        .filter(|line| {
            let text = normalized(line);
            !line.is_interlude() && !text.is_empty()
        })
        .count();
    if usable < 4 {
        return output;
    }
    for (index, line) in lines.iter().enumerate() {
        if line.is_chorus {
            output[index] = true;
            continue;
        }
        if line.is_interlude() {
            continue;
        }
        let text = normalized(line);
        if text.chars().count() < 2 {
            continue;
        }
        let count = lines.iter().filter(|other| !other.is_interlude() && normalized(other) == text).count();
        if count >= 2 {
            output[index] = true;
        }
    }
    output
}

fn normalized(line: &Line) -> String {
    line.text.chars().filter(|character| !character.is_whitespace()).flat_map(char::to_lowercase).collect()
}

/// A compact linear interpolation helper shared by the shot styles.
pub fn lerp(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount.clamp(0.0, 1.0)
}

/// Smoothstep clamped to 0..1.
pub fn smooth(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, start: f64, end: f64) -> Line {
        Line { text: text.to_owned(), start, end, ..Line::default() }
    }

    #[test]
    fn repeated_lines_become_chorus_only_in_a_real_song() {
        let lines = vec![
            line("verse one", 1.0, 3.0),
            line("hold the light", 4.0, 6.0),
            line("verse two", 8.0, 10.0),
            line("hold the light", 11.0, 13.0),
        ];
        let marked = infer_chorus(&lines);
        assert_eq!(marked, vec![false, true, false, true]);
        let short = vec![line("la", 0.0, 1.0), line("la", 2.0, 3.0)];
        assert!(!infer_chorus(&short).iter().any(|flag| *flag));
    }

    #[test]
    fn program_covers_an_intro_gaps_and_the_outro() {
        let lyrics = Lyrics {
            lines: vec![line("first line", 3.0, 5.0), line("second line", 6.0, 8.0), line("third line", 14.0, 16.0)],
            ..Lyrics::default()
        };
        let program = SongProgram::build(&lyrics, "program-test", 2.0);
        assert!(matches!(program.segments.first().map(|segment| segment.kind), Some(SegmentKind::Intro)));
        assert!(program.segments.iter().any(|segment| matches!(segment.kind, SegmentKind::Instrumental)));
        assert!(program.end >= 18.0);
        for pair in program.segments.windows(2) {
            assert!(pair[0].start <= pair[1].start);
            assert!(pair[0].end <= pair[1].end + 0.001);
        }
        let (_, at) = program.segment_at(program.end + 10.0).unwrap_or((0, &program.segments[0]));
        assert!(at.end >= program.end);
    }

    #[test]
    fn empty_lyrics_produce_no_segments() {
        let program = SongProgram::build(&Lyrics::default(), "none", 2.0);
        assert!(program.segments.is_empty());
        assert_eq!(program.end, 0.0);
        assert!(program.segment_at(0.0).is_none());
    }

    #[test]
    fn short_gaps_after_a_chorus_are_still_covered_by_the_previous_scene() {
        let lyrics = Lyrics {
            lines: vec![
                line("intro verse", 1.0, 3.0),
                line("hold on", 4.0, 6.0),
                line("other words", 7.0, 9.0),
                line("hold on", 10.0, 12.0),
                line("last line", 13.8, 15.8),
            ],
            ..Lyrics::default()
        };
        let program = SongProgram::build(&lyrics, "gap-test", 2.0);
        for pair in program.segments.windows(2) {
            assert!(pair[0].end + 0.001 >= pair[1].start, "{:?} -> {:?}", pair[0], pair[1]);
        }
        let (_, at) = program.segment_at(13.0).unwrap_or((0, &program.segments[0]));
        assert!(at.start <= 13.0 && 13.0 <= at.end);
    }
}
