// Stateful Metaphor frame pipeline: the compiled cue program, per-cue layout/shape/note sets,
// keyword tint ranges and the native canvas frame call.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use folia_core::{Line, Theme, WordColor};
use iced::font::{Family, Style, Weight};
use iced::widget::canvas::Frame;
use iced::{Font, Size};

use super::Tuning;
use super::camera::{
    METAPHOR_EMPTY_STAGE, PoseInput, TransitionFx, resolve_melt, resolve_pose, resolve_reveal, resolve_still_pose,
    resolve_transition_fx,
};
use super::figures::{CueInfo, layout_notes, plan_backdrop, plan_figures};
use super::layout::{Layout, Token, build_layout, build_text_tokens, build_tokens};
use super::math::Rng;
use super::paint::{FrameParams, paint};
use super::palette::{mix, resolve_palette};
use super::program::{Composition, Cue, Program, ProgramOptions, compile, find_cue, find_shot, resolve_cue_time};
use super::shapes::{
    Collision, DYNAMIC_RESERVE, SHAPE_CAPACITY, Shape, collision_times, join_shapes, plan_collisions, plan_shapes,
    write_collisions, write_pairs, write_shapes,
};
use super::text::TextEngine;
use crate::Scene;

const PREPARE_LEAD: f64 = 2.5;
const NOTE_FONT_FALLBACK_WEIGHT: Weight = Weight::Medium;

#[derive(Clone, Debug)]
pub struct NoteEntry {
    pub char: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub rot: f64,
    pub t0: f64,
    pub seed: f64,
}

struct Set {
    layout: Layout,
    shapes: Vec<Shape>,
    collisions: Vec<Collision>,
    notes: Vec<NoteEntry>,
}

pub struct MetaphorState {
    program_key: u64,
    program: Program,
    sets_key: u64,
    sets: HashMap<usize, Set>,
    layout_aspect: f64,
    engine: TextEngine,
}

impl Default for MetaphorState {
    fn default() -> Self {
        Self {
            program_key: 0,
            program: Program::default(),
            sets_key: 0,
            sets: HashMap::new(),
            layout_aspect: 1.6,
            engine: TextEngine::new(),
        }
    }
}

fn hash_f64(hasher: &mut DefaultHasher, value: f64) {
    value.to_bits().hash(hasher);
}

fn program_key(scene: &Scene<'_>, tuning: &Tuning) -> u64 {
    let mut hasher = DefaultHasher::new();
    scene.seed.hash(&mut hasher);
    scene.title.hash(&mut hasher);
    scene.theme.intensity.hash(&mut hasher);
    scene.theme.word_colors.hash(&mut hasher);
    hash_f64(&mut hasher, tuning.cut_pace);
    tuning.negative.hash(&mut hasher);
    tuning.transitions.hash(&mut hasher);
    scene.lyrics.lines.len().hash(&mut hasher);
    for line in &scene.lyrics.lines {
        line.text.hash(&mut hasher);
        hash_f64(&mut hasher, line.start);
        hash_f64(&mut hasher, line.end);
        line.is_chorus.hash(&mut hasher);
        line.words.len().hash(&mut hasher);
        for word in &line.words {
            word.text.hash(&mut hasher);
            hash_f64(&mut hasher, word.start);
            hash_f64(&mut hasher, word.end);
        }
    }
    hasher.finish()
}

fn sets_key(scene: &Scene<'_>, tuning: &Tuning, program_key: u64, layout_aspect: f64) -> u64 {
    let mut hasher = DefaultHasher::new();
    program_key.hash(&mut hasher);
    hash_f64(&mut hasher, tuning.blobs);
    tuning.keyword_colors.hash(&mut hasher);
    hash_f64(&mut hasher, layout_aspect);
    scene.typography.fingerprint().hash(&mut hasher);
    scene.theme.word_colors.hash(&mut hasher);
    hasher.finish()
}

fn is_word_color_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            '\u{4e00}'..='\u{9fa5}' | '\u{3040}'..='\u{30ff}' | '\u{ac00}'..='\u{d7af}'
        )
    })
}

fn normalize_word_color_token(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect()
}

struct Matcher {
    color: String,
    cjk_phrases: Vec<String>,
    english_words: Vec<String>,
    priority: f64,
}

#[derive(Clone)]
struct ColorRange {
    start: usize,
    end: usize,
    color: String,
    priority: f64,
}

fn build_word_color_ranges(text: &str, word_colors: &[WordColor]) -> Vec<ColorRange> {
    let mut matchers: Vec<Matcher> = Vec::new();
    for entry in word_colors {
        let target = entry.word.trim();
        if target.is_empty() || entry.color.is_empty() {
            continue;
        }
        if is_word_color_cjk(target) {
            matchers.push(Matcher {
                color: entry.color.clone(),
                cjk_phrases: vec![target.to_owned()],
                english_words: Vec::new(),
                priority: target.encode_utf16().count() as f64,
            });
        } else {
            let english_words: Vec<String> =
                target.split_whitespace().map(normalize_word_color_token).filter(|word| !word.is_empty()).collect();
            if english_words.is_empty() {
                continue;
            }
            let priority = english_words.iter().map(|word| word.encode_utf16().count()).max().unwrap_or(0) as f64;
            matchers.push(Matcher { color: entry.color.clone(), cjk_phrases: Vec::new(), english_words, priority });
        }
    }
    if text.is_empty() || matchers.is_empty() {
        return Vec::new();
    }
    let mut ranges: Vec<ColorRange> = Vec::new();
    let mut english: HashMap<String, (String, f64)> = HashMap::new();
    for matcher in &matchers {
        for phrase in &matcher.cjk_phrases {
            let mut cursor = 0usize;
            while cursor < text.len() {
                let Some(relative) = text.get(cursor..).and_then(|rest| rest.find(phrase.as_str())) else {
                    break;
                };
                let start = cursor + relative;
                let end = start + phrase.len();
                ranges.push(ColorRange { start, end, color: matcher.color.clone(), priority: matcher.priority });
                cursor = start + phrase.len().max(1);
            }
        }
        for word in &matcher.english_words {
            let replace = english.get(word).is_none_or(|(_, priority)| matcher.priority > *priority);
            if replace {
                english.insert(word.clone(), (matcher.color.clone(), matcher.priority));
            }
        }
    }
    if !english.is_empty() {
        let mut run_start: Option<usize> = None;
        let mut chars: Vec<(usize, char)> = text.char_indices().collect();
        chars.push((text.len(), ' '));
        for (index, c) in chars {
            let is_word = c.is_ascii_alphanumeric() || c == '_';
            if is_word {
                run_start.get_or_insert(index);
            } else if let Some(start) = run_start.take() {
                let normalized = normalize_word_color_token(text.get(start..index).unwrap_or(""));
                if let Some((color, priority)) = english.get(&normalized) {
                    ranges.push(ColorRange { start, end: index, color: color.to_owned(), priority: *priority });
                }
            }
        }
    }
    ranges.sort_by(|a, b| {
        b.priority
            .partial_cmp(&a.priority)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.start.cmp(&b.start))
            .then_with(|| a.end.cmp(&b.end))
    });
    let mut selected: Vec<ColorRange> = Vec::new();
    for range in ranges {
        let overlaps = selected.iter().any(|held| held.start < range.end && range.start < held.end);
        if !overlaps {
            selected.push(range);
        }
    }
    selected.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.end.cmp(&b.end)));
    selected
}

fn keyword_tints(tokens: &[Token], theme: &Theme, keyword_colors: bool) -> Vec<Option<String>> {
    let none: Vec<Option<String>> = tokens.iter().map(|_| None).collect();
    if !keyword_colors || theme.word_colors.is_empty() {
        return none;
    }
    let joined: String = tokens.iter().map(|token| token.text.as_str()).collect();
    let ranges = build_word_color_ranges(&joined, &theme.word_colors);
    if ranges.is_empty() {
        return none;
    }
    let mut out = none;
    let mut offset = 0usize;
    let mut range_index = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        let start = offset;
        let end = start + token.text.len();
        offset = end;
        if token.space {
            continue;
        }
        while range_index < ranges.len() && ranges[range_index].end <= start {
            range_index += 1;
        }
        if let Some(range) = ranges.get(range_index)
            && range.start < end
            && range.end > start
            && let Some(slot) = out.get_mut(index)
        {
            *slot = Some(range.color.clone());
        }
    }
    out
}

fn lyric_font(scene: &Scene<'_>) -> Font {
    let weight = scene.typography.weight.unwrap_or(Weight::Light);
    scene.typography.font(Font { weight, ..Font::DEFAULT })
}

fn note_font() -> Font {
    Font { family: Family::Serif, weight: NOTE_FONT_FALLBACK_WEIGHT, style: Style::Italic, ..Font::DEFAULT }
}

fn build_set(
    scene: &Scene<'_>,
    cue: &Cue,
    cue_index: usize,
    engine: &mut TextEngine,
    layout_aspect: f64,
    tuning: &Tuning,
) -> Set {
    let mut rng = Rng::new(&format!("metaphor:{}:{}", scene.seed, cue_index));
    let line: Option<&Line> = if cue.line_index >= 0 { scene.lyrics.lines.get(cue.line_index as usize) } else { None };
    let tokens = if let Some(line) = line {
        build_tokens(line)
    } else if !cue.text.is_empty() {
        build_text_tokens(&cue.text, cue.start - 10.0)
    } else {
        Vec::new()
    };
    let tint_values = line.map(|_| keyword_tints(&tokens, scene.theme, tuning.keyword_colors));
    let interlude = cue.line_index < 0;
    let font = lyric_font(scene);
    let layout = if tokens.iter().any(|token| !token.space) {
        let mut measure = |text: &str| engine.advance(font, text, true);
        build_layout(&tokens, cue.composition, &mut measure, tint_values.as_deref(), &mut rng)
    } else {
        Layout::empty(Composition::Block, METAPHOR_EMPTY_STAGE)
    };
    let blobs = plan_shapes(&layout.bounds, &mut rng, tuning.blobs, interlude);
    let times = collision_times(cue, &layout, &mut rng);
    let collisions = plan_collisions(&layout.bounds, &mut rng, &times, tuning.blobs, interlude);
    let backdrop = plan_backdrop(
        &layout.bounds,
        &mut rng,
        tuning.blobs,
        interlude,
        CueInfo { index: cue.line_index + 1, time: cue.sing_start },
    );
    let figures = plan_figures(&layout.bounds, &mut rng, tuning.blobs, interlude, layout_aspect);
    let shapes = join_shapes(&[backdrop.shapes, blobs, figures.shapes]);
    let mut notes = backdrop.notes;
    notes.extend(figures.notes);
    let note_font = note_font();
    let note_glyphs = {
        let mut measure = |text: &str| engine.advance(note_font, text, false);
        layout_notes(&notes, &mut measure)
    };
    let note_entries: Vec<NoteEntry> = note_glyphs
        .into_iter()
        .map(|glyph| NoteEntry {
            char: glyph.char,
            x: glyph.x,
            y: glyph.y,
            size: glyph.size,
            rot: glyph.rot,
            t0: cue.start + glyph.born,
            seed: rng.next(),
        })
        .collect();
    Set { layout, shapes, collisions, notes: note_entries }
}

fn ensure_set(
    scene: &Scene<'_>,
    program: &Program,
    cue_index: usize,
    sets: &mut HashMap<usize, Set>,
    engine: &mut TextEngine,
    layout_aspect: f64,
    tuning: &Tuning,
) {
    if sets.contains_key(&cue_index) {
        return;
    }
    let Some(cue) = program.cues.get(cue_index) else {
        return;
    };
    let set = build_set(scene, cue, cue_index, engine, layout_aspect, tuning);
    sets.insert(cue_index, set);
    sets.retain(|index, _| index.abs_diff(cue_index) <= 1);
}

impl MetaphorState {
    pub fn render(&mut self, scene: &Scene<'_>, frame: &mut Frame, size: Size) {
        let width = f64::from(size.width);
        let height = f64::from(size.height);
        if width < 1.0 || height < 1.0 {
            return;
        }
        let tuning = Tuning::read(&scene.tuning);
        let aspect = width / height;
        if (aspect / self.layout_aspect).ln().abs() > 0.25 {
            self.layout_aspect = aspect;
            self.sets.clear();
        }
        let layout_aspect = self.layout_aspect;
        let key = program_key(scene, &tuning);
        if key != self.program_key {
            let options = ProgramOptions {
                seed: scene.seed,
                title: &scene.title,
                cut_pace: tuning.cut_pace,
                negative: tuning.negative,
                transitions: tuning.transitions,
                intensity: scene.theme.intensity,
            };
            self.program = compile(&scene.lyrics.lines, &options);
            self.program_key = key;
            self.sets.clear();
        }
        let set_key = sets_key(scene, &tuning, key, layout_aspect);
        if set_key != self.sets_key {
            self.sets_key = set_key;
            self.sets.clear();
        }
        if self.program.cues.is_empty() {
            let palette = resolve_palette(scene.theme, tuning.flip);
            frame.fill_rectangle(iced::Point::ORIGIN, size, super::palette::to_iced(palette.paper, 1.0));
            return;
        }
        let safe_time = if scene.time.is_finite() { scene.time.max(0.0) } else { 0.0 };
        let cue_index = find_cue(&self.program, safe_time);
        {
            let program = &self.program;
            let sets = &mut self.sets;
            let engine = &mut self.engine;
            ensure_set(scene, program, cue_index, sets, engine, layout_aspect, &tuning);
            let following = cue_index + 1;
            if following < program.cues.len()
                && program.cues.get(following).is_some_and(|cue| cue.start - safe_time < PREPARE_LEAD)
                && !sets.contains_key(&following)
            {
                ensure_set(scene, program, following, sets, engine, layout_aspect, &tuning);
            }
        }

        let program = &self.program;
        let sets = &self.sets;
        let engine = &mut self.engine;
        let Some(cue) = program.cues.get(cue_index) else { return };
        let Some(set) = sets.get(&cue_index) else { return };
        let cue_time = resolve_cue_time(cue, safe_time);
        let Some(shot) = find_shot(cue, cue_time) else { return };
        let mut fx = TransitionFx::default();
        resolve_transition_fx(program, cue_index, safe_time, &mut fx);
        let still = scene.static_mode;
        let pose = if still {
            resolve_still_pose(&set.layout, aspect)
        } else {
            resolve_pose(&PoseInput { shot, layout: &set.layout, time: cue_time, aspect, motion: tuning.camera_motion })
        };
        let fluid_time = if still { cue.start } else { safe_time };
        let audio = 0.0;
        let mut instances: Vec<super::shapes::ShapeInstance> = Vec::with_capacity(256);
        write_shapes(
            &set.shapes,
            fluid_time,
            audio,
            tuning.flow,
            &mut instances,
            if still { f64::INFINITY } else { safe_time - cue.start },
            SHAPE_CAPACITY - DYNAMIC_RESERVE,
        );
        if !still {
            write_pairs(&set.layout.glyphs, safe_time, &mut instances);
            write_collisions(&set.collisions, cue_time, &mut instances);
        }
        let reveal = resolve_reveal(cue, safe_time);
        let melt = resolve_melt(cue, safe_time);
        let pop = if still { 0.0 } else { 1.0 };
        let palette = resolve_palette(scene.theme, tuning.flip);
        let invert = !still && shot.invert;
        let ink_display = if invert { palette.paper } else { palette.ink };
        let paper_display = if invert { palette.ink } else { palette.paper };
        let dot = mix(paper_display, palette.tone, 0.82);
        let params = FrameParams {
            palette,
            paper: paper_display,
            ink: ink_display,
            accent: palette.accent,
            dot,
            pose,
            aspect,
            still,
            safe_time,
            fluid_time,
            reveal,
            melt,
            pop,
            flood: if still { 0.0 } else { fx.flood },
            flow_warp: if still { tuning.flow * 0.5 } else { tuning.flow },
            flow_wobble: tuning.flow,
            halftone: tuning.halftone,
            grain: tuning.grain,
            screen_angle: if still { 30.0_f64.to_radians() } else { shot.screen_angle },
            seed: if still { 0.37 } else { shot.seed },
            lyric_font: lyric_font(scene),
            note_font: note_font(),
        };
        paint(frame, size, engine, &set.layout, &set.notes, &instances, &params);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_color_ranges_match_phrases_and_words() {
        let colors = vec![
            WordColor { word: "hello world".into(), color: "#ff0000".into() },
            WordColor { word: "隐".into(), color: "#00ff00".into() },
        ];
        let ranges = build_word_color_ranges("say hello world 隐喻", &colors);
        assert!(ranges.iter().any(|range| range.color == "#ff0000"));
        assert!(ranges.iter().any(|range| range.color == "#00ff00"));
        let ranges = build_word_color_ranges("EMPTY", &colors);
        assert!(ranges.iter().all(|range| range.start < range.end));
    }

    #[test]
    fn keyword_tints_skip_space_tokens_and_map_tokens_in_order() {
        let tokens = vec![
            Token { text: "hello".into(), chars: vec![], word_like: true, space: false },
            Token { text: " ".into(), chars: vec![], word_like: false, space: true },
            Token { text: "world".into(), chars: vec![], word_like: true, space: false },
        ];
        let mut theme = Theme::MIDNIGHT;
        theme.word_colors = vec![WordColor { word: "world".into(), color: "#ff0000".into() }];
        let tints = keyword_tints(&tokens, &theme, true);
        assert_eq!(tints[0], None);
        assert_eq!(tints[1], None);
        assert_eq!(tints[2].as_deref(), Some("#ff0000"));
        assert!(keyword_tints(&tokens, &theme, false).iter().all(|tint| tint.is_none()));
    }

    #[test]
    fn note_font_is_italic_serif_medium() {
        let font = note_font();
        assert_eq!(font.family, Family::Serif);
        assert_eq!(font.style, Style::Italic);
        assert_eq!(font.weight, Weight::Medium);
    }

    #[test]
    fn hashing_helpers_accept_special_values() {
        let mut hasher = DefaultHasher::new();
        hash_f64(&mut hasher, f64::INFINITY);
        assert_ne!(hasher.finish(), 0);
    }
}
