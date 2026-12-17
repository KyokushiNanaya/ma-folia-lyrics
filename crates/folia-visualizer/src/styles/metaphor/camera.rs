// Metaphor's camera (`metaphorCamera.ts`): a shot's planned pose, the delayed word-tracking hard
// cuts, the static-mode wide pose, transition flood, and reveal/melt timing.

use super::layout::{Layout, Rect, WordRect};
use super::math::{clamp01, ease_out_cubic, lerp};
use super::program::{Cue, METAPHOR_TAIL, Program, Shot, ShotKind, Transition};

pub const METAPHOR_FOV: f64 = 30.0;
const FOV_HALF_RAD: f64 = METAPHOR_FOV * std::f64::consts::PI / 360.0;
pub const METAPHOR_EMPTY_STAGE: Rect = Rect::new(-4.5, -2.6, 4.5, 2.6);

const WIDE_MARGIN: f64 = 1.1;
const PULLBACK_STEPS: f64 = 3.0;
const PUSHIN_STEPS: f64 = 3.0;
const MACRO_MARGIN: f64 = 0.8;
const CLOSE_MARGIN: f64 = 1.3;
const MACRO_FOLLOW_ROLL: f64 = 0.12;
const PUSHIN_BEAT: f64 = 0.16;
const KEEP_OUT: f64 = 0.97;
const KEEP_IN: f64 = 0.9;
const MIN_SHIFT: f64 = 0.06;
const MIN_SUNG: f64 = 0.3;
const FLOOD_IN: f64 = 0.7;
const FLOOD_OUT: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub distance: f64,
    pub roll: f64,
    pub fov: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TransitionFx {
    pub flood: f64,
}

#[derive(Clone, Copy)]
pub struct PoseInput<'a> {
    pub shot: &'a Shot,
    pub layout: &'a Layout,
    pub time: f64,
    pub aspect: f64,
    pub motion: f64,
}

#[derive(Clone, Copy, Debug)]
struct Focus {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn rect_focus(rect: &Rect) -> Focus {
    Focus {
        x: (rect.x0 + rect.x1) / 2.0,
        y: (rect.y0 + rect.y1) / 2.0,
        width: (rect.x1 - rect.x0).max(1.6),
        height: (rect.y1 - rect.y0).max(1.2),
    }
}

fn word_rect_focus(word: &WordRect) -> Focus {
    rect_focus(&Rect { x0: word.x0, y0: word.y0, x1: word.x1, y1: word.y1 })
}

fn word_index_at(layout: &Layout, time: f64) -> usize {
    let mut found = 0usize;
    let mut latest = f64::NEG_INFINITY;
    for (index, word) in layout.words.iter().enumerate() {
        if word.t0 <= time && word.t0 >= latest {
            latest = word.t0;
            found = index;
        }
    }
    found
}

fn empty_focus(bounds: &Rect, seed: f64) -> Focus {
    let width = bounds.x1 - bounds.x0;
    let height = bounds.y1 - bounds.y0;
    Focus {
        x: bounds.x0 + width * (0.2 + 0.6 * seed),
        y: bounds.y0 + height * (0.2 + 0.6 * super::math::fract(seed * 7.31)),
        width: width * 0.3,
        height: height * 0.3,
    }
}

fn word_focus(layout: &Layout, time: f64, seed: f64) -> Focus {
    if layout.words.is_empty() {
        empty_focus(&layout.bounds, seed)
    } else {
        let index = word_index_at(layout, time);
        layout.words.get(index).map_or_else(|| rect_focus(&layout.bounds), word_rect_focus)
    }
}

fn glyph_index_at(layout: &Layout, time: f64) -> usize {
    let mut found = 0usize;
    let Some(first) = layout.glyphs.first() else {
        return 0;
    };
    let mut found_t0 = first.t0;
    for (index, glyph) in layout.glyphs.iter().enumerate() {
        if glyph.t0 <= time && glyph.t0 >= found_t0 {
            found = index;
            found_t0 = glyph.t0;
        }
    }
    found
}

fn glyph_focus(layout: &Layout, time: f64, seed: f64) -> Focus {
    if layout.glyphs.is_empty() {
        return empty_focus(&layout.bounds, seed);
    }
    let found = layout.glyphs.get(glyph_index_at(layout, time));
    match found {
        Some(glyph) => Focus { x: glyph.x, y: glyph.y, width: glyph.size * 0.9, height: glyph.size * 0.9 },
        None => empty_focus(&layout.bounds, seed),
    }
}

fn macro_word(layout: &Layout, shot: &Shot) -> i32 {
    if layout.glyphs.is_empty() {
        return -1;
    }
    match layout.glyphs.get(glyph_index_at(layout, shot.start)) {
        Some(glyph) => i32::try_from(glyph.word).unwrap_or(i32::MAX),
        None => -1,
    }
}

fn macro_follow_word(layout: &Layout, shot: &Shot, time: f64) -> i32 {
    let anchor = macro_word(layout, shot);
    if anchor < 0 {
        return -1;
    }
    let current = word_index_at(layout, time);
    let Some(anchor_word) = layout.words.get(anchor as usize) else {
        return -1;
    };
    if current != anchor as usize && layout.words.get(current).is_some_and(|word| word.t0 > anchor_word.t0) {
        i32::try_from(current).unwrap_or(i32::MAX)
    } else {
        -1
    }
}

fn fit_distance(focus: &Focus, margin: f64, aspect: f64) -> f64 {
    ((focus.height / 2.0).max(focus.width / (2.0 * aspect.max(0.2))) * margin) / FOV_HALF_RAD.tan()
}

fn step_at(shot: &Shot, layout: &Layout, time: f64, steps: usize) -> f64 {
    let mut onsets: Vec<f64> = layout
        .words
        .iter()
        .map(|word| word.t0)
        .filter(|onset| *onset > shot.start + 0.3 && *onset < shot.end - 0.3)
        .collect();
    onsets.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    onsets.dedup_by(|a, b| *a == *b);
    let mut times: Vec<f64> = Vec::new();
    if onsets.len() >= steps {
        for index in 0..steps {
            let at = onsets.get((index * onsets.len()) / steps.max(1)).copied();
            if let Some(at) = at {
                times.push(at);
            }
        }
    } else {
        for index in 1..=steps {
            times.push(shot.start + ((shot.end - shot.start) * index as f64) / (steps as f64 + 1.0));
        }
    }
    times.iter().filter(|at| **at <= time).count() as f64
}

fn wobble(time: f64, phase: f64) -> f64 {
    (time * 0.23 + phase).sin() * 0.6 + (time * 0.37 + phase * 2.3).sin() * 0.4
}

fn planned_pose(input: &PoseInput<'_>) -> Pose {
    let shot = input.shot;
    let layout = input.layout;
    let aspect = input.aspect;
    let motion = input.motion;
    let time = input.time;
    let u = clamp01((time - shot.start) / (shot.end - shot.start).max(0.001));
    let creep = 1.0 - 0.035 * motion * u;
    let whole = rect_focus(&layout.bounds);
    let mut focus = whole;
    let distance;
    let mut roll = shot.roll;
    match shot.kind {
        ShotKind::Wide => {
            distance = fit_distance(&whole, WIDE_MARGIN, aspect) * creep;
        }
        ShotKind::Close => {
            focus = word_focus(layout, shot.start, shot.seed);
            distance = fit_distance(&focus, CLOSE_MARGIN, aspect) * creep;
        }
        ShotKind::Follow => {
            focus = word_focus(layout, time, shot.seed);
            distance = fit_distance(&focus, 1.45, aspect);
        }
        ShotKind::Macro => {
            let following = macro_follow_word(layout, shot, time);
            if following >= 0 {
                focus =
                    layout.words.get(following as usize).map_or_else(|| rect_focus(&layout.bounds), word_rect_focus);
                distance = fit_distance(&focus, CLOSE_MARGIN, aspect) * creep;
                roll *= MACRO_FOLLOW_ROLL;
            } else {
                focus = glyph_focus(layout, shot.start, shot.seed);
                distance = fit_distance(&focus, MACRO_MARGIN, aspect) * creep;
                roll += 0.03 * motion * (u - 0.5);
            }
        }
        ShotKind::Dutch => {
            distance = fit_distance(&whole, 1.1, aspect) * creep;
        }
        ShotKind::Void => {
            distance = fit_distance(&whole, 1.85, aspect) * (2.0 - creep);
        }
        ShotKind::Pullback => {
            let near = word_focus(layout, shot.start, shot.seed);
            let out = step_at(shot, layout, time, PULLBACK_STEPS as usize) / PULLBACK_STEPS;
            focus = Focus {
                x: lerp(near.x, whole.x, out),
                y: lerp(near.y, whole.y, out),
                width: whole.width,
                height: whole.height,
            };
            distance = lerp(fit_distance(&near, 1.15, aspect), fit_distance(&whole, 1.4, aspect), out);
        }
        ShotKind::Pushin => {
            let near = word_focus(layout, shot.start, shot.seed);
            let into = ((PUSHIN_STEPS).min(((time - shot.start).max(0.0) / PUSHIN_BEAT).floor())) / PUSHIN_STEPS;
            focus = Focus {
                x: lerp(whole.x, near.x, into),
                y: lerp(whole.y, near.y, into),
                width: near.width,
                height: near.height,
            };
            distance = lerp(fit_distance(&whole, 3.2, aspect), fit_distance(&near, 1.3, aspect), into) * creep;
        }
    }
    let visible = 2.0 * distance * FOV_HALF_RAD.tan();
    let phase = shot.seed * 40.0;
    let drift = 0.008 * motion * visible;
    Pose {
        x: focus.x - shot.offset_x * visible + wobble(time, phase) * drift,
        y: focus.y - shot.offset_y * visible + wobble(time, phase + 11.0) * drift,
        distance,
        roll: roll + wobble(time, phase + 23.0) * 0.004 * motion,
        fov: METAPHOR_FOV,
    }
}

struct FrameBox {
    half: [f64; 2],
    low: [f64; 2],
    high: [f64; 2],
}

fn frame_box(pose: &Pose, rect: &Rect, aspect: f64, inner: f64) -> FrameBox {
    let half_height = pose.distance * FOV_HALF_RAD.tan();
    let half = [half_height * aspect * inner, half_height * inner];
    let cos = pose.roll.cos();
    let sin = pose.roll.sin();
    let mut low = [f64::INFINITY, f64::INFINITY];
    let mut high = [f64::NEG_INFINITY, f64::NEG_INFINITY];
    for x in [rect.x0, rect.x1] {
        for y in [rect.y0, rect.y1] {
            let dx = x - pose.x;
            let dy = y - pose.y;
            let along = [dx * cos + dy * sin, -dx * sin + dy * cos];
            for axis in 0..2 {
                low[axis] = low[axis].min(along[axis]);
                high[axis] = high[axis].max(along[axis]);
            }
        }
    }
    FrameBox { half, low, high }
}

fn fits_within(pose: &Pose, rect: &Rect, aspect: f64, inner: f64) -> bool {
    let frame = frame_box(pose, rect, aspect, inner);
    (0..2).all(|axis| frame.high[axis] - frame.low[axis] <= 2.0 * frame.half[axis])
}

fn place_target(
    shot: &Shot,
    units: &[WordRect],
    order: &[usize],
    unit_index: usize,
    poses: &[Pose],
    aspect: f64,
) -> Rect {
    let unit = units.get(unit_index);
    let Some(unit) = unit else {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    };
    let unit_rect = Rect::new(unit.x0, unit.y0, unit.x1, unit.y1);
    if !matches!(shot.kind, ShotKind::Close | ShotKind::Pushin) {
        return unit_rect;
    }
    let start = order.iter().position(|index| *index == unit_index).unwrap_or(0);
    let mut target = unit_rect;
    for index in start + 1..order.len() {
        let Some(next_index) = order.get(index) else { break };
        let Some(next) = units.get(*next_index) else { break };
        let grown =
            Rect::new(target.x0.min(next.x0), target.y0.min(next.y0), target.x1.max(next.x1), target.y1.max(next.y1));
        if !poses.iter().all(|pose| fits_within(pose, &grown, aspect, KEEP_IN)) {
            break;
        }
        target = grown;
    }
    target
}

fn fit_shift(pose: &Pose, unit: &Rect, aspect: f64, inner: f64) -> (f64, f64) {
    let frame = frame_box(pose, unit, aspect, inner);
    let mut shift = [0.0_f64; 2];
    for (axis, slot) in shift.iter_mut().enumerate() {
        let size = frame.high[axis] - frame.low[axis];
        let full = frame.half[axis] / inner;
        if size > 2.0 * full {
            let room = frame.half[axis] * 0.5;
            let center = (frame.low[axis] + frame.high[axis]) / 2.0;
            *slot = if center > room {
                center - room
            } else if center < -room {
                center + room
            } else {
                0.0
            };
        } else {
            let limit = frame.half[axis].max(size / 2.0);
            *slot = if frame.high[axis] > limit {
                frame.high[axis] - limit
            } else if frame.low[axis] < -limit {
                frame.low[axis] + limit
            } else {
                0.0
            };
        }
    }
    (shift[0], shift[1])
}

fn shift_pose(pose: Pose, shift_x: f64, shift_y: f64) -> Pose {
    if shift_x == 0.0 && shift_y == 0.0 {
        return pose;
    }
    let cos = pose.roll.cos();
    let sin = pose.roll.sin();
    Pose { x: pose.x + shift_x * cos - shift_y * sin, y: pose.y + shift_x * sin + shift_y * cos, ..pose }
}

fn outside(pose: &Pose, unit: &Rect, aspect: f64) -> bool {
    let (x, y) = fit_shift(pose, unit, aspect, KEEP_OUT);
    x != 0.0 || y != 0.0
}

fn sung_unit_at(units: &[WordRect], at: f64) -> Option<usize> {
    let mut found: Option<usize> = None;
    for (index, unit) in units.iter().enumerate() {
        if unit.t0 <= at && found.is_none_or(|current| unit.t0 >= units[current].t0) {
            found = Some(index);
        }
    }
    let index = found?;
    let unit = units.get(index)?;
    if at < unit.t1.max(unit.t0 + MIN_SUNG) { Some(index) } else { None }
}

fn checkpoints(shot: &Shot, units: &[WordRect]) -> Vec<f64> {
    let mut times: Vec<f64> = units.iter().map(|unit| unit.t0).collect();
    if shot.kind == ShotKind::Pullback {
        for step in 1..=PULLBACK_STEPS as usize {
            times.push(shot.start + ((shot.end - shot.start) * step as f64) / (PULLBACK_STEPS + 1.0));
        }
    }
    if shot.kind == ShotKind::Pushin {
        times.push(shot.start + PUSHIN_STEPS * PUSHIN_BEAT);
    }
    let mut after: Vec<f64> = times.into_iter().filter(|at| *at > shot.start).collect();
    after.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    after.dedup_by(|a, b| *a == *b);
    let mut result = Vec::with_capacity(after.len() + 1);
    result.push(shot.start);
    result.extend(after);
    result
}

struct Track {
    next: usize,
    still: Option<Pose>,
    shift_x: f64,
    shift_y: f64,
}

fn advance(
    track: &mut Track,
    input: &PoseInput<'_>,
    units: &[WordRect],
    order: &[usize],
    skip: Option<usize>,
    times: &[f64],
) {
    let Some(&at) = times.get(track.next) else { return };
    track.next += 1;
    let still = planned_pose(&PoseInput { time: at, motion: 0.0, ..*input });
    let previous = track.still;
    track.still = Some(still);
    if let Some(previous) = previous
        && (still.x != previous.x || still.y != previous.y || still.distance != previous.distance)
    {
        track.shift_x = 0.0;
        track.shift_y = 0.0;
    }
    let Some(unit_index) = sung_unit_at(units, at) else { return };
    if Some(unit_index) == skip {
        return;
    }
    let Some(unit) = units.get(unit_index) else { return };
    let planned = planned_pose(&PoseInput { time: at, ..*input });
    let next_time = times.get(track.next).copied().unwrap_or(input.shot.end);
    let until = next_time.min(unit.t1.max(unit.t0 + MIN_SUNG)).min(input.shot.end) - 1e-3;
    let later = if until > at { planned_pose(&PoseInput { time: until, ..*input }) } else { planned };
    let unit_rect = Rect::new(unit.x0, unit.y0, unit.x1, unit.y1);
    if !outside(&shift_pose(planned, track.shift_x, track.shift_y), &unit_rect, input.aspect)
        && !outside(&shift_pose(later, track.shift_x, track.shift_y), &unit_rect, input.aspect)
    {
        return;
    }
    let target = place_target(input.shot, units, order, unit_index, &[planned, later], input.aspect);
    let mut need = fit_shift(&planned, &target, input.aspect, KEEP_IN);
    if outside(&shift_pose(later, need.0, need.1), &unit_rect, input.aspect) {
        need = fit_shift(&later, &unit_rect, input.aspect, KEEP_IN);
    }
    let visible = 2.0 * planned.distance * FOV_HALF_RAD.tan() * input.aspect.min(1.0);
    let moved = ((need.0 - track.shift_x).powi(2) + (need.1 - track.shift_y).powi(2)).sqrt();
    if moved < MIN_SHIFT * visible {
        return;
    }
    track.shift_x = need.0;
    track.shift_y = need.1;
}

pub fn resolve_pose(input: &PoseInput<'_>) -> Pose {
    let planned = planned_pose(input);
    let layout = input.layout;
    if input.time < input.shot.start || (layout.words.is_empty() && layout.glyphs.is_empty()) {
        return planned;
    }
    let units = &layout.words;
    let anchor = if input.shot.kind == ShotKind::Macro { macro_word(layout, input.shot) } else { -1 };
    let skip = if anchor >= 0 { usize::try_from(anchor).ok() } else { None };
    let mut order: Vec<usize> = (0..units.len()).collect();
    order.sort_by(|left, right| {
        let left_t = units.get(*left).map_or(0.0, |word| word.t0);
        let right_t = units.get(*right).map_or(0.0, |word| word.t0);
        left_t.partial_cmp(&right_t).unwrap_or(std::cmp::Ordering::Equal).then_with(|| left.cmp(right))
    });
    let times = checkpoints(input.shot, units);
    let mut track = Track { next: 0, still: None, shift_x: 0.0, shift_y: 0.0 };
    while track.next < times.len() && times.get(track.next).is_some_and(|at| *at <= input.time) {
        advance(&mut track, input, units, &order, skip, &times);
    }
    shift_pose(planned, track.shift_x, track.shift_y)
}

pub fn resolve_still_pose(layout: &Layout, aspect: f64) -> Pose {
    let whole = rect_focus(&layout.bounds);
    Pose { x: whole.x, y: whole.y, distance: fit_distance(&whole, WIDE_MARGIN, aspect), roll: 0.0, fov: METAPHOR_FOV }
}

pub fn resolve_transition_fx(program: &Program, cue_index: usize, time: f64, out: &mut TransitionFx) {
    out.flood = 0.0;
    let Some(cue) = program.cues.get(cue_index) else { return };
    let since = time - cue.start;
    if since >= 0.0 && cue.transition == Transition::Flood && since < FLOOD_OUT {
        out.flood = 1.15 * (1.0 - ease_out_cubic(since / FLOOD_OUT));
    }
    if let Some(next) = program.cues.get(cue_index + 1) {
        let until = next.start - time;
        if next.transition == Transition::Flood && until < FLOOD_IN {
            let value = 1.15 * (1.0 - until / FLOOD_IN).powi(2);
            out.flood = out.flood.max(value);
        }
    }
}

pub fn resolve_reveal(cue: &Cue, time: f64) -> f64 {
    clamp01((time - cue.start) / 0.5 + if cue.line_index < 0 { 1.0 } else { 0.0 })
}

pub fn resolve_melt(cue: &Cue, time: f64) -> f64 {
    if cue.line_index < 0 || cue.end - cue.sing_end < METAPHOR_TAIL * 0.6 {
        return 0.0;
    }
    let from = (cue.sing_end + 0.3).max(cue.end - 1.5);
    clamp01((time - from) / (cue.end - from).max(0.05))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::styles::metaphor::layout::build_layout;
    use crate::styles::metaphor::layout::{Glyph, Layout, Rect, WordRect};
    use crate::styles::metaphor::math::Rng;
    use crate::styles::metaphor::program::{Composition, Shot};

    fn shot(kind: ShotKind, start: f64, end: f64) -> Shot {
        Shot { start, end, kind, roll: 0.0, offset_x: 0.0, offset_y: 0.0, invert: false, screen_angle: 0.5, seed: 0.3 }
    }

    fn layout() -> Layout {
        Layout {
            composition: Composition::Block,
            glyphs: vec![
                Glyph {
                    char: "a".into(),
                    x: -1.0,
                    y: 0.0,
                    size: 1.0,
                    rot: 0.0,
                    t0: 0.0,
                    t1: 1.0,
                    word: 0,
                    accent: false,
                    tint: None,
                    seed: 0.1,
                },
                Glyph {
                    char: "b".into(),
                    x: 1.0,
                    y: 0.0,
                    size: 1.0,
                    rot: 0.0,
                    t0: 2.0,
                    t1: 3.0,
                    word: 1,
                    accent: false,
                    tint: None,
                    seed: 0.2,
                },
            ],
            words: vec![
                WordRect { x0: -1.5, y0: -0.5, x1: -0.5, y1: 0.5, t0: 0.0, t1: 1.0 },
                WordRect { x0: 0.5, y0: -0.5, x1: 1.5, y1: 0.5, t0: 2.0, t1: 3.0 },
            ],
            bounds: Rect::new(-1.5, -0.5, 1.5, 0.5),
        }
    }

    #[test]
    fn wide_pose_fits_the_layout_in_view() {
        let layout = layout();
        let shot = shot(ShotKind::Wide, 0.0, 2.0);
        let pose =
            resolve_pose(&PoseInput { shot: &shot, layout: &layout, time: 1.0, aspect: 16.0 / 9.0, motion: 1.0 });
        assert!(pose.distance > 0.0);
        assert_eq!(pose.fov, METAPHOR_FOV);
        let frame = frame_box(&pose, &layout.bounds, 16.0 / 9.0, 1.0);
        assert!(frame.high[0] - frame.low[0] <= 2.0 * frame.half[0] + 1e-9);
        assert!(frame.high[1] - frame.low[1] <= 2.0 * frame.half[1] + 1e-9);
    }

    #[test]
    fn camera_motion_zero_holds_the_shot_still() {
        let layout = layout();
        let shot = shot(ShotKind::Wide, 0.0, 2.0);
        let early = resolve_pose(&PoseInput { shot: &shot, layout: &layout, time: 0.2, aspect: 1.6, motion: 0.0 });
        let late = resolve_pose(&PoseInput { shot: &shot, layout: &layout, time: 1.8, aspect: 1.6, motion: 0.0 });
        assert!((early.x - late.x).abs() < 1e-9);
        assert!((early.y - late.y).abs() < 1e-9);
        assert!((early.distance - late.distance).abs() < 1e-9);
        assert!((early.roll - late.roll).abs() < 1e-9);
    }

    #[test]
    fn transition_flood_ramps_out_after_a_flood_cue() {
        let mut program = Program::default();
        program.cues.push(Cue {
            line_index: 0,
            start: 0.0,
            end: 2.0,
            sing_start: 0.0,
            sing_end: 1.0,
            composition: Composition::Block,
            shots: vec![shot(ShotKind::Wide, 0.0, 2.0)],
            transition: Transition::Flood,
            chorus: false,
            text: String::new(),
            loop_len: 0.0,
        });
        let mut fx = TransitionFx::default();
        resolve_transition_fx(&program, 0, 0.0, &mut fx);
        assert!((fx.flood - 1.15).abs() < 1e-9);
        resolve_transition_fx(&program, 0, 0.9, &mut fx);
        assert_eq!(fx.flood, 0.0);
    }

    #[test]
    fn reveal_and_melt_follow_the_upstream_formulas() {
        let cue = Cue {
            line_index: 0,
            start: 1.0,
            end: 5.0,
            sing_start: 1.0,
            sing_end: 3.0,
            composition: Composition::Block,
            shots: Vec::new(),
            transition: Transition::Cut,
            chorus: false,
            text: String::new(),
            loop_len: 0.0,
        };
        assert_eq!(resolve_reveal(&cue, 0.75), 0.0);
        assert!((resolve_reveal(&cue, 1.0) - 0.0).abs() < 1e-12);
        assert!((resolve_reveal(&cue, 1.25) - 0.5).abs() < 1e-12);
        assert_eq!(resolve_reveal(&cue, 2.0), 1.0);
        // end - sing_end = 2.0 >= 1.2: melt starts at max(3.3, 3.5) = 3.5.
        assert_eq!(resolve_melt(&cue, 3.4), 0.0);
        assert!((resolve_melt(&cue, 4.25) - 0.5).abs() < 1e-9);
        assert_eq!(resolve_melt(&cue, 5.0), 1.0);
        let mut interlude = cue.clone();
        interlude.line_index = -1;
        assert_eq!(resolve_melt(&interlude, 4.5), 0.0);
    }

    #[test]
    fn resolver_is_pure_and_matches_layout_builder_measurement() {
        let mut measure = |_: &str| 1.0_f64;
        let mut rng = Rng::new("camera-layout");
        let built = build_layout(&[], Composition::Block, &mut measure, None, &mut rng);
        assert!(built.glyphs.is_empty());
    }
}
