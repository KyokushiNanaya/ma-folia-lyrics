// The character's reaction to music and lyrics, ported from upstream `tune/mood.ts`.
// With the display's silent audio input (`signal = false`, no beat list) it produces the same
// idle/waving behaviour as the original's no-analyser path, while the full state machine stays intact.

use std::collections::HashMap;

use folia_core::Line;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

use super::grid::js_round;
use super::stage::Act;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arms {
    Down,
    Wave,
    Point,
    Up,
    Mouth,
    Eyes,
    Head,
    Hold,
    Chest,
    Out,
    Low,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyes {
    Auto,
    Closed,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoodKind {
    Idle,
    Nod,
    Step,
    Jump,
    Wave,
    Sit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    pub air: i32,
    pub dip: i32,
    pub low: i32,
    pub step: i32,
    pub arms: Arms,
    pub side: i32,
    pub up: bool,
    pub halt: bool,
    pub eyes: Eyes,
    pub gaze: Option<i32>,
    pub mouth: bool,
    pub kick: i32,
    pub flip: bool,
}

pub const REST: Pose = Pose {
    air: 0,
    dip: 0,
    low: 0,
    step: 0,
    arms: Arms::Down,
    side: 0,
    up: false,
    halt: false,
    eyes: Eyes::Auto,
    gaze: None,
    mouth: false,
    kick: 0,
    flip: false,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub hook: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeatMark {
    pub t: f64,
    pub downbeat: bool,
}

#[derive(Clone, Copy)]
pub struct Hearing<'a> {
    pub now: f64,
    pub dt: f64,
    pub power: f64,
    pub bass: f64,
    pub signal: bool,
    pub beats: Option<&'a [BeatMark]>,
    pub heard: f64,
    pub lift: f64,
    pub calm: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct MoodFrame {
    pub pose: Pose,
    pub beat: f64,
    pub hold: bool,
    pub kind: MoodKind,
}

fn cue_key(line: &Line) -> String {
    line.text
        .to_lowercase()
        .chars()
        .filter(|c| {
            !c.is_whitespace()
                && !matches!(
                    c.general_category_group(),
                    GeneralCategoryGroup::Punctuation | GeneralCategoryGroup::Symbol
                )
        })
        .collect()
}

/// The sung lines, each marked `hook` when its words come back elsewhere in the song.
pub fn lyric_cues(lines: &[Line]) -> Vec<Cue> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in lines {
        let key = cue_key(line);
        if key.len() >= 2 {
            *counts.entry(key).or_default() += 1;
        }
    }
    let mut cues: Vec<Cue> = lines
        .iter()
        .filter(|line| !cue_key(line).is_empty() && line.end > line.start)
        .map(|line| {
            let key = cue_key(line);
            Cue { start: line.start, end: line.end, hook: counts.get(&key).copied().unwrap_or(0) >= 2 }
        })
        .collect();
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    cues
}

const FREE: [Act; 2] = [Act::Listen, Act::Look];
const MIN_HOLD: f64 = 1.5;
const CROUCH: f64 = 0.16;
const LOOK_UP: f64 = 1.2;
const POINT: f64 = 1.6;
const BREAK: f64 = 4.5;
const MAX_HOLD: f64 = 12.0;

fn ease(value: f64, target: f64, dt: f64, tau: f64) -> f64 {
    value + (target - value) * (1.0 - (-dt / tau).exp())
}

fn last_beat_at_or_before(beats: &[BeatMark], time: f64) -> i32 {
    let mut lo = 0usize;
    let mut hi = beats.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if beats[mid].t <= time {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo as i32 - 1
}

fn last_cue_at_or_before(cues: &[Cue], time: f64) -> i32 {
    let mut lo = 0usize;
    let mut hi = cues.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if cues[mid].start <= time {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo as i32 - 1
}

pub struct MoodState {
    fast: f64,
    mean: f64,
    heard_for: f64,
    bass_last: f64,
    bass_rise: f64,
    bass_slow: f64,
    quiet_for: f64,
    quiet: bool,
    loud_for: f64,
    soft_for: f64,
    hype: bool,
    beat_index: i64,
    beat_at: f64,
    period: f64,
    down: bool,
    onsets: Vec<f64>,
    last_now: f64,
    mood: MoodKind,
    since: f64,
    low: i32,
    low_since: f64,
    jump_at: f64,
    jump_for: f64,
    hold_for: f64,
}

impl Default for MoodState {
    fn default() -> Self {
        Self::new()
    }
}

impl MoodState {
    pub fn new() -> Self {
        Self {
            fast: 0.0,
            mean: 0.0,
            heard_for: 0.0,
            bass_last: 0.0,
            bass_rise: 0.0,
            bass_slow: 0.0,
            quiet_for: 0.0,
            quiet: false,
            loud_for: 0.0,
            soft_for: 0.0,
            hype: false,
            beat_index: -1,
            beat_at: f64::NEG_INFINITY,
            period: 0.5,
            down: false,
            onsets: Vec::new(),
            last_now: f64::NEG_INFINITY,
            mood: MoodKind::Idle,
            since: 0.0,
            low: 0,
            low_since: 0.0,
            jump_at: f64::NEG_INFINITY,
            jump_for: 0.4,
            hold_for: 0.0,
        }
    }

    fn restart(&mut self) {
        self.down = false;
        self.beat_index = -1;
        self.beat_at = f64::NEG_INFINITY;
        self.period = 0.5;
        self.onsets.clear();
        self.mood = MoodKind::Idle;
        self.since = 0.0;
        self.hold_for = 0.0;
        self.jump_at = f64::NEG_INFINITY;
    }

    pub fn reset(&mut self) {
        self.low = 0;
        self.low_since = 0.0;
        self.fast = 0.0;
        self.mean = 0.0;
        self.heard_for = 0.0;
        self.bass_last = 0.0;
        self.bass_rise = 0.0;
        self.bass_slow = 0.0;
        self.quiet_for = 0.0;
        self.loud_for = 0.0;
        self.soft_for = 0.0;
        self.quiet = false;
        self.hype = false;
        self.restart();
        self.last_now = f64::NEG_INFINITY;
    }

    fn hear_beat(&mut self, h: &Hearing<'_>) -> bool {
        if let Some(beats) = h.beats.filter(|beats| beats.len() > 1) {
            let i = last_beat_at_or_before(beats, h.heard);
            if i < 0 {
                return false;
            }
            let index = i as usize;
            let next = &beats[(index + 1).min(beats.len() - 1)];
            let delta = if next.t > beats[index].t { next.t - beats[index].t } else { self.period };
            self.period = delta.clamp(0.25, 1.2);
            let fresh = i64::from(i) != self.beat_index;
            self.beat_index = i64::from(i);
            self.beat_at = beats[index].t;
            self.down = beats[index].downbeat;
            return fresh;
        }
        if self.bass_rise > (24.0_f64).max(self.bass_slow * 0.25) && h.now - self.beat_at > 0.28 && h.power > 8.0 {
            if self.beat_at > f64::NEG_INFINITY && h.now - self.beat_at < 1.5 {
                let mut kept: Vec<f64> =
                    self.onsets.iter().rev().take(7).copied().collect::<Vec<_>>().into_iter().rev().collect();
                kept.push(h.now - self.beat_at);
                self.onsets = kept;
            }
            let mut sorted = self.onsets.clone();
            sorted.sort_by(f64::total_cmp);
            if sorted.len() >= 3 {
                self.period = sorted[sorted.len() / 2].clamp(0.3, 1.2);
            }
            self.beat_index += 1;
            self.beat_at = h.now;
            self.down = self.beat_index % 2 == 0;
            return true;
        }
        false
    }

    fn choose(&self, h: &Hearing<'_>, cues: &[Cue], line: Option<&Cue>, line_index: i32) -> MoodKind {
        let before = last_cue_at_or_before(cues, h.now);
        let next = cues.get((before + 1) as usize);
        let at = if line.is_some() { before - 1 } else { before };
        let previous = if at >= 0 { cues.get(at as usize) } else { None };
        let gap = !cues.is_empty()
            && line.is_none()
            && next.is_none_or(|next| next.start - h.now > BREAK)
            && previous.is_none_or(|previous| h.now - previous.end > 1.0);
        if self.quiet || (gap && !self.hype) {
            return MoodKind::Sit;
        }
        if self.hype {
            return if h.calm || h.lift <= 0.0 { MoodKind::Step } else { MoodKind::Jump };
        }
        if let Some(cue) = line
            && cue.hook
        {
            return if h.calm { MoodKind::Nod } else { MoodKind::Wave };
        }
        if self.fast > 20.0 {
            return if self.fast > self.mean * 0.9 { MoodKind::Step } else { MoodKind::Nod };
        }
        let _ = line_index;
        MoodKind::Idle
    }

    pub fn step(&mut self, h: &Hearing<'_>, cues: &[Cue], act: Act) -> MoodFrame {
        let dt = h.dt.clamp(0.0, 0.25);
        if h.now < self.last_now - 0.5 || h.now > self.last_now + 3.0 {
            self.restart();
        }
        self.last_now = h.now;
        let power = if h.signal { h.power } else { 0.0 };
        let bass = if h.signal { h.bass } else { 0.0 };
        self.fast = ease(self.fast, power, dt, 0.3);
        if h.signal {
            self.heard_for += dt;
        }
        self.mean = if h.signal { ease(self.mean, power, dt, self.heard_for.clamp(0.5, 20.0)) } else { self.mean };
        self.bass_slow = ease(self.bass_slow, bass, dt, 0.45);
        self.bass_rise = if dt > 0.0 { bass - self.bass_last } else { 0.0 };
        self.bass_last = bass;
        if h.signal && self.fast < (6.0_f64).max(self.mean * 0.3) {
            self.quiet_for += dt;
        } else {
            self.quiet_for = 0.0;
        }
        if self.quiet_for > 1.2 {
            self.quiet = true;
        } else if !h.signal || self.fast > (10.0_f64).max(self.mean * 0.45) {
            self.quiet = false;
        }
        if self.fast > (60.0_f64).max(self.mean * 1.18) {
            self.loud_for += dt;
        } else {
            self.loud_for = 0.0;
        }
        if self.fast < self.mean * 1.02 {
            self.soft_for += dt;
        } else {
            self.soft_for = 0.0;
        }
        if self.loud_for > 1.0 {
            self.hype = true;
        } else if self.soft_for > 1.5 {
            self.hype = false;
        }
        let fresh = self.hear_beat(h);
        let clock = if h.beats.is_some_and(|beats| beats.len() > 1) { h.heard } else { h.now };
        let phase =
            if self.beat_at > f64::NEG_INFINITY { ((clock - self.beat_at) / self.period).clamp(0.0, 1.0) } else { 0.0 };
        let beat = self.beat_index.max(0) as f64 + phase;
        let i = last_cue_at_or_before(cues, h.now);
        let line = if i >= 0 && h.now < cues[i as usize].end { Some(&cues[i as usize]) } else { None };
        let age = line.map_or(f64::INFINITY, |line| h.now - line.start);
        let up = age < LOOK_UP;

        self.since += dt;
        let want = self.choose(h, cues, line, i);
        let on_beat = fresh || self.beat_at == f64::NEG_INFINITY || clock - self.beat_at > 1.2;
        let airborne = clock - self.jump_at >= 0.0 && clock - self.jump_at < self.jump_for;
        if want != self.mood && self.since >= MIN_HOLD && on_beat && !airborne {
            self.mood = want;
            self.since = 0.0;
        }
        let target = if self.mood == MoodKind::Sit { 2 } else { 0 };
        self.low_since += dt;
        if self.low != target && self.low_since >= CROUCH {
            self.low += (target - self.low).signum();
            self.low_since = 0.0;
        }
        if self.mood == MoodKind::Jump && fresh && (self.down || h.beats.is_none()) && self.low == 0 {
            self.jump_at = clock;
            self.jump_for = 0.45_f64.min(self.period * 0.85);
        }
        let flight = (clock - self.jump_at) / self.jump_for;
        let height = (3.0 * h.lift).round().clamp(1.0, 5.0);
        let air = if (0.0..1.0).contains(&flight) { js_round(height * 4.0 * flight * (1.0 - flight)) } else { 0 };
        let next_down = h.beats.is_some() && self.mood == MoodKind::Jump && phase > 0.8;
        let landing = flight >= 1.0 && flight < 1.0 + CROUCH / self.jump_for;
        let music = self.fast > 20.0 && !self.quiet;
        let dip = i32::from(music && self.mood != MoodKind::Sit && self.low == 0 && phase < 0.3);
        if act != Act::Walk || !self.quiet {
            self.hold_for = 0.0;
        }

        if !FREE.contains(&act) {
            let jumping = act == Act::Guitar && self.mood == MoodKind::Jump;
            let hold = if act == Act::Walk && self.quiet {
                self.hold_for += dt;
                self.hold_for < MAX_HOLD
            } else {
                false
            };
            return MoodFrame {
                pose: Pose {
                    up,
                    dip: if act == Act::Walk || act == Act::Type { 0 } else { dip },
                    air: if jumping { air } else { 0 },
                    halt: hold,
                    ..REST
                },
                beat,
                hold,
                kind: self.mood,
            };
        }

        let pointing = line.is_some()
            && age < POINT
            && (i == 0
                || cues[(i - 1) as usize].end < line.map_or(f64::NEG_INFINITY, |l| l.start) - 3.0
                || (line.is_some_and(|l| l.hook) && !cues[(i - 1) as usize].hook));
        let pose = Pose {
            air: if self.mood == MoodKind::Jump { air } else { 0 },
            dip: if self.mood == MoodKind::Nod || self.mood == MoodKind::Wave { dip } else { 0 },
            low: if self.low > 0 {
                self.low
            } else if self.mood == MoodKind::Jump && (next_down || landing) {
                1
            } else {
                0
            },
            step: if self.mood == MoodKind::Step && self.low == 0 && phase < 0.5 {
                if (beat.floor() as i64) % 2 != 0 { 1 } else { 3 }
            } else {
                0
            },
            arms: if self.low == 2 {
                Arms::Down
            } else if pointing && self.mood != MoodKind::Jump {
                Arms::Point
            } else if self.mood == MoodKind::Wave {
                Arms::Wave
            } else {
                Arms::Down
            },
            side: ((beat.floor() as i64) % 2) as i32,
            up: up || pointing,
            halt: false,
            eyes: Eyes::Auto,
            gaze: None,
            mouth: false,
            kick: 0,
            flip: false,
        };
        MoodFrame { pose, beat, hold: false, kind: self.mood }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, start: f64, end: f64) -> Line {
        Line { text: text.to_owned(), start, end, ..Line::default() }
    }

    #[test]
    fn repeated_lines_are_hooks() {
        let cues = lyric_cues(&[line("Hello!", 1.0, 2.0), line("different", 3.0, 4.0), line("hello", 5.0, 6.0)]);
        assert!(cues[0].hook);
        assert!(!cues[1].hook);
        assert!(cues[2].hook);
    }

    #[test]
    fn silent_input_waves_at_a_hook_and_never_jumps() {
        let mut mood = MoodState::new();
        let cues = vec![Cue { start: 0.0, end: 2.0, hook: false }, Cue { start: 2.0, end: 4.0, hook: true }];
        let mut frame = mood.step(
            &Hearing {
                now: 0.1,
                dt: 0.033,
                power: 0.0,
                bass: 0.0,
                signal: false,
                beats: None,
                heard: 0.1,
                lift: 1.0,
                calm: false,
            },
            &cues,
            Act::Listen,
        );
        assert_eq!(frame.kind, MoodKind::Idle);
        for step in 0..50 {
            let now = 2.0 + f64::from(step) * 0.033;
            frame = mood.step(
                &Hearing {
                    now,
                    dt: 0.033,
                    power: 0.0,
                    bass: 0.0,
                    signal: false,
                    beats: None,
                    heard: now,
                    lift: 1.0,
                    calm: false,
                },
                &cues,
                Act::Listen,
            );
        }
        assert_eq!(frame.kind, MoodKind::Wave);
        assert_eq!(frame.pose.arms, Arms::Wave);
        assert_eq!(frame.pose.air, 0);
    }
}
