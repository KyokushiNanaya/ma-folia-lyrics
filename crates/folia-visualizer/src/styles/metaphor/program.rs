// Metaphor's cut list (`metaphorProgram.ts`): the song is compiled into cues (a lyric line or an
// interlude), each cut into hard shots on sung word onsets. Everything is a pure function of the
// seed, lines, title and tuning.

use folia_core::{AnimationIntensity, Line};

use super::math::{Rng, js_round};

pub const METAPHOR_PREROLL: f64 = 0.6;
pub const METAPHOR_TAIL: f64 = 2.0;
const INTERLUDE_MIN: f64 = 2.4;
const MIN_SHOT: f64 = 0.6;
const MIN_CUE: f64 = 0.15;
const LOOP_SECONDS: f64 = 48.0;
const INTERLUDE_SEGMENT: f64 = 24.0;
const INTERLUDE_SPLIT: f64 = 36.0;
const INTERLUDE_HORIZON: f64 = 720.0;
const SAME_ONSET: f64 = 0.3;
const SCREEN_ANGLES: [f64; 4] = [0.26, 0.52, 0.79, 1.31];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    Wide,
    Close,
    Follow,
    Macro,
    Dutch,
    Void,
    Pullback,
    Pushin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Cut,
    Flood,
    Smash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Composition {
    Block,
    Stair,
    Hero,
    Column,
    Scatter,
    Justify,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub start: f64,
    pub end: f64,
    pub kind: ShotKind,
    pub roll: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub invert: bool,
    pub screen_angle: f64,
    pub seed: f64,
}

#[derive(Clone, Debug)]
pub struct Cue {
    /// Source line index, or -1 for an interlude.
    pub line_index: i64,
    pub start: f64,
    pub end: f64,
    pub sing_start: f64,
    pub sing_end: f64,
    pub composition: Composition,
    pub shots: Vec<Shot>,
    pub transition: Transition,
    #[allow(dead_code)]
    pub chorus: bool,
    pub text: String,
    pub loop_len: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub cues: Vec<Cue>,
}

pub struct ProgramOptions<'a> {
    pub seed: &'a str,
    pub title: &'a str,
    pub cut_pace: f64,
    pub negative: bool,
    pub transitions: bool,
    pub intensity: AnimationIntensity,
}

fn intensity_pace(intensity: AnimationIntensity) -> f64 {
    match intensity {
        AnimationIntensity::Calm => 0.75,
        AnimationIntensity::Normal => 1.0,
        AnimationIntensity::Chaotic => 1.3,
    }
}

fn is_program_cjk(c: char) -> bool {
    matches!(
        c,
        '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{ff66}'..='\u{ff9f}'
    )
}

fn pick<T: Copy + PartialEq>(rng: &mut Rng, weights: &[(T, f64)], avoid: Option<T>) -> T {
    let mut pool: Vec<(T, f64)> =
        weights.iter().copied().filter(|(key, weight)| *weight > 0.0 && Some(*key) != avoid).collect();
    if pool.is_empty() {
        pool = weights.to_vec();
    }
    let total: f64 = pool.iter().map(|(_, weight)| *weight).sum();
    let mut roll = rng.next() * total;
    for (key, weight) in &pool {
        roll -= *weight;
        if roll <= 0.0 {
            return *key;
        }
    }
    pool.last().map_or(weights[0].0, |(key, _)| *key)
}

fn pick_shot_kind(rng: &mut Rng, weights: &[(ShotKind, f64)], avoid: Option<ShotKind>) -> ShotKind {
    pick(rng, weights, avoid)
}

fn pick_transition(rng: &mut Rng, enabled: bool, into_chorus: bool) -> Transition {
    if !enabled {
        return Transition::Cut;
    }
    if into_chorus {
        pick(rng, &[(Transition::Flood, 3.0), (Transition::Smash, 3.0), (Transition::Cut, 1.5)], None)
    } else {
        pick(rng, &[(Transition::Cut, 5.5), (Transition::Flood, 1.5), (Transition::Smash, 1.2)], None)
    }
}

fn pick_composition(rng: &mut Rng, text: &str, previous: Option<Composition>) -> Composition {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    let cjk = chars.iter().copied().filter(|c| is_program_cjk(*c)).count() as f64 / chars.len().max(1) as f64;
    let trimmed = text.trim();
    let words = if cjk > 0.5 {
        chars.len() as f64 / 2.0
    } else if trimmed.is_empty() {
        1.0
    } else {
        trimmed.split_whitespace().count() as f64
    };
    let weights = [
        (Composition::Block, 2.0),
        (Composition::Justify, if words >= 3.0 { 3.0 } else { 0.0 }),
        (Composition::Stair, if chars.len() >= 6 { 2.0 } else { 0.0 }),
        (Composition::Hero, if words >= 2.0 { 2.5 } else { 0.0 }),
        (Composition::Column, if cjk > 0.7 && (2..=16).contains(&chars.len()) { 2.0 } else { 0.0 }),
        (Composition::Scatter, if words >= 3.0 { 1.5 } else { 0.0 }),
    ];
    pick(rng, &weights, previous)
}

fn sign(rng: &mut Rng) -> f64 {
    if rng.next() < 0.5 { -1.0 } else { 1.0 }
}

fn shot_pose(kind: ShotKind, rng: &mut Rng) -> (f64, f64, f64) {
    match kind {
        ShotKind::Wide => (rng.span(-0.05, 0.05), 0.0, 0.0),
        ShotKind::Close => (rng.span(-0.07, 0.07), rng.span(-0.08, 0.08), rng.span(-0.05, 0.05)),
        ShotKind::Follow => (rng.span(-0.03, 0.03), 0.0, 0.0),
        ShotKind::Macro => {
            let roll = sign(rng) * rng.span(0.25, 0.6);
            let offset_x = rng.span(-0.12, 0.12);
            let offset_y = rng.span(-0.12, 0.12);
            (roll, offset_x, offset_y)
        }
        ShotKind::Dutch => (sign(rng) * rng.span(0.2, 0.4), rng.span(-0.1, 0.1), 0.0),
        ShotKind::Void => (rng.span(-0.04, 0.04), sign(rng) * rng.span(0.18, 0.3), sign(rng) * rng.span(0.1, 0.22)),
        ShotKind::Pullback => (rng.span(-0.1, 0.1), 0.0, 0.0),
        ShotKind::Pushin => (rng.span(-0.12, 0.12), 0.0, 0.0),
    }
}

struct ShotContext {
    rng: Rng,
    negative: bool,
    chorus: bool,
    inverted: u8,
    last_kind: Option<ShotKind>,
    last_angle: f64,
}

fn make_shot(context: &mut ShotContext, start: f64, end: f64, kind: ShotKind) -> Shot {
    let chance = if context.negative { if context.chorus { 0.34 } else { 0.2 } } else { 0.0 };
    let roll = context.rng.next();
    let invert = context.inverted < 2 && roll < chance;
    context.inverted = if invert { context.inverted + 1 } else { 0 };
    context.last_kind = Some(kind);
    let mut angle = SCREEN_ANGLES[context.rng.index(SCREEN_ANGLES.len())];
    if angle == context.last_angle {
        let current = SCREEN_ANGLES.iter().position(|value| *value == angle).unwrap_or(0);
        angle = SCREEN_ANGLES[(current + 1) % SCREEN_ANGLES.len()];
    }
    context.last_angle = angle;
    let (roll_angle, offset_x, offset_y) = shot_pose(kind, &mut context.rng);
    let seed = context.rng.next();
    Shot { start, end, kind, roll: roll_angle, offset_x, offset_y, invert, screen_angle: angle, seed }
}

fn plan_cuts(start: f64, end: f64, count: usize, onsets: &[f64]) -> Vec<f64> {
    let mut cuts = Vec::new();
    if count < 2 {
        return cuts;
    }
    let spacing = (end - start) / count as f64;
    for index in 1..count {
        let ideal = start + spacing * index as f64;
        let near = onsets
            .iter()
            .copied()
            .fold(f64::INFINITY, |best, onset| if (onset - ideal).abs() < (best - ideal).abs() { onset } else { best });
        let at = if (near - ideal).abs() <= spacing * 0.4 { near } else { ideal };
        let previous = cuts.last().copied().unwrap_or(start);
        if at - previous >= MIN_SHOT && end - at >= MIN_SHOT {
            cuts.push(at);
        }
    }
    cuts
}

const FIRST_SHOT: &[(ShotKind, f64)] = &[
    (ShotKind::Wide, 3.0),
    (ShotKind::Close, 2.0),
    (ShotKind::Dutch, 1.5),
    (ShotKind::Void, 0.8),
    (ShotKind::Follow, 1.5),
];
const MIDDLE_SHOT: &[(ShotKind, f64)] = &[
    (ShotKind::Close, 3.0),
    (ShotKind::Follow, 2.0),
    (ShotKind::Macro, 2.0),
    (ShotKind::Dutch, 1.5),
    (ShotKind::Wide, 1.0),
    (ShotKind::Void, 0.6),
];
const INTERLUDE_SHOT: &[(ShotKind, f64)] = &[
    (ShotKind::Void, 3.0),
    (ShotKind::Macro, 2.0),
    (ShotKind::Pullback, 1.5),
    (ShotKind::Wide, 1.5),
    (ShotKind::Dutch, 1.0),
];

fn push_weight(weights: &mut Vec<(ShotKind, f64)>, kind: ShotKind, weight: f64) {
    if let Some(entry) = weights.iter_mut().find(|(key, _)| *key == kind) {
        entry.1 = weight;
    } else {
        weights.push((kind, weight));
    }
}

fn line_shots(
    context: &mut ShotContext,
    cue_start: f64,
    cue_end: f64,
    transition: Transition,
    line: &Line,
    pace: f64,
) -> Vec<Shot> {
    let duration = cue_end - cue_start;
    let count =
        (js_round(duration * pace * (if context.chorus { 1.25 } else { 1.0 }) / 2.6) as i64).clamp(1, 7) as usize;
    let onsets: Vec<f64> = line
        .words
        .iter()
        .map(|word| word.start)
        .filter(|time| *time > cue_start + MIN_SHOT && *time < cue_end - MIN_SHOT)
        .collect();
    let mut edges = vec![cue_start];
    edges.extend(plan_cuts(cue_start, cue_end, count, &onsets));
    edges.push(cue_end);
    let mut shots = Vec::with_capacity(edges.len().saturating_sub(1));
    for index in 0..edges.len().saturating_sub(1) {
        let start = edges[index];
        let end = edges[index + 1];
        let last = index + 2 == edges.len();
        if index == 0 && transition == Transition::Smash {
            shots.push(make_shot(context, start, end, ShotKind::Pushin));
            continue;
        }
        let mut weights: Vec<(ShotKind, f64)> = if index == 0 { FIRST_SHOT.to_vec() } else { MIDDLE_SHOT.to_vec() };
        if last && index > 0 && end - start >= 1.4 {
            push_weight(&mut weights, ShotKind::Pullback, 5.0);
        }
        if context.chorus {
            let macro_weight =
                weights.iter().find(|(key, _)| *key == ShotKind::Macro).map_or(0.0, |(_, weight)| *weight) + 1.5;
            let dutch_weight =
                weights.iter().find(|(key, _)| *key == ShotKind::Dutch).map_or(0.0, |(_, weight)| *weight) + 1.0;
            push_weight(&mut weights, ShotKind::Macro, macro_weight);
            push_weight(&mut weights, ShotKind::Dutch, dutch_weight);
        }
        let avoid = context.last_kind;
        let kind = pick_shot_kind(&mut context.rng, &weights, avoid);
        shots.push(make_shot(context, start, end, kind));
    }
    shots
}

fn interlude_shots(context: &mut ShotContext, start: f64, end: f64, pace: f64) -> Vec<Shot> {
    let mut shots = Vec::new();
    let mut at = start;
    while end - at > 0.01 {
        let length = context.rng.span(4.5, 8.0) / pace;
        let next = if end - (at + length) < 2.5 { end } else { at + length };
        let avoid = context.last_kind;
        let kind = pick_shot_kind(&mut context.rng, INTERLUDE_SHOT, avoid);
        shots.push(make_shot(context, at, next, kind));
        at = next;
        if shots.len() > 100_000 {
            break;
        }
    }
    shots
}

fn sung_lines(lines: &[Line]) -> Vec<(usize, &Line)> {
    let mut entries: Vec<(usize, &Line)> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.start.is_finite() && line.text.chars().any(char::is_alphanumeric))
        .collect();
    entries.sort_by(|(left_index, left), (right_index, right)| {
        left.start
            .partial_cmp(&right.start)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left_index.cmp(right_index))
    });
    let mut kept: Vec<(usize, &Line)> = Vec::new();
    for entry in entries {
        let keep = kept.is_empty()
            || entry.1.start - kept.last().map_or(entry.1.start, |(_, previous)| previous.start) >= SAME_ONSET;
        if keep {
            kept.push(entry);
        }
    }
    kept
}

pub fn compile(lines: &[Line], options: &ProgramOptions<'_>) -> Program {
    let mut compose_rng = Rng::new(&format!("metaphor:{}:compose", options.seed));
    let mut transition_rng = Rng::new(&format!("metaphor:{}:transition", options.seed));
    let mut split_rng = Rng::new(&format!("metaphor:{}:split", options.seed));
    let pace = options.cut_pace * intensity_pace(options.intensity);
    let mut context = ShotContext {
        rng: Rng::new(&format!("metaphor:{}", options.seed)),
        negative: options.negative,
        chorus: false,
        inverted: 0,
        last_kind: None,
        last_angle: -1.0,
    };
    let mut cues: Vec<Cue> = Vec::new();
    let title = options.title.trim();

    let push_interlude_cue = |cues: &mut Vec<Cue>,
                              context: &mut ShotContext,
                              transition_rng: &mut Rng,
                              start: f64,
                              end: f64,
                              text: String,
                              loop_len: f64| {
        context.chorus = false;
        let shots_end = if loop_len > 0.0 { start + loop_len } else { end };
        let shots = interlude_shots(context, start, shots_end, pace);
        let transition =
            if cues.is_empty() { Transition::Cut } else { pick_transition(transition_rng, options.transitions, false) };
        cues.push(Cue {
            line_index: -1,
            start,
            end,
            sing_start: start,
            sing_end: end,
            composition: Composition::Block,
            shots,
            transition,
            chorus: false,
            text,
            loop_len,
        });
    };

    let push_interlude = |cues: &mut Vec<Cue>,
                          context: &mut ShotContext,
                          transition_rng: &mut Rng,
                          split_rng: &mut Rng,
                          start: f64,
                          end: f64,
                          text: &str| {
        let endless = !end.is_finite();
        let stop = if endless { start + INTERLUDE_HORIZON } else { end };
        let length = stop - start;
        let count = if length > INTERLUDE_SPLIT { js_round(length / INTERLUDE_SEGMENT).max(1.0) as usize } else { 1 };
        let mut from = start;
        for index in 1..=count {
            let to = if index == count {
                stop
            } else {
                start + (length * index as f64) / count as f64 + (split_rng.next() - 0.5) * 6.0
            };
            push_interlude_cue(
                cues,
                context,
                transition_rng,
                from,
                to,
                if index == 1 { text.to_owned() } else { String::new() },
                0.0,
            );
            from = to;
        }
        if endless {
            push_interlude_cue(cues, context, transition_rng, stop, f64::INFINITY, String::new(), LOOP_SECONDS);
        }
    };

    let sung = sung_lines(lines);
    if sung.is_empty() {
        push_interlude(&mut cues, &mut context, &mut transition_rng, &mut split_rng, 0.0, f64::INFINITY, title);
        return Program { cues };
    }

    let mut cursor = 0.0_f64;
    let mut composition: Option<Composition> = None;
    for (order, entry) in sung.iter().enumerate() {
        let (line_index, line) = *entry;
        let begin = cursor.max(line.start - METAPHOR_PREROLL);
        if begin - cursor >= INTERLUDE_MIN || (order == 0 && begin - cursor >= 1.2) {
            let text = if order == 0 { title } else { "" };
            push_interlude(&mut cues, &mut context, &mut transition_rng, &mut split_rng, cursor, begin, text);
            cursor = begin;
        }
        let start = cursor;
        let next = sung.get(order + 1).map(|(_, next_line)| *next_line);
        let sing_end = if line.end.is_finite() { line.end.max(line.start + 0.2) } else { line.start + 0.2 };
        let hold = sing_end + METAPHOR_TAIL;
        let next_begin = next.map_or(f64::INFINITY, |next_line| next_line.start - METAPHOR_PREROLL);
        let end = if next_begin - hold >= INTERLUDE_MIN { hold } else { next_begin.max(start) };
        if end - start < MIN_CUE {
            continue;
        }
        let chorus = line.is_chorus;
        let transition = if cues.is_empty() {
            Transition::Cut
        } else {
            pick_transition(&mut transition_rng, options.transitions, chorus && !context.chorus)
        };
        context.chorus = chorus;
        composition = Some(pick_composition(&mut compose_rng, &line.text, composition));
        let shots = line_shots(&mut context, start, end, transition, line, pace);
        cues.push(Cue {
            line_index: line_index as i64,
            start,
            end,
            sing_start: line.start,
            sing_end,
            composition: composition.unwrap_or(Composition::Block),
            shots,
            transition,
            chorus,
            text: String::new(),
            loop_len: 0.0,
        });
        cursor = end;
    }
    push_interlude(&mut cues, &mut context, &mut transition_rng, &mut split_rng, cursor, f64::INFINITY, "");
    Program { cues }
}

/// Index of the cue at `time`, before the first cue falling on the first.
pub fn find_cue(program: &Program, time: f64) -> usize {
    let cues = &program.cues;
    if cues.is_empty() {
        return 0;
    }
    let mut low = 0usize;
    let mut high = cues.len() - 1;
    while low < high {
        let middle = (low + high + 1) >> 1;
        if cues.get(middle).is_some_and(|cue| cue.start <= time) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// Cue-local time: looped cues wrap around their loop length.
pub fn resolve_cue_time(cue: &Cue, time: f64) -> f64 {
    if cue.loop_len > 0.0 { cue.start + (time - cue.start).rem_euclid(cue.loop_len) } else { time }
}

/// The shot containing `cue_time`.
pub fn find_shot(cue: &Cue, cue_time: f64) -> Option<&Shot> {
    if cue.shots.is_empty() {
        return None;
    }
    for shot in cue.shots.iter().skip(1).rev() {
        if shot.start <= cue_time {
            return Some(shot);
        }
    }
    cue.shots.first()
}

#[cfg(test)]
mod tests {
    use super::*;
    use folia_core::Word;

    fn line(text: &str, start: f64, end: f64, chorus: bool) -> Line {
        let parts: Vec<&str> = text.split_whitespace().collect();
        let share = (end - start) / parts.len().max(1) as f64;
        Line {
            text: text.to_owned(),
            start,
            end,
            is_chorus: chorus,
            words: parts
                .into_iter()
                .enumerate()
                .map(|(index, word)| Word {
                    text: word.to_owned(),
                    start: start + index as f64 * share,
                    end: start + (index + 1) as f64 * share,
                })
                .collect(),
            ..Line::default()
        }
    }

    fn options<'a>(seed: &'a str, title: &'a str) -> ProgramOptions<'a> {
        ProgramOptions {
            seed,
            title,
            cut_pace: 1.0,
            negative: true,
            transitions: true,
            intensity: AnimationIntensity::Normal,
        }
    }

    #[test]
    fn cues_follow_the_song_and_end_with_a_loopable_interlude() {
        let lines = vec![line("alpha beta", 3.0, 4.0, false), line("gamma delta", 7.0, 9.0, true)];
        let program = compile(&lines, &options("metaphor-test", "Song"));
        assert!(program.cues.len() >= 3);
        let first = &program.cues[0];
        assert_eq!(first.line_index, -1);
        assert_eq!(first.text, "Song");
        let lyric: Vec<&Cue> = program.cues.iter().filter(|cue| cue.line_index >= 0).collect();
        assert_eq!(lyric.len(), 2);
        assert_eq!(lyric[0].sing_start, 3.0);
        assert!(lyric[1].chorus);
        assert!(lyric.iter().all(|cue| !cue.shots.is_empty()));
        let last = program.cues.last().unwrap_or(first);
        assert_eq!(last.loop_len, LOOP_SECONDS);
        assert!(last.end.is_infinite());
    }

    #[test]
    fn empty_song_is_one_endless_interlude_with_the_title() {
        let program = compile(&[], &options("nothing", "Pure Music"));
        assert!(program.cues.len() > 2);
        assert_eq!(program.cues[0].text, "Pure Music");
        let last = program.cues.last().unwrap_or(&program.cues[0]);
        assert_eq!(last.loop_len, LOOP_SECONDS);
        assert!(last.end.is_infinite());
    }

    #[test]
    fn cue_time_wraps_only_for_looped_cues() {
        let cue = Cue {
            line_index: -1,
            start: 10.0,
            end: f64::INFINITY,
            sing_start: 10.0,
            sing_end: f64::INFINITY,
            composition: Composition::Block,
            shots: Vec::new(),
            transition: Transition::Cut,
            chorus: false,
            text: String::new(),
            loop_len: 48.0,
        };
        assert!((resolve_cue_time(&cue, 10.0) - 10.0).abs() < 1e-12);
        assert!((resolve_cue_time(&cue, 59.0) - 11.0).abs() < 1e-12);
        let mut plain = cue.clone();
        plain.loop_len = 0.0;
        plain.end = 20.0;
        assert_eq!(resolve_cue_time(&plain, 15.0), 15.0);
    }
}
