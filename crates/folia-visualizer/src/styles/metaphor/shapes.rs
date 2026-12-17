// Metaphor's ink-field shapes, collisions and emitted glyph particles (`metaphorShapes.ts`).
// Positions are deterministic functions of playback time, never integrated.

use super::layout::{Glyph, Layout, Rect};
use super::math::{Rng, TAU, js_round};
use super::program::Cue;

pub const SHAPE_BLOB: u8 = 0;
pub const SHAPE_RING: u8 = 1;
pub const SHAPE_BAR: u8 = 2;
pub const SHAPE_ARC: u8 = 3;
pub const SHAPE_WAVE: u8 = 4;

pub const SHAPE_CAPACITY: usize = 1024;
pub const DYNAMIC_RESERVE: usize = 384;
pub const PLAN_LIMIT: usize = 80;
const MAX_FLOW: f64 = 2.0;
pub const COLLISION_APPROACH: f64 = 2.6;
pub const COLLISION_LIFE: f64 = 6.5;
const TRAIL_DOTS: usize = 5;
const TRAIL_GAP: f64 = 0.3;
const PAIR_LIFE: f64 = 3.6;

#[derive(Clone, Debug)]
pub struct Shape {
    pub shape: u8,
    pub x: f64,
    pub y: f64,
    pub sx: f64,
    pub sy: f64,
    pub param: f64,
    pub born: f64,
    pub rot: f64,
    pub ink: f64,
    pub tone: f64,
    pub accent: f64,
    pub amp_x: f64,
    pub amp_y: f64,
    pub w1: f64,
    pub w2: f64,
    pub p1: f64,
    pub p2: f64,
    pub parent: i32,
    pub orbit: f64,
    pub orbit_speed: f64,
    pub steady: bool,
    pub pulse: f64,
}

impl Shape {
    fn base(shape: u8) -> Self {
        Self {
            shape,
            x: 0.0,
            y: 0.0,
            sx: 1.0,
            sy: 1.0,
            param: 0.0,
            born: 0.0,
            rot: 0.0,
            ink: 0.0,
            tone: 0.0,
            accent: 0.0,
            amp_x: 0.0,
            amp_y: 0.0,
            w1: 0.0,
            w2: 0.0,
            p1: 0.0,
            p2: 0.0,
            parent: -1,
            orbit: 0.0,
            orbit_speed: 0.0,
            steady: false,
            pulse: 0.0,
        }
    }
}

/// An un-drifting, un-swelling shape (line art and backdrop elements).
pub fn static_shape(shape: u8) -> Shape {
    Shape::base(shape)
}

fn make_shape(rng: &mut Rng, shape: u8) -> Shape {
    // One drift cycle takes forty to a hundred seconds.
    let w1 = 0.06 + rng.next() * 0.1;
    let w2 = 0.06 + rng.next() * 0.1;
    let p1 = rng.next() * TAU;
    let p2 = rng.next() * TAU;
    Shape { w1, w2, p1, p2, ..Shape::base(shape) }
}

#[derive(Clone, Debug)]
pub struct ShapeInstance {
    pub shape: u8,
    pub x: f64,
    pub y: f64,
    pub sx: f64,
    pub sy: f64,
    pub rot: f64,
    pub ink: f64,
    pub tone: f64,
    pub accent: f64,
    pub param: f64,
}

fn put_instance(out: &mut Vec<ShapeInstance>, instance: ShapeInstance) {
    if out.len() < SHAPE_CAPACITY {
        out.push(instance);
    }
}

fn put_shape(
    out: &mut Vec<ShapeInstance>,
    shape: u8,
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
    rot: f64,
    ink: f64,
    tone: f64,
    accent: f64,
    param: f64,
) {
    put_instance(out, ShapeInstance { shape, x, y, sx, sy, rot, ink, tone, accent, param });
}

struct Stage {
    half_w: f64,
    half_h: f64,
    reach: f64,
}

fn stage_of(bounds: &Rect) -> Stage {
    let half_w = (bounds.x1 - bounds.x0) / 2.0;
    let half_h = (bounds.y1 - bounds.y0) / 2.0;
    Stage { half_w, half_h, reach: half_w.max(half_h).max(2.0) }
}

fn outside_point(stage: &Stage, rng: &mut Rng, pad: f64, far: f64) -> (f64, f64) {
    let angle = rng.next() * TAU;
    let cos = angle.cos();
    let sin = angle.sin();
    let edge = ((stage.half_w + pad) / cos.abs().max(0.001)).min((stage.half_h + pad) / sin.abs().max(0.001));
    let radius = edge + rng.next() * far;
    (cos * radius, sin * radius)
}

fn around(stage: &Stage, rng: &mut Rng, min: f64, max: f64) -> (f64, f64) {
    let angle = rng.next() * TAU;
    let radius = rng.span(min, max);
    (
        angle.cos() * radius * (stage.half_w / stage.reach + 0.6),
        angle.sin() * radius * (stage.half_h / stage.reach + 0.6),
    )
}

/// `planMetaphorShapes`: a cue's blobs, orbiting drops, accent blobs and rings.
pub fn plan_shapes(bounds: &Rect, rng: &mut Rng, amount: f64, interlude: bool) -> Vec<Shape> {
    let mut shapes: Vec<Shape> = Vec::new();
    let stage = stage_of(bounds);
    let half_w = stage.half_w;
    let half_h = stage.half_h;
    let reach = stage.reach;
    let scale = amount * if interlude { 1.5 } else { 1.0 };
    let count = |rng: &mut Rng, base: f64| -> usize {
        js_round(base * scale + rng.next() * 0.6 * 1.0_f64.min(scale)).max(0.0) as usize
    };

    for _ in 0..count(rng, 4.0) {
        let radius = rng.span(0.5, 1.4) * reach;
        let (x, y) = around(&stage, rng, reach * 0.5, reach * 2.4);
        let tone = rng.span(0.5, 1.0);
        let amp_x = rng.span(0.3, 1.2);
        let amp_y = rng.span(0.3, 1.0);
        let mut shape = make_shape(rng, SHAPE_BLOB);
        shape.x = x;
        shape.y = y;
        shape.sx = radius;
        shape.sy = radius;
        shape.tone = tone;
        shape.amp_x = amp_x;
        shape.amp_y = amp_y;
        shape.pulse = 0.5;
        shapes.push(shape);
    }

    let drops_count = if interlude { count(rng, 1.2).min(2) } else { count(rng, 3.0) };
    for _ in 0..drops_count {
        let radius = (if interlude { rng.span(0.1, 0.24) } else { rng.span(0.25, 0.7) }) * reach;
        let amp_x = rng.span(0.2, 0.9);
        let amp_y = rng.span(0.2, 0.8);
        let (x, y) = if interlude {
            around(&stage, rng, reach * 0.2, reach * 1.6)
        } else {
            outside_point(&stage, rng, radius * 1.4 + 0.2 + amp_x.max(amp_y) * MAX_FLOW, reach)
        };
        let parent = shapes.len() as i32;
        let mut shape = make_shape(rng, SHAPE_BLOB);
        shape.x = x;
        shape.y = y;
        shape.sx = radius;
        shape.sy = radius;
        shape.ink = 1.0;
        shape.tone = 0.6;
        shape.amp_x = amp_x;
        shape.amp_y = amp_y;
        shape.pulse = 1.0;
        shapes.push(shape);
        let drops = 2 + (rng.next() * 2.0).floor() as usize;
        for _ in 0..drops {
            let small = radius * rng.span(0.12, 0.3);
            let orbit = radius * rng.span(0.55, 0.85);
            let sign = if rng.next() < 0.5 { -1.0 } else { 1.0 };
            let orbit_speed = sign * rng.span(0.08, 0.22);
            let mut drop = make_shape(rng, SHAPE_BLOB);
            drop.sx = small;
            drop.sy = small;
            drop.ink = 1.0;
            drop.parent = parent;
            drop.orbit = orbit;
            drop.orbit_speed = orbit_speed;
            drop.pulse = 0.4;
            shapes.push(drop);
        }
    }

    if !interlude {
        for _ in 0..count(rng, 4.0) {
            let radius = rng.span(0.18, 0.45);
            let side = (rng.next() * 4.0).floor() as i32;
            let along = rng.span(-1.0, 1.0);
            let out = rng.span(0.35, 0.9);
            let x = if side < 2 { along * half_w } else { (if side == 2 { -1.0 } else { 1.0 }) * (half_w + out) };
            let y = if side < 2 { (if side == 0 { -1.0 } else { 1.0 }) * (half_h + out) } else { along * half_h };
            let amp_x = rng.span(0.1, 0.45);
            let amp_y = rng.span(0.1, 0.45);
            let mut shape = make_shape(rng, SHAPE_BLOB);
            shape.x = x;
            shape.y = y;
            shape.sx = radius;
            shape.sy = radius;
            shape.ink = 1.0;
            shape.amp_x = amp_x;
            shape.amp_y = amp_y;
            shape.pulse = 0.8;
            shapes.push(shape);
        }
    }

    for _ in 0..count(rng, 1.6) {
        let radius = rng.span(0.9, 1.5) * (half_w.min(half_h) * 0.9).clamp(0.45, 1.6);
        let x = rng.span(-0.9, 0.9) * half_w;
        let y = rng.span(-0.9, 0.9) * half_h;
        let amp_x = rng.span(0.3, 0.9) * 1.5_f64.min(half_w);
        let amp_y = rng.span(0.2, 0.6) * 1.5_f64.min(half_h);
        let mut shape = make_shape(rng, SHAPE_BLOB);
        shape.x = x;
        shape.y = y;
        shape.sx = radius;
        shape.sy = radius;
        shape.accent = 1.0;
        shape.tone = 0.4;
        shape.amp_x = amp_x;
        shape.amp_y = amp_y;
        shape.pulse = 1.0;
        shapes.push(shape);
    }

    for _ in 0..count(rng, 0.8) {
        let radius = rng.span(0.5, 1.5) * reach;
        let accent = rng.next() < 0.35;
        let (x, y) = around(&stage, rng, 0.0, reach * 2.0);
        let amp_x = rng.span(0.0, 0.4);
        let amp_y = rng.span(0.0, 0.4);
        let mut shape = make_shape(rng, SHAPE_RING);
        shape.x = x;
        shape.y = y;
        shape.sx = radius;
        shape.sy = radius;
        shape.ink = if accent { 0.0 } else { 1.0 };
        shape.accent = if accent { 1.0 } else { 0.0 };
        shape.amp_x = amp_x;
        shape.amp_y = amp_y;
        shapes.push(shape);
    }

    shapes.truncate(PLAN_LIMIT);
    shapes
}

/// Joins shape groups, rebasing orbiting drops onto their parent in the joined list.
pub fn join_shapes(groups: &[Vec<Shape>]) -> Vec<Shape> {
    let mut joined: Vec<Shape> = Vec::new();
    for group in groups {
        let base = joined.len() as i32;
        for shape in group {
            let mut shape = shape.clone();
            if shape.parent >= 0 && base > 0 {
                shape.parent += base;
            }
            joined.push(shape);
        }
    }
    joined
}

/// Writes the planned shapes at `time` into `out`. Returns the number written (also `out.len()`).
#[allow(clippy::too_many_arguments)]
pub fn write_shapes(
    shapes: &[Shape],
    time: f64,
    audio: f64,
    flow: f64,
    out: &mut Vec<ShapeInstance>,
    since: f64,
    limit: usize,
) -> usize {
    let mut xs: Vec<f64> = Vec::with_capacity(shapes.len());
    let mut ys: Vec<f64> = Vec::with_capacity(shapes.len());
    for shape in shapes {
        if out.len() >= limit {
            break;
        }
        let mut x = shape.x + shape.amp_x * flow * (time * shape.w1 + shape.p1).sin();
        let mut y = shape.y + shape.amp_y * flow * (time * shape.w2 + shape.p2).cos();
        if shape.orbit > 0.0 {
            let angle = time * shape.orbit_speed + shape.p1;
            let radius =
                if shape.steady { shape.orbit } else { shape.orbit * (0.8 + 0.35 * (time * 0.3 + shape.p2).sin()) };
            let (base_x, base_y) = if shape.parent >= 0 {
                let parent = shape.parent as usize;
                (xs.get(parent).copied().unwrap_or(x), ys.get(parent).copied().unwrap_or(y))
            } else {
                (x, y)
            };
            x = base_x + angle.cos() * radius;
            y = base_y + angle.sin() * radius;
        }
        xs.push(x);
        ys.push(y);
        if shape.born > since {
            continue;
        }
        let swell = 1.0 + shape.pulse * (0.06 * (time * 0.4 + shape.p2).sin() + 0.14 * audio);
        put_shape(
            out,
            shape.shape,
            x,
            y,
            shape.sx * swell,
            shape.sy * swell,
            shape.rot,
            shape.ink,
            shape.tone,
            shape.accent,
            shape.param,
        );
    }
    out.len()
}

#[derive(Clone, Debug)]
pub struct Fragment {
    pub dir: f64,
    pub curl: f64,
    pub range: f64,
    pub size: f64,
    pub life: f64,
}

#[derive(Clone, Debug)]
pub struct Collision {
    pub time: f64,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub unit: f64,
    pub fragments: Vec<Fragment>,
}

/// One cue's collision times: word onsets for lyrics, every few seconds for interludes.
pub fn collision_times(cue: &Cue, layout: &Layout, rng: &mut Rng) -> Vec<f64> {
    if cue.line_index >= 0 {
        let mut onsets: Vec<f64> = layout.words.iter().map(|word| word.t0).collect();
        onsets.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        onsets.dedup_by(|a, b| *a == *b);
        let first = (rng.next() * (3usize.min(onsets.len())) as f64).floor() as usize;
        let first = if onsets.is_empty() { 0 } else { first.min(onsets.len() - 1) };
        onsets
            .into_iter()
            .enumerate()
            .filter(|(index, _)| *index >= first && (*index - first) % 3 == 0)
            .map(|(_, time)| time)
            .take(3)
            .collect()
    } else {
        let mut times = Vec::new();
        let end = if cue.loop_len > 0.0 { cue.start + cue.loop_len } else { cue.end };
        let mut at = cue.start + COLLISION_APPROACH;
        while at < end - COLLISION_LIFE && times.len() < 12 {
            times.push(at);
            at += 5.0 + rng.next() * 4.0;
        }
        times
    }
}

/// `planMetaphorCollisions`.
pub fn plan_collisions(bounds: &Rect, rng: &mut Rng, times: &[f64], amount: f64, interlude: bool) -> Vec<Collision> {
    if amount <= 0.0 {
        return Vec::new();
    }
    let stage = stage_of(bounds);
    let mut collisions = Vec::new();
    for time in times {
        let unit = (stage.reach * 0.32).max(1.0) * rng.span(0.8, 1.2);
        let (x, y) = if interlude {
            (rng.span(-0.5, 0.5) * stage.half_w, rng.span(-0.5, 0.5) * stage.half_h)
        } else {
            outside_point(&stage, rng, unit * 0.9, stage.reach * 0.5)
        };
        let total = js_round(rng.span(5.0, 9.0) * 1.5_f64.min(amount)).max(3.0) as usize;
        let mut fragments = Vec::with_capacity(total);
        for _ in 0..total {
            let size = rng.span(0.05, 0.15);
            let dir = rng.next() * TAU;
            let sign = if rng.next() < 0.5 { -1.0 } else { 1.0 };
            let curl = sign * rng.span(0.5, 1.2) * (0.16 / (size + 0.04));
            let range = unit * rng.span(1.2, 3.2);
            let life = rng.span(3.5, COLLISION_LIFE);
            fragments.push(Fragment { dir, curl, range, size, life });
        }
        let angle = rng.next() * TAU;
        collisions.push(Collision { time: *time, x, y, angle, unit, fragments });
    }
    collisions
}

/// Appends collisions at `time` (cue-local) to `out`.
pub fn write_collisions(collisions: &[Collision], time: f64, out: &mut Vec<ShapeInstance>) -> usize {
    for hit in collisions {
        let since = time - hit.time;
        if since < -COLLISION_APPROACH || since >= COLLISION_LIFE {
            continue;
        }
        let cos = hit.angle.cos();
        let sin = hit.angle.sin();
        if since < 0.0 {
            for dot in 0..=3 {
                let u = 1.0 + since / COLLISION_APPROACH - dot as f64 * 0.035;
                if u < 0.0 {
                    continue;
                }
                let left = hit.unit * 5.0 * (1.0 - u * u * u);
                let radius = hit.unit * if dot == 0 { 0.22 } else { 0.13 - dot as f64 * 0.025 };
                put_shape(
                    out,
                    SHAPE_BLOB,
                    hit.x + cos * left,
                    hit.y + sin * left,
                    radius,
                    radius,
                    0.0,
                    1.0,
                    0.3,
                    0.0,
                    0.0,
                );
                put_shape(
                    out,
                    SHAPE_BLOB,
                    hit.x - cos * left,
                    hit.y - sin * left,
                    radius,
                    radius,
                    0.0,
                    1.0,
                    0.3,
                    0.0,
                    0.0,
                );
            }
            continue;
        }
        let burst = hit.unit * 0.95 * (-since * 1.6).exp();
        if burst > hit.unit * 0.04 {
            put_shape(out, SHAPE_BLOB, hit.x, hit.y, burst, burst, 0.0, 1.0, 0.8, 0.0, 0.0);
        }
        if since < 4.0 {
            let ring = hit.unit * (0.35 + 2.6 * (1.0 - (-since * 0.55).exp()));
            put_shape(
                out,
                SHAPE_RING,
                hit.x,
                hit.y,
                ring,
                ring,
                0.0,
                if since < 2.2 { 1.0 } else { 0.0 },
                1.0,
                0.0,
                0.0,
            );
        }
        for fragment in &hit.fragments {
            for dot in 0..=TRAIL_DOTS {
                let age = since - dot as f64 * TRAIL_GAP;
                if age < 0.0 || age >= fragment.life {
                    continue;
                }
                let travelled = fragment.range * (1.0 - (-age * 0.6).exp());
                let angle = fragment.dir + (fragment.curl * travelled) / hit.unit;
                let fade = 1.0 - age / fragment.life;
                let radius = fragment.size * fade * if dot == 0 { 1.0 } else { 0.6 - dot as f64 * 0.07 };
                put_shape(
                    out,
                    SHAPE_BLOB,
                    hit.x + angle.cos() * travelled,
                    hit.y + angle.sin() * travelled,
                    radius,
                    radius,
                    0.0,
                    1.0,
                    0.25,
                    0.0,
                    0.0,
                );
            }
        }
    }
    out.len()
}

/// Appends the opposite-spinning particle pairs emitted when a glyph starts singing.
pub fn write_pairs(glyphs: &[Glyph], time: f64, out: &mut Vec<ShapeInstance>) -> usize {
    for glyph in glyphs {
        let age = time - glyph.t0;
        if age < 0.0 || age >= PAIR_LIFE {
            continue;
        }
        let life = age / PAIR_LIFE;
        let travelled = glyph.size * (0.4 + 1.5 * (1.0 - (-age * 0.7).exp()));
        let radius = glyph.size * (0.07 + glyph.seed * 0.05) * (1.0 - life * life);
        let curl = 0.9 + glyph.seed * 1.4;
        let ink = if glyph.accent { 0.0 } else { 1.0 };
        let accent = if glyph.accent { 1.0 } else { 0.0 };
        for side in [1.0_f64, -1.0_f64] {
            let angle = glyph.seed * TAU
                + if side > 0.0 { 0.0 } else { std::f64::consts::PI }
                + (side * curl * travelled) / glyph.size;
            put_shape(
                out,
                SHAPE_BLOB,
                glyph.x + angle.cos() * travelled,
                glyph.y + angle.sin() * travelled,
                radius,
                radius,
                0.0,
                ink,
                0.3,
                accent,
                0.0,
            );
        }
    }
    out.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_planning_is_deterministic_and_respects_limits() {
        let bounds = Rect::new(-2.0, -1.0, 2.0, 1.0);
        let mut first = Rng::new("metaphor-shapes");
        let mut second = Rng::new("metaphor-shapes");
        let a = plan_shapes(&bounds, &mut first, 1.0, false);
        let b = plan_shapes(&bounds, &mut second, 1.0, false);
        assert_eq!(a.len(), b.len());
        assert!(a.len() <= PLAN_LIMIT);
        for (left, right) in a.iter().zip(&b) {
            assert_eq!(left.shape, right.shape);
            assert_eq!(left.x.to_bits(), right.x.to_bits());
            assert_eq!(left.y.to_bits(), right.y.to_bits());
        }
        let mut zero = Rng::new("metaphor-shapes");
        assert!(plan_shapes(&bounds, &mut zero, 0.0, false).is_empty());
    }

    #[test]
    fn orbiting_drops_follow_their_parent() {
        let bounds = Rect::new(-2.0, -1.0, 2.0, 1.0);
        let mut rng = Rng::new("metaphor-orbit");
        let shapes = plan_shapes(&bounds, &mut rng, 1.0, false);
        let mut out = Vec::new();
        let count = write_shapes(&shapes, 3.0, 0.0, 1.0, &mut out, f64::INFINITY, PLAN_LIMIT);
        assert_eq!(count, out.len());
        let joined = join_shapes(&[shapes]);
        assert!(joined.iter().any(|shape| shape.parent >= 0));
    }

    #[test]
    fn collisions_swell_and_emit_fragments_after_the_hit() {
        let bounds = Rect::new(-2.0, -1.0, 2.0, 1.0);
        let mut rng = Rng::new("metaphor-collisions");
        let collisions = plan_collisions(&bounds, &mut rng, &[1.0], 1.0, false);
        assert_eq!(collisions.len(), 1);
        let mut before = Vec::new();
        write_collisions(&collisions, 1.0 - COLLISION_APPROACH - 0.1, &mut before);
        assert!(before.is_empty());
        let mut approaching = Vec::new();
        write_collisions(&collisions, 1.0 - 0.5, &mut approaching);
        assert!(!approaching.is_empty());
        let mut after = Vec::new();
        write_collisions(&collisions, 2.0, &mut after);
        assert!(after.len() > approaching.len());
    }

    #[test]
    fn glyph_pairs_exist_only_during_their_life() {
        let glyph = Glyph {
            char: "a".into(),
            x: 0.0,
            y: 0.0,
            size: 1.0,
            rot: 0.0,
            t0: 1.0,
            t1: 1.5,
            word: 0,
            accent: false,
            tint: None,
            seed: 0.4,
        };
        let mut out = Vec::new();
        assert_eq!(write_pairs(std::slice::from_ref(&glyph), 0.5, &mut out), 0);
        assert_eq!(write_pairs(std::slice::from_ref(&glyph), 1.5, &mut out), 2);
        let mut late = Vec::new();
        assert_eq!(write_pairs(&[glyph], 10.0, &mut late), 0);
    }
}
