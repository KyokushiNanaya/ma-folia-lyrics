// Metaphor's line-art figures, backdrop and notes (`metaphorFigures.ts`): diagrams of physics
// sketches, the halftone backdrop layer and marginalia, all placed procedurally from the cue RNG.

use std::f64::consts::PI;

use super::layout::Rect;
use super::math::{Rng, TAU};
use super::shapes::{SHAPE_ARC, SHAPE_BAR, SHAPE_BLOB, SHAPE_WAVE, Shape, static_shape};

const FIGURE_LIMIT: usize = 240;
const BACKDROP_LIMIT: usize = 48;
const STROKE: f64 = 0.016;
const BLOB_CORE: f64 = 0.55;
const ARC_AT: f64 = 0.9;
const WAVE_AMP: f64 = 0.75;
const FIGURE_REACH: f64 = 1.35;
const WIDE_MARGIN: f64 = 1.1;
const FRAME_SPILL: f64 = 1.15;

const TONE_MIX: (f64, f64, f64) = (0.0, 0.75, 0.0);
const TONE_HEAVY: f64 = 2.6;
const STAGE_SLOTS: [(f64, f64); 3] = [(-0.72, 0.3), (0.72, -0.3), (0.0, -0.1)];

#[derive(Clone, Debug)]
pub struct Note {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub rot: f64,
    pub align: f64,
    pub born: f64,
}

#[derive(Clone, Debug)]
pub struct NoteGlyph {
    pub char: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub rot: f64,
    pub born: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Figures {
    pub shapes: Vec<Shape>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FigureKind {
    Orbit,
    Starmap,
    Lattice,
    Cell,
    Molecule,
    Detector,
    Feynman,
    Paths,
    Draft,
    Shower,
    Decay,
    Bubble,
    Spectrum,
    Penguin,
    Box,
    Collider,
    Potential,
    Running,
    Cherenkov,
}

const FIGURE_KINDS: [FigureKind; 19] = [
    FigureKind::Orbit,
    FigureKind::Starmap,
    FigureKind::Lattice,
    FigureKind::Cell,
    FigureKind::Molecule,
    FigureKind::Detector,
    FigureKind::Feynman,
    FigureKind::Paths,
    FigureKind::Draft,
    FigureKind::Shower,
    FigureKind::Decay,
    FigureKind::Bubble,
    FigureKind::Spectrum,
    FigureKind::Penguin,
    FigureKind::Box,
    FigureKind::Collider,
    FigureKind::Potential,
    FigureKind::Running,
    FigureKind::Cherenkov,
];

const FORMULAS: [&str; 15] = [
    "E² = p²c² + m²c⁴",
    "S = ∫ L d⁴x",
    "∇·E = ρ/ε₀",
    "Δx Δp ≥ ħ/2",
    "r = 2GM/c²",
    "1/(p² − m² + iε)",
    "∫ d⁴k/(2π)⁴",
    "α ≈ 1/137",
    "Σ 1/n² = π²/6",
    "H ψ = E ψ",
    "∂μ Fμν = Jν",
    "T = 2.725 K",
    "F = G m₁m₂/r²",
    "dS ≥ 0",
    "β = −11 + 2n/3",
];

struct Pen {
    shapes: Vec<Shape>,
    notes: Vec<Note>,
    cx: f64,
    cy: f64,
    scale: f64,
    rot: f64,
    delay: f64,
    cos: f64,
    sin: f64,
    ink: f64,
    tone: f64,
    accent: f64,
    heavy: f64,
    stroke: usize,
}

impl Pen {
    fn new(cx: f64, cy: f64, scale: f64, rot: f64, delay: f64) -> Self {
        Self::with_mix(cx, cy, scale, rot, delay, (1.0, 0.0, 0.0), 1.0)
    }

    fn with_mix(cx: f64, cy: f64, scale: f64, rot: f64, delay: f64, mix: (f64, f64, f64), heavy: f64) -> Self {
        Self {
            shapes: Vec::new(),
            notes: Vec::new(),
            cx,
            cy,
            scale,
            rot,
            delay,
            cos: rot.cos(),
            sin: rot.sin(),
            ink: mix.0,
            tone: mix.1,
            accent: mix.2,
            heavy,
            stroke: 0,
        }
    }

    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        (self.cx + (x * self.cos - y * self.sin) * self.scale, self.cy + (x * self.sin + y * self.cos) * self.scale)
    }

    /// Three strokes per group; every group is 0.2 s later than the one before.
    fn born(&mut self) -> f64 {
        let born = self.delay + (self.stroke / 3) as f64 * 0.2;
        self.stroke += 1;
        born
    }

    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.line_weight(x0, y0, x1, y1, 0.0, 1.0);
    }

    fn dashed(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, dashes: f64) {
        self.line_weight(x0, y0, x1, y1, dashes, 1.0);
    }

    fn line_weight(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, dashes: f64, weight: f64) {
        let (ax, ay) = self.at(x0, y0);
        let (bx, by) = self.at(x1, y1);
        let mut shape = static_shape(SHAPE_BAR);
        shape.x = (ax + bx) / 2.0;
        shape.y = (ay + by) / 2.0;
        shape.sx = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt() / 2.0;
        shape.sy = STROKE * weight * self.heavy;
        shape.rot = (by - ay).atan2(bx - ax);
        shape.param = dashes;
        shape.born = self.born();
        shape.ink = self.ink;
        shape.tone = self.tone;
        shape.accent = self.accent;
        self.shapes.push(shape);
    }

    fn wave(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, half_waves: f64, amp: f64) {
        let (ax, ay) = self.at(x0, y0);
        let (bx, by) = self.at(x1, y1);
        let mut shape = static_shape(SHAPE_WAVE);
        shape.x = (ax + bx) / 2.0;
        shape.y = (ay + by) / 2.0;
        shape.sx = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt() / 2.0;
        shape.sy = (amp * self.scale) / WAVE_AMP + STROKE * 3.0;
        shape.rot = (by - ay).atan2(bx - ax);
        shape.param = half_waves;
        shape.born = self.born();
        shape.ink = self.ink;
        shape.tone = self.tone + if self.heavy > 1.0 { 0.2 } else { 0.0 };
        shape.accent = self.accent;
        self.shapes.push(shape);
    }

    fn arc(&mut self, x: f64, y: f64, radius: f64) {
        self.arc_with(x, y, radius, 0.0, PI, 1.0);
    }

    fn arc_with(&mut self, x: f64, y: f64, radius: f64, mid: f64, half: f64, weight: f64) {
        let (cx, cy) = self.at(x, y);
        let mut shape = static_shape(SHAPE_ARC);
        shape.x = cx;
        shape.y = cy;
        shape.sx = (radius * self.scale) / ARC_AT;
        shape.sy = weight * self.heavy;
        shape.rot = mid + self.rot;
        shape.param = (half / PI).min(1.0);
        shape.born = self.born();
        shape.ink = self.ink;
        shape.tone = self.tone;
        shape.accent = self.accent;
        self.shapes.push(shape);
    }

    fn dot(&mut self, x: f64, y: f64, radius: f64) {
        let (cx, cy) = self.at(x, y);
        let size = (radius * self.scale) / BLOB_CORE;
        let mut shape = static_shape(SHAPE_BLOB);
        shape.x = cx;
        shape.y = cy;
        shape.sx = size;
        shape.sy = size;
        shape.born = self.born();
        shape.ink = self.ink;
        shape.tone = self.tone;
        shape.accent = self.accent;
        self.shapes.push(shape);
    }

    fn orbiter(&mut self, x: f64, y: f64, orbit: f64, radius: f64, speed: f64, phase: f64) {
        let (cx, cy) = self.at(x, y);
        let size = (radius * self.scale) / BLOB_CORE;
        let mut shape = static_shape(SHAPE_BLOB);
        shape.x = cx;
        shape.y = cy;
        shape.sx = size;
        shape.sy = size;
        shape.orbit = orbit * self.scale;
        shape.orbit_speed = speed;
        shape.p1 = phase;
        shape.steady = true;
        shape.born = self.born();
        shape.ink = self.ink;
        shape.tone = self.tone;
        shape.accent = self.accent;
        self.shapes.push(shape);
    }

    fn arrow(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.arrow_at(x0, y0, x1, y1, 0.55);
    }

    fn arrow_at(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, at: f64) {
        self.line(x0, y0, x1, y1);
        let angle = (y1 - y0).atan2(x1 - x0);
        let hx = x0 + (x1 - x0) * at;
        let hy = y0 + (y1 - y0) * at;
        for side in [0.45, -0.45] {
            self.line(hx, hy, hx - (angle + side).cos() * 0.11, hy - (angle + side).sin() * 0.11);
        }
    }

    fn note(&mut self, text: &str, x: f64, y: f64, size: f64) {
        self.note_full(text, x, y, size, 0.0, 0.0);
    }

    fn note_align(&mut self, text: &str, x: f64, y: f64, size: f64, align: f64) {
        self.note_full(text, x, y, size, align, 0.0);
    }

    fn note_rot(&mut self, text: &str, x: f64, y: f64, size: f64, align: f64, rot: f64) {
        self.note_full(text, x, y, size, align, rot);
    }

    fn note_full(&mut self, text: &str, x: f64, y: f64, size: f64, align: f64, rot: f64) {
        let (ax, ay) = self.at(x, y);
        let born = self.born();
        self.notes.push(Note {
            text: text.to_owned(),
            x: ax,
            y: ay,
            size: size * self.scale,
            rot: rot + self.rot,
            align,
            born,
        });
    }
}

fn span(rng: &mut Rng, min: f64, max: f64) -> f64 {
    rng.span(min, max)
}

fn choose<'a, T>(rng: &mut Rng, items: &'a [T]) -> &'a T {
    let index = rng.index(items.len());
    &items[index]
}

fn draw_orbit(pen: &mut Pen, rng: &mut Rng) {
    let rings = 3 + (rng.next() * 2.0).floor() as usize;
    pen.dot(0.0, 0.0, 0.085);
    for index in 0..rings {
        let radius = 0.3 + (index as f64 * 0.7) / (rings as f64 - 1.0);
        pen.arc(0.0, 0.0, radius);
        let small_radius = span(rng, 0.03, 0.055);
        let direction = if rng.next() < 0.85 { 1.0 } else { -1.0 };
        let speed = (direction * 0.1) / radius.powf(1.5);
        let phase = rng.next() * TAU;
        pen.orbiter(0.0, 0.0, radius, small_radius, speed, phase);
    }
    let angle = span(rng, 0.2, 1.2);
    pen.dashed(0.0, 0.0, angle.cos(), angle.sin(), 9.0);
    pen.arc_with(0.0, 0.0, 0.16, angle / 2.0, angle / 2.0, 1.0);
    let labels = ["T² ∝ a³", "a = 1.52 AU", "e = 0.0167", "v² = GM/r"];
    let label = *choose(rng, &labels);
    pen.note(label, angle.cos() * 1.08, angle.sin() * 1.08, 0.15);
    let ax = span(rng, -0.4, 0.4);
    let ay = span(rng, 0.9, 1.3);
    pen.arc_with(ax, ay, 1.5, -PI / 2.0, 0.55, 1.0);
}

fn draw_starmap(pen: &mut Pen, rng: &mut Rng) {
    let mut stars: Vec<(f64, f64)> = Vec::new();
    let mut tries = 0;
    while stars.len() < 7 && tries < 60 {
        tries += 1;
        let angle = rng.next() * TAU;
        let radius = rng.next().sqrt() * 0.85;
        let x = angle.cos() * radius;
        let y = angle.sin() * radius;
        let far = stars.iter().all(|(sx, sy)| ((sx - x).powi(2) + (sy - y).powi(2)).sqrt() > 0.32);
        if far {
            stars.push((x, y));
        }
    }
    stars.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for (index, (x, y)) in stars.clone().into_iter().enumerate() {
        let radius = span(rng, 0.03, 0.07);
        pen.dot(x, y, radius);
        if index > 0 {
            let (px, py) = stars[index - 1];
            pen.line(px, py, x, y);
        }
    }
    let named = stars.get(1).copied().or_else(|| stars.first().copied()).unwrap_or((0.0, 0.0));
    let crossed = stars.last().copied().unwrap_or((0.0, 0.0));
    pen.arc(named.0, named.1, 0.14);
    let names = ["α", "β", "γ", "δ"];
    let name = *choose(rng, &names);
    pen.note(name, named.0 + 0.18, named.1 + 0.14, 0.17);
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        pen.line(crossed.0 + dx * 0.1, crossed.1 + dy * 0.1, crossed.0 + dx * 0.24, crossed.1 + dy * 0.24);
    }
    let mid = span(rng, 0.9, 2.2);
    pen.arc_with(0.0, 0.0, 1.08, mid, 0.5, 1.0);
    for tick in -2..=2 {
        let angle = mid + tick as f64 * 0.22;
        pen.line(angle.cos() * 1.08, angle.sin() * 1.08, angle.cos() * 1.16, angle.sin() * 1.16);
    }
    let labels = ["δ −05° 23′", "RA 05h 35m", "z = 0.0073", "d = 4.2 ly"];
    let label = *choose(rng, &labels);
    pen.note(label, -0.95, -1.05, 0.14);
}

fn draw_lattice(pen: &mut Pen, rng: &mut Rng) {
    let gammas = [PI / 3.0, PI / 2.0, 1.3];
    let gamma = *choose(rng, &gammas);
    let pitch = 0.46;
    let bx = gamma.cos() * pitch;
    let by = gamma.sin() * pitch;
    let at = |column: i32, row: i32| -> (f64, f64) {
        ((column as f64 - 1.5) * pitch + (row - 1) as f64 * bx, (row - 1) as f64 * by)
    };
    for row in 0..3 {
        for column in 0..4 {
            let (x, y) = at(column, row);
            if column < 3 {
                let (nx, ny) = at(column + 1, row);
                pen.line(x, y, nx, ny);
            }
            if row < 2 {
                let (nx, ny) = at(column, row + 1);
                pen.line(x, y, nx, ny);
            }
            pen.dot(x, y, 0.045);
        }
    }
    let (ox, oy) = at(1, 0);
    let (x2, y2) = at(2, 0);
    pen.line_weight(ox, oy, x2, y2, 0.0, 2.2);
    let (x1, y1) = at(1, 1);
    pen.line_weight(ox, oy, x1, y1, 0.0, 2.2);
    pen.note_align("a", ox + pitch / 2.0, oy - 0.14, 0.16, 0.5);
    pen.note_align("b", ox + bx / 2.0 - 0.14, oy + by / 2.0, 0.16, 0.5);
    for column in 0..3 {
        let (x, y) = at(column, 1);
        pen.arc(x + (pitch + bx) / 2.0, y + by / 2.0, 0.05);
    }
    let labels = ["nλ = 2d sinθ", "a = 5.43 Å", "(1 1 1)", "G · R = 2πn"];
    let label = *choose(rng, &labels);
    pen.note(label, -0.9, -0.82, 0.15);
}

fn draw_cell(pen: &mut Pen, rng: &mut Rng) {
    let half = 0.52;
    let front = [
        (-half - 0.2, -half - 0.14),
        (half - 0.2, -half - 0.14),
        (half - 0.2, half - 0.14),
        (-half - 0.2, half - 0.14),
    ];
    let back = front.map(|(x, y)| (x + 0.44, y + 0.32));
    for index in 0..4 {
        let next = (index + 1) % 4;
        pen.line(front[index].0, front[index].1, front[next].0, front[next].1);
        pen.line_weight(
            back[index].0,
            back[index].1,
            back[next].0,
            back[next].1,
            if index == 0 || index == 3 { 7.0 } else { 0.0 },
            1.0,
        );
        pen.line_weight(
            front[index].0,
            front[index].1,
            back[index].0,
            back[index].1,
            if index == 0 { 5.0 } else { 0.0 },
            1.0,
        );
        pen.dot(front[index].0, front[index].1, 0.055);
        pen.dot(back[index].0, back[index].1, 0.045);
    }
    let face_centred = rng.next() < 0.5;
    if face_centred {
        for face in [&front, &back] {
            pen.arc((face[0].0 + face[2].0) / 2.0, (face[0].1 + face[2].1) / 2.0, 0.06);
        }
        for (index, point) in front.iter().enumerate() {
            let next = (index + 1) % 4;
            pen.arc((point.0 + back[next].0) / 2.0, (point.1 + back[next].1) / 2.0, 0.05);
        }
    } else {
        pen.dot(0.02, 0.02, 0.075);
        pen.dashed(front[0].0, front[0].1, back[2].0, back[2].1, 9.0);
    }
    pen.note(if face_centred { "fcc" } else { "bcc" }, -half - 0.2, half + 0.38, 0.18);
    let labels = ["a = 3.61 Å", "a = 2.87 Å", "[1 0 0]", "Z = 4"];
    let label = *choose(rng, &labels);
    pen.note(label, -half - 0.2, -half - 0.36, 0.14);
}

fn draw_molecule(pen: &mut Pen, rng: &mut Rng) {
    let vertex = |index: i32, radius: f64| -> (f64, f64) {
        let angle = PI / 6.0 + index as f64 * PI / 3.0;
        (angle.cos() * radius, angle.sin() * radius)
    };
    if rng.next() < 0.55 {
        for index in 0..6 {
            let a = vertex(index, 0.5);
            let b = vertex(index + 1, 0.5);
            pen.line(a.0, a.1, b.0, b.1);
            if index % 2 == 0 {
                let (ax, ay) = vertex(index, 0.39);
                let (bx, by) = vertex(index + 1, 0.39);
                pen.line(ax + (bx - ax) * 0.12, ay + (by - ay) * 0.12, bx + (ax - bx) * 0.12, by + (ay - by) * 0.12);
            }
        }
        let mut groups = ["OH", "NH₂", "CH₃", "Cl", "COOH"];
        rng.shuffle(&mut groups);
        let mut order = [0usize, 1, 2, 3, 4, 5];
        rng.shuffle(&mut order);
        let count = 1 + (rng.next() * 2.0).floor() as usize;
        for (position, index) in order.into_iter().take(count).enumerate() {
            let (x, y) = vertex(index as i32, 0.5);
            let (ex, ey) = vertex(index as i32, 0.86);
            pen.line(x, y, ex, ey);
            let (nx, ny) = vertex(index as i32, 1.02);
            pen.note_align(groups.get(position).copied().unwrap_or(""), nx, ny, 0.16, 0.5);
        }
        let labels = ["C₆H₆", "sp²", "π", "1.39 Å"];
        let label = *choose(rng, &labels);
        pen.note_align(label, 0.0, -1.05, 0.15, 0.5);
        return;
    }
    let molecules: [(i32, f64, &str); 4] = [(2, 104.5, "H₂O"), (3, 120.0, "BF₃"), (4, 109.5, "CH₄"), (2, 180.0, "CO₂")];
    let (arms, angle, formula) = *choose(rng, &molecules);
    let spread = if arms == 2 { angle * PI / 180.0 } else { TAU / arms as f64 };
    let start = PI / 2.0 - if arms == 2 { spread / 2.0 } else { 0.0 };
    pen.dot(0.0, 0.0, 0.13);
    for index in 0..arms {
        let direction = start + index as f64 * spread;
        pen.line_weight(
            direction.cos() * 0.14,
            direction.sin() * 0.14,
            direction.cos() * 0.62,
            direction.sin() * 0.62,
            0.0,
            1.6,
        );
        pen.dot(direction.cos() * 0.7, direction.sin() * 0.7, 0.08);
    }
    if angle < 180.0 {
        pen.arc_with(0.0, 0.0, 0.3, start + spread / 2.0, spread / 2.0, 1.0);
        let mid = start + spread / 2.0;
        pen.note_align(&format!("{angle}°"), mid.cos() * 0.42, mid.sin() * 0.42, 0.13, 0.5);
    }
    pen.note_align(formula, 0.0, -0.95, 0.18, 0.5);
}

fn draw_detector(pen: &mut Pen, rng: &mut Rng) {
    pen.arc(0.0, 0.0, 0.32);
    pen.arc(0.0, 0.0, 0.62);
    pen.arc_with(0.0, 0.0, 1.0, 0.0, PI, 1.6);
    pen.dot(0.0, 0.0, 0.035);
    let tracks = 5 + (rng.next() * 4.0).floor() as usize;
    for _ in 0..tracks {
        let bend = span(rng, 0.55, 2.4);
        let direction = rng.next() * TAU;
        let side = if rng.next() < 0.5 { 1.0 } else { -1.0 };
        let reach = if rng.next() < 0.3 { 0.62 } else { 1.0 };
        let centre = direction + side * PI / 2.0;
        let half = (reach / (2.0 * bend)).min(1.0).asin();
        pen.arc_with(centre.cos() * bend, centre.sin() * bend, bend, centre + PI + side * half, half, 1.0);
    }
    let jets = [rng.next() * TAU, rng.next() * TAU];
    let towers = 7 + (rng.next() * 4.0).floor() as usize;
    for _ in 0..towers {
        let jet = *choose(rng, &jets);
        let angle = jet + span(rng, -0.35, 0.35);
        let height = span(rng, 0.05, 0.3);
        pen.line_weight(
            angle.cos() * 1.04,
            angle.sin() * 1.04,
            angle.cos() * (1.04 + height),
            angle.sin() * (1.04 + height),
            0.0,
            2.4,
        );
    }
    let labels = ["√s = 13 TeV", "pT > 20 GeV", "|η| < 2.5", "B = 3.8 T"];
    let label = *choose(rng, &labels);
    pen.note(label, -1.0, -1.3, 0.14);
}

fn draw_feynman(pen: &mut Pen, rng: &mut Rng) {
    let variant = (rng.next() * 3.0).floor() as i32;
    if variant == 0 {
        let choices: [(&str, &str, &str, &str, &str); 3] =
            [("e⁻", "e⁺", "γ", "μ⁻", "μ⁺"), ("u", "d", "W", "e", "ν"), ("q", "q", "g", "t", "t")];
        let (in_a, in_b, boson, out_a, out_b) = *choose(rng, &choices);
        pen.arrow(-1.0, 0.6, -0.35, 0.0);
        pen.arrow(-0.35, 0.0, -1.0, -0.6);
        pen.wave(-0.35, 0.0, 0.35, 0.0, 7.0, 0.07);
        pen.arrow(0.35, 0.0, 1.0, 0.6);
        pen.arrow(1.0, -0.6, 0.35, 0.0);
        pen.dot(-0.35, 0.0, 0.04);
        pen.dot(0.35, 0.0, 0.04);
        pen.note_align(in_a, -1.02, 0.78, 0.17, 0.5);
        pen.note_align(in_b, -1.02, -0.78, 0.17, 0.5);
        pen.note_align(boson, 0.0, 0.22, 0.17, 0.5);
        pen.note_align(out_a, 1.02, 0.78, 0.17, 0.5);
        pen.note_align(out_b, 1.02, -0.78, 0.17, 0.5);
    } else if variant == 1 {
        for y in [0.45, -0.45] {
            pen.arrow(-1.0, y, 0.0, y);
            pen.arrow(0.0, y, 1.0, y);
            pen.dot(0.0, y, 0.04);
        }
        pen.wave(0.0, 0.45, 0.0, -0.45, 9.0, 0.07);
        pen.note_align("e⁻", -1.02, 0.64, 0.17, 0.5);
        pen.note_align("p", -1.02, -0.66, 0.17, 0.5);
        pen.note_align("γ", 0.2, 0.0, 0.17, 0.5);
        pen.note("−ie γμ", 0.2, 0.68, 0.13);
    } else {
        pen.wave(-1.0, 0.0, -0.4, 0.0, 7.0, 0.07);
        pen.arc(0.0, 0.0, 0.4);
        pen.wave(0.4, 0.0, 1.0, 0.0, 7.0, 0.07);
        pen.dot(-0.4, 0.0, 0.04);
        pen.dot(0.4, 0.0, 0.04);
        pen.line(0.0, 0.4, -0.1, 0.46);
        pen.line(0.0, 0.4, -0.1, 0.34);
        pen.line(0.0, -0.4, 0.1, -0.34);
        pen.line(0.0, -0.4, 0.1, -0.46);
        pen.note_align("γ", -0.72, 0.2, 0.17, 0.5);
        pen.note_align("k", 0.0, 0.6, 0.15, 0.5);
        pen.note("O(α²)", 0.5, -0.66, 0.14);
    }
    pen.line_weight(-0.9, -1.0, 0.9, -1.0, 0.0, 0.8);
    pen.line_weight(0.9, -1.0, 0.8, -0.95, 0.0, 0.8);
    pen.line_weight(0.9, -1.0, 0.8, -1.05, 0.0, 0.8);
    pen.note("t", 1.0, -1.0, 0.14);
}

fn draw_paths(pen: &mut Pen, rng: &mut Rng) {
    pen.dot(-0.9, 0.0, 0.06);
    pen.dot(0.9, 0.0, 0.06);
    pen.line_weight(-0.9, 0.0, 0.9, 0.0, 0.0, 1.5);
    for half_waves in 1..=6 {
        let amplitude = span(rng, 0.12, 0.6) / (half_waves as f64).sqrt();
        pen.wave(-0.9, 0.0, 0.9, 0.0, half_waves as f64, amplitude);
    }
    pen.note_align("A", -1.08, 0.0, 0.17, 0.5);
    pen.note_align("B", 1.08, 0.0, 0.17, 0.5);
    let labels = ["Z = ∫Dφ exp(iS/ħ)", "δS = 0", "S = ∫ L dt", "⟨B|A⟩ = Σ exp(iS/ħ)"];
    let label = *choose(rng, &labels);
    pen.note(label, -0.9, -0.85, 0.15);
}

fn draw_draft(pen: &mut Pen, rng: &mut Rng) {
    let mut lines = FORMULAS;
    rng.shuffle(&mut lines);
    let struck = (rng.next() * 2.0).floor() as usize;
    let boxed = 3;
    for (row, text) in lines.iter().take(4).enumerate() {
        let y = 0.85 - row as f64 * 0.3;
        let width = text.chars().count() as f64 * 0.085;
        pen.note(text, -1.0, y, 0.16);
        if row == struck {
            pen.line(-1.04, y - 0.03, -1.0 + width + 0.04, y + 0.04);
        }
        if row == 2 {
            pen.line(-1.0, y - 0.12, -1.0 + width, y - 0.12);
        }
        if row == boxed {
            let x0 = -1.08;
            let x1 = -1.0 + width + 0.08;
            let y0 = y - 0.14;
            let y1 = y + 0.14;
            pen.line(x0, y0, x1, y0);
            pen.line(x1, y0, x1, y1);
            pen.line(x1, y1, x0, y1);
            pen.line(x0, y1, x0, y0);
        }
    }
    let ox = -0.2;
    let oy = -1.1;
    pen.line(ox, oy, ox + 1.2, oy);
    pen.line(ox, oy, ox, oy + 0.62);
    let peak = span(rng, 0.45, 0.8);
    for index in 0..11 {
        let x = 0.08 + index as f64 * 0.1;
        let offset = (x - peak) / 0.11;
        let y = oy + 0.06 + 0.5 / (1.0 + offset * offset) + span(rng, -0.025, 0.025);
        pen.dot(ox + x, y, 0.022);
    }
    pen.dashed(ox + peak, oy, ox + peak, oy + 0.6, 7.0);
    let labels = ["m = 125 GeV", "Γ", "m₀", "σ(E)"];
    let label = *choose(rng, &labels);
    pen.note(label, ox + peak + 0.06, oy + 0.64, 0.13);
    let marks = ["∴", "= 0 ?", "→ ∞", "+ h.c.", "QED"];
    let mark = *choose(rng, &marks);
    pen.note(mark, 0.55, 0.55, 0.2);
}

#[derive(Clone, Copy)]
struct ShowerNode {
    x: f64,
    y: f64,
    photon: bool,
}

fn draw_shower(pen: &mut Pen, rng: &mut Rng) {
    pen.arrow(-1.05, 0.0, -0.6, 0.0);
    pen.note("e⁻", -1.05, 0.16, 0.16);
    let mut layer = vec![ShowerNode { x: -0.6, y: 0.0, photon: false }];
    for generation in 0..4 {
        let spread = 0.42 / 2.0_f64.powi(generation);
        let mut next = Vec::new();
        if generation > 0 {
            let first = layer[0];
            pen.dashed(first.x, -0.95, first.x, 0.95, 11.0);
        }
        for node in &layer {
            pen.dot(node.x, node.y, 0.022);
            for side in [1.0, -1.0] {
                let amplitude = span(rng, 0.8, 1.15);
                let child = ShowerNode {
                    x: node.x + 0.38,
                    y: node.y + side * spread * amplitude,
                    photon: if node.photon { false } else { side > 0.0 },
                };
                if child.photon {
                    pen.wave(node.x, node.y, child.x, child.y, 5.0, 0.028);
                } else {
                    pen.line(node.x, node.y, child.x, child.y);
                }
                next.push(child);
            }
        }
        layer = next;
    }
    pen.note_align("X₀", -0.22, -1.08, 0.15, 0.5);
    let labels = ["N ≈ 2ⁿ", "E/2ⁿ < Ec", "tmax ∝ ln E"];
    let label = *choose(rng, &labels);
    pen.note(label, 0.2, 1.1, 0.14);
}

fn draw_decay(pen: &mut Pen, rng: &mut Rng) {
    let choices: [(&str, &str, &str, &str, &str, &str, &str); 3] = [
        ("H", "Z", "μ⁺", "μ⁻", "e⁺", "e⁻", "m = 125 GeV"),
        ("H", "W", "ℓ", "ν", "q", "q", "BR ≈ 21%"),
        ("t t", "W", "b", "ℓν", "b", "jj", "m = 173 GeV"),
    ];
    let (parent, boson, a, b, c, d, tail) = *choose(rng, &choices);
    pen.dot(-0.95, 0.0, 0.07);
    pen.dashed(-0.95, 0.0, -0.4, 0.0, 5.0);
    pen.dot(-0.4, 0.0, 0.035);
    pen.note_align(parent, -0.95, 0.2, 0.18, 0.5);
    let leaves = [[a, b], [c, d]];
    for (branch, side) in [1.0_f64, -1.0].into_iter().enumerate() {
        let y = side * 0.52;
        pen.wave(-0.4, 0.0, 0.2, y, 7.0, 0.045);
        pen.dot(0.2, y, 0.035);
        pen.note_align(boson, -0.16, y * 0.5 + side * 0.2, 0.16, 0.5);
        for (leaf, fork) in [1.0_f64, -1.0].into_iter().enumerate() {
            let end = y + fork * 0.3;
            pen.arrow(0.2, y, 0.9, end);
            pen.note_align(
                leaves.get(branch).and_then(|pair| pair.get(leaf)).copied().unwrap_or(""),
                1.04,
                end,
                0.16,
                0.5,
            );
        }
    }
    pen.note(tail, -1.0, -1.0, 0.14);
}

fn spiral(pen: &mut Pen, x: f64, y: f64, radius: f64, shrink: f64, direction: f64, flip: f64) {
    for turn in 0..5 {
        let current = radius - turn as f64 * shrink;
        if current <= 0.03 {
            break;
        }
        let centre = x + direction * (radius - if turn % 2 == 0 { 0.0 } else { shrink });
        let mid = (if turn % 2 == 0 { 1.0 } else { -1.0 }) * flip * (PI / 2.0);
        pen.arc_with(centre, y, current, mid, PI / 2.0, 1.0);
    }
}

fn draw_bubble(pen: &mut Pen, rng: &mut Rng) {
    let vx = span(rng, -0.15, 0.15);
    let vy = span(rng, -0.25, 0.05);
    pen.dashed(-1.1, vy - 0.25, vx, vy, 9.0);
    pen.dot(vx, vy, 0.03);
    let first_radius = span(rng, 0.3, 0.42);
    spiral(pen, vx, vy, first_radius, 0.07, -1.0, 1.0);
    let second_radius = span(rng, 0.36, 0.5);
    spiral(pen, vx, vy, second_radius, 0.085, 1.0, -1.0);
    let tracks = 2 + (rng.next() * 2.0).floor() as usize;
    for _ in 0..tracks {
        let angle = span(rng, -0.5, 0.5);
        pen.line(vx, vy, vx + angle.cos() * 1.1, vy + angle.sin() * 1.1);
    }
    for bubble in 0..7 {
        let x = -0.95 + bubble as f64 * (0.2 - bubble as f64 * 0.012);
        let y = 0.75 + bubble as f64 * 0.03;
        pen.dot(x, y, 0.02);
    }
    for (cx, cy) in [(-0.85, -0.85), (0.85, 0.8)] {
        pen.line(cx - 0.1, cy, cx + 0.1, cy);
        pen.line(cx, cy - 0.1, cx, cy + 0.1);
    }
    pen.note("γ → e⁺e⁻", vx - 0.5, vy - 0.62, 0.15);
    let labels = ["B = 2 T", "p = 0.3 B r", "Λ → p π⁻"];
    let label = *choose(rng, &labels);
    pen.note(label, 0.3, -1.0, 0.14);
}

fn draw_spectrum(pen: &mut Pen, rng: &mut Rng) {
    let ox = -0.9;
    let oy = -0.8;
    pen.line(ox, oy, 1.0, oy);
    pen.line(ox, oy, ox, 0.85);
    let peak = 6 + (rng.next() * 4.0).floor() as i32;
    let bins = 14usize;
    let width = 1.8 / bins as f64;
    for bin in 0..bins {
        let offset = (bin as f64 - peak as f64) / 0.9;
        let height = 1.35 * (-(bin as f64) * 0.2).exp() + 0.3 * (-offset * offset).exp() + 0.05;
        let x = ox + 0.05 + bin as f64 * width;
        pen.line(x, oy + height, x + width, oy + height);
        let point = oy + height + span(rng, -0.06, 0.06);
        pen.dot(x + width / 2.0, point, 0.022);
        pen.line(x + width / 2.0, point - 0.07, x + width / 2.0, point + 0.07);
    }
    let px = ox + 0.05 + (peak as f64 + 0.5) * width;
    pen.dashed(px, oy, px, oy + 0.95, 7.0);
    let peak_labels = ["125", "91.2", "3.1"];
    let peak_label = *choose(rng, &peak_labels);
    pen.note_align(peak_label, px, oy - 0.14, 0.14, 0.5);
    let axis_labels = ["m(γγ)  GeV", "m(μμ)  GeV", "m(4ℓ)  GeV"];
    let axis_label = *choose(rng, &axis_labels);
    pen.note_align(axis_label, 1.0, oy - 0.14, 0.14, 1.0);
    pen.note_rot("Events", ox - 0.14, 0.85, 0.14, 1.0, PI / 2.0);
    let notes = ["5σ", "S/√B", "χ²/ndf = 1.1"];
    let note = *choose(rng, &notes);
    pen.note(note, px + 0.12, oy + 1.02, 0.16);
}

fn draw_penguin(pen: &mut Pen, rng: &mut Rng) {
    pen.arrow(-1.05, 0.15, -0.45, 0.15);
    pen.arrow_at(-0.45, 0.15, 0.45, 0.15, 0.3);
    pen.arrow(0.45, 0.15, 1.05, 0.15);
    pen.arc_with(0.0, 0.15, 0.45, PI / 2.0, PI / 2.0, 1.0);
    pen.dot(-0.45, 0.15, 0.035);
    pen.dot(0.45, 0.15, 0.035);
    pen.dot(0.0, 0.15, 0.035);
    pen.wave(0.0, 0.15, 0.0, -0.5, 9.0, 0.05);
    pen.dot(0.0, -0.5, 0.035);
    pen.arrow(0.0, -0.5, 0.75, -0.3);
    pen.arrow(0.75, -0.8, 0.0, -0.5);
    pen.note_align("b", -1.05, 0.33, 0.17, 0.5);
    pen.note_align("s", 1.05, 0.33, 0.17, 0.5);
    pen.note_align("W", 0.0, 0.76, 0.17, 0.5);
    let quarks = ["t", "u, c, t"];
    let quark = *choose(rng, &quarks);
    pen.note_align(quark, -0.22, 0.02, 0.14, 0.5);
    pen.note_align("g", 0.18, -0.2, 0.16, 0.5);
    pen.note_align("q", 0.88, -0.28, 0.15, 0.5);
    pen.note_align("q", 0.88, -0.84, 0.15, 0.5);
    let labels = ["b → s g", "Vtb V*ts", "O(GF αs)"];
    let label = *choose(rng, &labels);
    pen.note(label, -1.0, -0.95, 0.14);
}

fn draw_box(pen: &mut Pen, rng: &mut Rng) {
    let choices: [(&str, &str, &str); 3] = [("K⁰", "s", "d"), ("B⁰", "b", "d"), ("D⁰", "c", "u")];
    let (meson, upper, lower) = *choose(rng, &choices);
    pen.arrow(-1.05, 0.38, -0.42, 0.38);
    pen.arrow(-0.42, 0.38, 0.42, 0.38);
    pen.arrow(0.42, 0.38, 1.05, 0.38);
    pen.arrow(1.05, -0.38, 0.42, -0.38);
    pen.arrow(0.42, -0.38, -0.42, -0.38);
    pen.arrow(-0.42, -0.38, -1.05, -0.38);
    pen.wave(-0.42, 0.38, -0.42, -0.38, 7.0, 0.05);
    pen.wave(0.42, 0.38, 0.42, -0.38, 7.0, 0.05);
    for x in [-0.42, 0.42] {
        pen.dot(x, 0.38, 0.035);
        pen.dot(x, -0.38, 0.035);
    }
    pen.note_align(upper, -0.75, 0.56, 0.16, 0.5);
    pen.note_align(lower, -0.75, -0.58, 0.16, 0.5);
    pen.note_align(lower, 0.75, 0.56, 0.16, 0.5);
    pen.note_align(upper, 0.75, -0.58, 0.16, 0.5);
    pen.note_align("u, c, t", 0.0, 0.56, 0.13, 0.5);
    pen.note_align("W", -0.62, 0.0, 0.16, 0.5);
    pen.note_align("W", 0.62, 0.0, 0.16, 0.5);
    pen.note_align(meson, -1.25, 0.0, 0.18, 0.5);
    let labels = ["Δm", "ΔF = 2", "ε ≈ 2.2×10⁻³"];
    let label = *choose(rng, &labels);
    pen.note(label, -0.3, -1.0, 0.15);
}

fn draw_collider(pen: &mut Pen, rng: &mut Rng) {
    pen.arc_with(0.15, 0.1, 0.85, 0.0, PI, 1.4);
    pen.arc(0.15, 0.1, 0.79);
    pen.arc(-0.52, -0.68, 0.27);
    pen.arc(-0.92, -0.9, 0.1);
    pen.line_weight(-1.3, -1.02, -1.0, -0.96, 0.0, 2.2);
    pen.line(-0.84, -0.84, -0.72, -0.86);
    pen.line(-0.33, -0.49, -0.42, -0.52);
    let turn = rng.next() * 0.6;
    let ips = [1, 2, 5, 8];
    for point in 0..4 {
        let angle = turn + point as f64 * PI / 2.0;
        let cos = angle.cos();
        let sin = angle.sin();
        pen.dot(0.15 + cos * 0.82, 0.1 + sin * 0.82, 0.05);
        pen.line_weight(0.15 + cos * 0.7, 0.1 + sin * 0.7, 0.15 + cos * 0.95, 0.1 + sin * 0.95, 0.0, 1.6);
        pen.note_align(
            &format!("IP{}", ips.get(point).copied().unwrap_or(0)),
            0.15 + cos * 1.12,
            0.1 + sin * 1.12,
            0.13,
            0.5,
        );
    }
    for (angle, radius, way) in [(turn + 0.8, 0.85, 1.0), (turn + 0.8 + PI, 0.79, -1.0)] {
        let x = 0.15 + angle.cos() * radius;
        let y = 0.1 + angle.sin() * radius;
        let along = angle + way * PI / 2.0;
        for side in [0.5, -0.5] {
            pen.line(x, y, x - (along + side).cos() * 0.12, y - (along + side).sin() * 0.12);
        }
    }
    let labels = ["27 km", "C = 26.7 km", "2808 bunches"];
    let label = *choose(rng, &labels);
    pen.note_align(label, 0.15, 0.1, 0.16, 0.5);
    let labels2 = ["√s = 13.6 TeV", "L = 2×10³⁴", "B = 8.3 T"];
    let label2 = *choose(rng, &labels2);
    pen.note_align(label2, 0.15, -0.14, 0.13, 0.5);
    pen.note("LINAC", -1.3, -1.18, 0.12);
}

fn draw_potential(pen: &mut Pen, rng: &mut Rng) {
    let curve = |x: f64| -> f64 { 3.2 * (x * x - 0.5).powi(2) - 0.6 };
    pen.line(-1.15, -0.78, 1.15, -0.78);
    pen.line(0.0, -0.9, 0.0, 0.9);
    let steps = 22usize;
    for step in 0..steps {
        let x0 = -1.05 + (step as f64 * 2.1) / steps as f64;
        let x1 = -1.05 + ((step + 1) as f64 * 2.1) / steps as f64;
        pen.line_weight(x0, curve(x0), x1, curve(x1), 0.0, 1.3);
    }
    let side = if rng.next() < 0.5 { 1.0 } else { -1.0 };
    let valley = side * std::f64::consts::FRAC_1_SQRT_2;
    pen.arc(0.0, curve(0.0) + 0.07, 0.06);
    pen.dot(valley, curve(valley) + 0.07, 0.065);
    pen.dashed(side * 0.1, curve(0.0) + 0.02, valley - side * 0.12, curve(valley) + 0.24, 6.0);
    pen.dashed(valley, -0.78, valley, curve(valley), 5.0);
    pen.note("V(φ)", 0.08, 0.92, 0.16);
    pen.note_align("φ", 1.2, -0.92, 0.16, 0.5);
    pen.note_align("v", valley, -0.92, 0.15, 0.5);
    let labels = ["v = 246 GeV", "μ² < 0", "V = μ²φ² + λφ⁴", "mH² = 2λv²"];
    let label = *choose(rng, &labels);
    pen.note(label, -1.1, -1.12, 0.14);
}

fn draw_running(pen: &mut Pen, rng: &mut Rng) {
    let ox = -0.9;
    let oy = -0.8;
    pen.line(ox, oy, 1.05, oy);
    pen.line(ox, oy, ox, 0.85);
    for tick in 1..=6 {
        let x = ox + tick as f64 * 0.28;
        pen.line(x, oy, x, oy + if tick % 2 == 0 { 0.08 } else { 0.05 });
    }
    let meet = span(rng, 0.5, 0.7);
    let gap = if rng.next() < 0.5 { 0.09 } else { 0.02 };
    let starts = [0.62, 0.05, -0.5];
    let subscripts = ["₁", "₂", "₃"];
    for (index, start) in starts.iter().enumerate() {
        let start = *start;
        let end = -0.02 + (index as f64 - 1.0) * -gap;
        let slope = (end - start) / (meet - ox);
        pen.line_weight(ox, start, 1.0, start + slope * (1.0 - ox), 0.0, if index == 2 { 1.6 } else { 1.0 });
        pen.note_align(
            &format!("α{}⁻¹", subscripts.get(index).copied().unwrap_or("")),
            ox + 0.08,
            start + 0.13,
            0.15,
            0.0,
        );
    }
    pen.dashed(meet, oy, meet, 0.6, 9.0);
    let labels = ["10¹⁶ GeV", "MGUT", "Λ"];
    let label = *choose(rng, &labels);
    pen.note_align(label, meet, oy - 0.14, 0.14, 0.5);
    pen.note_align("log Q", 1.05, oy - 0.14, 0.14, 1.0);
    let labels2 = ["β₀ = 11 − 2n/3", "dα/d ln Q = β(α)", "SUSY ?"];
    let label2 = *choose(rng, &labels2);
    pen.note(label2, 0.0, 0.92, 0.14);
}

fn draw_cherenkov(pen: &mut Pen, rng: &mut Rng) {
    let sine = span(rng, 0.42, 0.6);
    let angle = sine.asin();
    pen.arrow_at(-1.1, 0.0, 1.05, 0.0, 0.92);
    for wave in 0..6 {
        let x = -0.85 + wave as f64 * 0.3;
        pen.arc(x, 0.0, (0.9 - x) * sine);
        pen.dot(x, 0.0, 0.02);
    }
    let reach = 1.75 * angle.cos();
    for side in [1.0, -1.0] {
        pen.line_weight(0.9, 0.0, 0.9 - angle.cos() * reach, side * angle.sin() * reach, 0.0, 1.5);
        let fx = 0.9 - angle.cos() * reach * 0.55;
        let fy = side * angle.sin() * reach * 0.55;
        pen.wave(fx, fy, fx + angle.sin() * 0.5, fy + side * angle.cos() * 0.5, 6.0, 0.035);
    }
    pen.arc_with(0.9, 0.0, 0.3, PI - angle / 2.0, angle / 2.0, 1.0);
    pen.note_align("θ", 0.5, 0.1, 0.15, 0.5);
    pen.note("cos θ = 1/nβ", -1.1, -1.12, 0.15);
    let labels = ["β > 1/n", "n = 1.33", "v > c/n"];
    let label = *choose(rng, &labels);
    pen.note(label, 0.35, 1.02, 0.14);
}

/// Draws one figure centred at `(x, y)`. `toned` figures are the coarse backdrop layer (halftone only).
#[allow(clippy::too_many_arguments)]
pub fn draw_figure(
    kind: FigureKind,
    rng: &mut Rng,
    x: f64,
    y: f64,
    scale: f64,
    rot: f64,
    delay: f64,
    toned: bool,
) -> Figures {
    let mut pen = if toned {
        Pen::with_mix(x, y, scale, rot, delay, TONE_MIX, TONE_HEAVY)
    } else {
        Pen::new(x, y, scale, rot, delay)
    };
    match kind {
        FigureKind::Orbit => draw_orbit(&mut pen, rng),
        FigureKind::Starmap => draw_starmap(&mut pen, rng),
        FigureKind::Lattice => draw_lattice(&mut pen, rng),
        FigureKind::Cell => draw_cell(&mut pen, rng),
        FigureKind::Molecule => draw_molecule(&mut pen, rng),
        FigureKind::Detector => draw_detector(&mut pen, rng),
        FigureKind::Feynman => draw_feynman(&mut pen, rng),
        FigureKind::Paths => draw_paths(&mut pen, rng),
        FigureKind::Draft => draw_draft(&mut pen, rng),
        FigureKind::Shower => draw_shower(&mut pen, rng),
        FigureKind::Decay => draw_decay(&mut pen, rng),
        FigureKind::Bubble => draw_bubble(&mut pen, rng),
        FigureKind::Spectrum => draw_spectrum(&mut pen, rng),
        FigureKind::Penguin => draw_penguin(&mut pen, rng),
        FigureKind::Box => draw_box(&mut pen, rng),
        FigureKind::Collider => draw_collider(&mut pen, rng),
        FigureKind::Potential => draw_potential(&mut pen, rng),
        FigureKind::Running => draw_running(&mut pen, rng),
        FigureKind::Cherenkov => draw_cherenkov(&mut pen, rng),
    }
    if toned {
        Figures { shapes: pen.shapes, notes: Vec::new() }
    } else {
        Figures { shapes: pen.shapes, notes: pen.notes }
    }
}

#[derive(Clone, Copy, Debug)]
struct FreeCell {
    x: f64,
    y: f64,
    scale: f64,
}

fn free_cells(half_w: f64, half_h: f64, aspect: f64, rng: &mut Rng) -> Vec<FreeCell> {
    let frame_h = half_h.max(0.6).max(half_w.max(0.8) / aspect) * WIDE_MARGIN * FRAME_SPILL;
    let frame_w = frame_h * aspect;
    let cell = (frame_w.min(frame_h) / 1.1).clamp(2.4, 5.0);
    let columns = (((frame_w * 2.0) / cell).round() as i64).max(1) as usize;
    let rows = (((frame_h * 2.0) / cell).round() as i64).max(1) as usize;
    let cell_w = (frame_w * 2.0) / columns as f64;
    let cell_h = (frame_h * 2.0) / rows as f64;
    let mut cells = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let x0 = -frame_w + column as f64 * cell_w;
            let y0 = -frame_h + row as f64 * cell_h;
            if x0 < half_w + 0.15 && x0 + cell_w > -half_w - 0.15 && y0 < half_h + 0.15 && y0 + cell_h > -half_h - 0.15
            {
                continue;
            }
            cells.push(FreeCell {
                x: x0 + cell_w / 2.0,
                y: y0 + cell_h / 2.0,
                scale: 2.4_f64.min(cell_w.min(cell_h) / (2.0 * FIGURE_REACH)),
            });
        }
    }
    rng.shuffle(&mut cells);
    cells
}

/// `planMetaphorFigures`.
pub fn plan_figures(bounds: &Rect, rng: &mut Rng, amount: f64, interlude: bool, aspect: f64) -> Figures {
    let mut figures = Figures::default();
    if amount <= 0.0 {
        return figures;
    }
    let half_w = (bounds.x1 - bounds.x0) / 2.0;
    let half_h = (bounds.y1 - bounds.y0) / 2.0;
    let reach = half_w.max(half_h).max(2.0);
    let cells = if interlude { Vec::new() } else { free_cells(half_w, half_h, aspect.clamp(0.25, 4.0), rng) };
    let wanted = if !cells.is_empty() {
        cells.len() as f64 * 0.5 * amount.min(1.5) + rng.next() * 0.6
    } else {
        1.6 * amount + rng.next() * 0.9
    };
    let total = if interlude {
        STAGE_SLOTS.len().min(1 + (amount + 0.5).floor() as usize)
    } else {
        (wanted + 0.5).floor().clamp(1.0, 4.0) as usize
    };
    let mut kinds = FIGURE_KINDS;
    rng.shuffle(&mut kinds);
    let mut sides = [0usize, 1, 2, 3];
    rng.shuffle(&mut sides);
    let under_x = span(rng, -0.35, 0.35) * half_w;
    let under_y = span(rng, -0.35, 0.35) * half_h;
    let under_scale = reach * (if interlude { 0.6 } else { 0.85 }) * span(rng, 0.85, 1.2);
    let under_rot = span(rng, -0.3, 0.3);
    let under_kind = kinds.get(total).copied().unwrap_or(FigureKind::Orbit);
    let under = draw_figure(under_kind, rng, under_x, under_y, under_scale, under_rot, 0.0, true);
    figures.shapes.extend(under.shapes);
    for index in 0..total {
        let mut scale = (if interlude { 1.2 } else { (reach * 0.36).clamp(1.0, 2.0) }) * span(rng, 0.85, 1.15);
        let x: f64;
        let y: f64;
        if interlude {
            let slot = STAGE_SLOTS[index % STAGE_SLOTS.len()];
            x = slot.0 * half_w + span(rng, -0.25, 0.25);
            y = slot.1 * half_h + span(rng, -0.3, 0.3);
        } else if let Some(cell) = cells.get(index) {
            let fit = span(rng, 0.7, 0.95);
            scale = (cell.scale * fit).max(0.8);
            let dx = span(rng, -1.0, 1.0) * cell.scale * (1.0 - fit) * FIGURE_REACH;
            let dy = span(rng, -1.0, 1.0) * cell.scale * (1.0 - fit) * FIGURE_REACH;
            x = cell.x + dx;
            y = cell.y + dy;
        } else {
            let out = scale * FIGURE_REACH + 0.2;
            let side = sides.get(index).copied().unwrap_or(0);
            let along = span(rng, -0.7, 0.7);
            x = if side < 2 { along * half_w } else { (if side == 2 { -1.0 } else { 1.0 }) * (half_w + out) };
            y = if side < 2 { (if side == 0 { 1.0 } else { -1.0 }) * (half_h + out) } else { along * half_h };
        }
        let rot = span(rng, -0.12, 0.12);
        let kind = kinds.get(index % kinds.len()).copied().unwrap_or(FigureKind::Orbit);
        let figure = draw_figure(kind, rng, x, y, scale, rot, 0.3 + index as f64 * 0.7, false);
        figures.shapes.extend(figure.shapes);
        figures.notes.extend(figure.notes);
    }
    figures.shapes.truncate(FIGURE_LIMIT);
    figures
}

fn pad2(value: f64) -> String {
    format!("{:0>2}", value.floor().max(0.0) as i64)
}

fn timecode(seconds: f64) -> String {
    format!("{}:{}", pad2(seconds / 60.0), pad2(seconds % 60.0))
}

fn tone_shape(shapes: &mut Vec<Shape>, shape: u8, x: f64, y: f64, sx: f64, sy: f64, rot: f64, param: f64, tone: f64) {
    let mut item = static_shape(shape);
    item.x = x;
    item.y = y;
    item.sx = sx;
    item.sy = sy;
    item.rot = rot;
    item.param = param;
    item.ink = 0.0;
    item.accent = 0.0;
    item.tone = tone;
    shapes.push(item);
}

pub struct CueInfo {
    pub index: i64,
    pub time: f64,
}

/// `planMetaphorBackdrop`: the halftone cloud/layer behind the words and the marginal furniture.
pub fn plan_backdrop(bounds: &Rect, rng: &mut Rng, amount: f64, interlude: bool, info: CueInfo) -> Figures {
    let half_w = (bounds.x1 - bounds.x0) / 2.0;
    let half_h = (bounds.y1 - bounds.y0) / 2.0;
    let reach = half_w.max(half_h).max(2.0);
    let mut shapes: Vec<Shape> = Vec::new();
    if amount > 0.0 {
        let layers = ["band", "band", "grid", "arcs", "dots", "plain"];
        let layer = *choose(rng, &layers);
        if layer == "band" {
            let upright = rng.next() < 0.3;
            let half = (if upright { half_w } else { half_h }) * span(rng, 0.3, 0.75);
            let shift = (if upright { half_w } else { half_h }) * span(rng, -0.7, 0.7);
            let tone = span(rng, 0.3, 0.5);
            let tilted = rng.next() < 0.4;
            let tilt = if tilted { span(rng, -0.2, 0.2) } else { 0.0 };
            tone_shape(
                &mut shapes,
                SHAPE_BAR,
                if upright { shift } else { 0.0 },
                if upright { 0.0 } else { shift },
                reach * 9.0,
                half,
                (if upright { PI / 2.0 } else { 0.0 }) + tilt,
                0.0,
                tone,
            );
        } else if layer == "grid" {
            let pitch = 1.0_f64.max(reach / 3.5);
            let columns = (((half_w + pitch * 2.0) / pitch).ceil() as i64).clamp(1, 7) as i32;
            let rows = (((half_h + pitch * 2.0) / pitch).ceil() as i64).clamp(1, 5) as i32;
            for column in -columns..=columns {
                tone_shape(
                    &mut shapes,
                    SHAPE_BAR,
                    column as f64 * pitch,
                    0.0,
                    rows as f64 * pitch,
                    0.022,
                    PI / 2.0,
                    0.0,
                    if column == 0 { 0.8 } else { 0.4 },
                );
            }
            for row in -rows..=rows {
                tone_shape(
                    &mut shapes,
                    SHAPE_BAR,
                    0.0,
                    row as f64 * pitch,
                    columns as f64 * pitch,
                    0.022,
                    0.0,
                    0.0,
                    if row == 0 { 0.8 } else { 0.4 },
                );
            }
        } else if layer == "arcs" {
            let cx = (if rng.next() < 0.5 { -1.0 } else { 1.0 }) * (half_w + reach * 0.6);
            let cy = (if rng.next() < 0.5 { -1.0 } else { 1.0 }) * (half_h + reach * 0.4);
            for ring in 1..=5 {
                tone_shape(&mut shapes, SHAPE_ARC, cx, cy, (reach * 0.7 * ring as f64) / ARC_AT, 2.5, 0.0, 1.0, 0.55);
            }
        } else if layer == "dots" {
            let pitch = 0.9_f64.max(reach / 3.0);
            let skew = if rng.next() < 0.5 { 0.5 } else { 0.0 };
            for row in -2..=2 {
                for column in -3..=3 {
                    tone_shape(
                        &mut shapes,
                        SHAPE_BLOB,
                        (column as f64 + if row % 2 == 0 { 0.0 } else { skew }) * pitch,
                        row as f64 * pitch * 0.87,
                        0.2,
                        0.2,
                        0.0,
                        0.0,
                        1.0,
                    );
                }
            }
        }
    }
    shapes.truncate(BACKDROP_LIMIT);
    if interlude {
        return Figures { shapes, notes: Vec::new() };
    }
    let mut pen = Pen::new(0.0, 0.0, 1.0, 0.0, 0.0);
    let furniture = ["rules", "rules", "crop", "margin", "none"];
    let furniture = *choose(rng, &furniture);
    let left = -half_w - 0.1;
    let right = half_w + 0.1;
    let size = (reach * 0.07).clamp(0.2, 0.34);
    match furniture {
        "rules" => {
            pen.line_weight(left, half_h + 0.3, right, half_h + 0.3, 0.0, 2.6);
            pen.line(left, -half_h - 0.3, right, -half_h - 0.3);
            pen.note(&pad2(info.index as f64), left, half_h + 0.3 + size * 0.95, size);
            pen.note_align(&timecode(info.time), right, -half_h - 0.3 - size * 0.95, size, 1.0);
        }
        "crop" => {
            for sx in [-1.0_f64, 1.0] {
                for sy in [-1.0_f64, 1.0] {
                    let x = sx * (half_w + 0.3);
                    let y = sy * (half_h + 0.3);
                    pen.line(x + sx * 0.12, y, x + sx * 0.5, y);
                    pen.line(x, y + sy * 0.12, x, y + sy * 0.5);
                }
            }
            pen.note_align(
                &format!("{} — {}", pad2(info.index as f64), timecode(info.time)),
                0.0,
                -half_h - 0.3 - size * 1.1,
                size,
                0.5,
            );
        }
        "margin" => {
            let x = left - 0.3;
            pen.line_weight(x, -half_h, x, half_h, 0.0, 1.8);
            for tick in 0..=4 {
                let y = -half_h + (tick as f64 * half_h) / 2.0;
                pen.line(x, y, x + if tick % 2 == 0 { 0.22 } else { 0.12 }, y);
            }
            pen.note_rot(
                &format!("{} / {}", pad2(info.index as f64), timecode(info.time)),
                x - size * 0.9,
                half_h,
                size,
                1.0,
                PI / 2.0,
            );
        }
        _ => {}
    }
    let mut all_shapes = shapes;
    all_shapes.extend(pen.shapes);
    Figures { shapes: all_shapes, notes: pen.notes }
}

/// Places note glyphs along their note's baseline direction.
pub fn layout_notes(notes: &[Note], measure: &mut dyn FnMut(&str) -> f64) -> Vec<NoteGlyph> {
    let mut glyphs = Vec::new();
    for note in notes {
        let chars: Vec<String> = note.text.chars().map(String::from).collect();
        let advances: Vec<f64> = chars.iter().map(|char| measure(char.as_str()) * note.size).collect();
        let total: f64 = advances.iter().sum();
        let cos = note.rot.cos();
        let sin = note.rot.sin();
        let mut pen = -total * note.align;
        for (index, char) in chars.into_iter().enumerate() {
            let advance = advances.get(index).copied().unwrap_or(0.0);
            let along = pen + advance / 2.0;
            pen += advance;
            if char.trim().is_empty() {
                continue;
            }
            glyphs.push(NoteGlyph {
                char,
                x: note.x + along * cos,
                y: note.y + along * sin,
                size: note.size,
                rot: note.rot,
                born: note.born,
            });
        }
    }
    glyphs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_are_deterministic_and_bounded() {
        let bounds = Rect::new(-2.0, -1.0, 2.0, 1.0);
        let mut first = Rng::new("metaphor-figures");
        let mut second = Rng::new("metaphor-figures");
        let a = plan_figures(&bounds, &mut first, 1.0, false, 1.6);
        let b = plan_figures(&bounds, &mut second, 1.0, false, 1.6);
        assert_eq!(a.shapes.len(), b.shapes.len());
        assert_eq!(a.notes.len(), b.notes.len());
        assert!(a.shapes.len() <= FIGURE_LIMIT);
        for (left, right) in a.shapes.iter().zip(&b.shapes) {
            assert_eq!(left.x.to_bits(), right.x.to_bits());
            assert_eq!(left.y.to_bits(), right.y.to_bits());
            assert_eq!(left.born.to_bits(), right.born.to_bits());
        }
        let mut zero_rng = Rng::new("x");
        let zero = plan_figures(&bounds, &mut zero_rng, 0.0, true, 1.6);
        assert!(zero.shapes.is_empty() && zero.notes.is_empty());
    }

    #[test]
    fn backdrop_layers_stay_within_the_limit_and_notes_layout() {
        let bounds = Rect::new(-2.0, -0.5, 2.0, 0.5);
        let mut rng = Rng::new("metaphor-backdrop");
        let backdrop = plan_backdrop(&bounds, &mut rng, 1.0, false, CueInfo { index: 2, time: 65.0 });
        assert!(backdrop.shapes.len() <= BACKDROP_LIMIT + 16);
        let notes = vec![Note { text: "ab".into(), x: 0.0, y: 0.0, size: 0.2, rot: 0.0, align: 0.5, born: 0.3 }];
        let mut measure = |text: &str| if text == " " { 0.4_f64 } else { 0.6_f64 };
        let glyphs = layout_notes(&notes, &mut measure);
        assert_eq!(glyphs.len(), 2);
        assert!(glyphs[0].x < 0.0 && glyphs[1].x > 0.0);
        assert_eq!(timecode(65.0), "01:05");
        assert_eq!(pad2(7.0), "07");
    }
}
