#![allow(clippy::approx_constant)]

// Metaphor's additive ink field (`metaphorShaders.ts` glyph/shape passes): glyph quads and the
// planned blob/ring/bar/arc/wave instances are evaluated per field pixel with the exact shader
// formulas and accumulated additively into R (ink), G (tone) and B (accent ink), plus the
// accent-colour tint buffer (rgb = colour * accent ink; its alpha equals B).
//
// The field is rasterised in screen space at the render pixel ratio; the camera projection maps
// field-pixel centres back to world coordinates, so the same camera/roll/zoom drives the quads.

use std::sync::Arc;

use super::camera::Pose;
use super::math::{fract_f32, shake_field_f32, shake_time, smoothstep, step};
use super::parallel::fill_rows;
use super::shapes::{SHAPE_ARC, SHAPE_BAR, SHAPE_BLOB, SHAPE_RING, SHAPE_WAVE, ShapeInstance};
use super::text::{GLYPH_WORLD, GlyphCell};

const STROKE: f32 = 0.016;
const FRINGE_SHAPE: f32 = 0.11;
const SHAPE_MARGIN: f32 = 0.2;
const NOTE_FRINGE: f32 = 0.05;
const NOTE_SHAKE: f32 = 0.6;
const GLYPH_DEGREES: f32 = 6.2832;

/// One additive field texel. `accent` is also the tint buffer's alpha.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Texel {
    pub ink: f32,
    pub tone: f32,
    pub accent: f32,
    pub tint: [f32; 3],
}

/// One contribution of a glyph or shape fragment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Write {
    pub ink: f32,
    pub tone: f32,
    pub accent: f32,
}

#[derive(Default)]
pub struct InkField {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Texel>,
    shake: Vec<[f32; 2]>,
}

#[derive(Clone, Copy)]
struct Taps {
    i00: usize,
    i10: usize,
    i01: usize,
    i11: usize,
    tx: f32,
    ty: f32,
}

#[derive(Clone, Copy)]
struct Bounds {
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
}

impl InkField {
    pub fn begin(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        let count = width.saturating_mul(height);
        self.pixels.clear();
        self.pixels.resize(count, Texel::default());
        self.shake.clear();
        self.shake.resize(count, [0.0; 2]);
    }

    #[inline]
    fn taps(&self, u: f32, v: f32) -> Option<Taps> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let fx = u * self.width as f32 - 0.5;
        let fy = (1.0 - v) * self.height as f32 - 0.5;
        let x0 = fx.floor();
        let y0 = fy.floor();
        let tx = fx - x0;
        let ty = fy - y0;
        let max_x = self.width as i32 - 1;
        let max_y = self.height as i32 - 1;
        let ix0 = (x0 as i32).clamp(0, max_x) as usize;
        let ix1 = (x0 as i32 + 1).clamp(0, max_x) as usize;
        let iy0 = (y0 as i32).clamp(0, max_y) as usize;
        let iy1 = (y0 as i32 + 1).clamp(0, max_y) as usize;
        Some(Taps {
            i00: iy0 * self.width + ix0,
            i10: iy0 * self.width + ix1,
            i01: iy1 * self.width + ix0,
            i11: iy1 * self.width + ix1,
            tx,
            ty,
        })
    }

    #[inline]
    fn texel(&self, index: usize) -> Texel {
        self.pixels.get(index).copied().unwrap_or_default()
    }

    /// Bilinear field sample at bottom-origin UV, clamped to edge like the WebGL render target.
    pub fn sample_uv(&self, u: f32, v: f32) -> Texel {
        let Some(taps) = self.taps(u, v) else {
            return Texel::default();
        };
        let a = self.texel(taps.i00);
        let b = self.texel(taps.i10);
        let c = self.texel(taps.i01);
        let d = self.texel(taps.i11);
        let component = |p00: f32, p10: f32, p01: f32, p11: f32| {
            let top = p00 + (p10 - p00) * taps.tx;
            let bottom = p01 + (p11 - p01) * taps.tx;
            top + (bottom - top) * taps.ty
        };
        Texel {
            ink: component(a.ink, b.ink, c.ink, d.ink),
            tone: component(a.tone, b.tone, c.tone, d.tone),
            accent: component(a.accent, b.accent, c.accent, d.accent),
            tint: [
                component(a.tint[0], b.tint[0], c.tint[0], d.tint[0]),
                component(a.tint[1], b.tint[1], c.tint[1], d.tint[1]),
                component(a.tint[2], b.tint[2], c.tint[2], d.tint[2]),
            ],
        }
    }

    /// Only the two channels the develop pass differentiates: R ink and B accent.
    pub fn sample_ink_accent(&self, u: f32, v: f32) -> (f32, f32) {
        let Some(taps) = self.taps(u, v) else {
            return (0.0, 0.0);
        };
        let a = self.texel(taps.i00);
        let b = self.texel(taps.i10);
        let c = self.texel(taps.i01);
        let d = self.texel(taps.i11);
        let component = |p00: f32, p10: f32, p01: f32, p11: f32| {
            let top = p00 + (p10 - p00) * taps.tx;
            let bottom = p01 + (p11 - p01) * taps.tx;
            top + (bottom - top) * taps.ty
        };
        (component(a.ink, b.ink, c.ink, d.ink), component(a.accent, b.accent, c.accent, d.accent))
    }
}

#[derive(Clone, Debug)]
pub struct GlyphEntry {
    pub cell: Arc<GlyphCell>,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub rot: f32,
    pub t0: f32,
    pub seed: f32,
    pub note: bool,
    pub accent: bool,
    pub tint: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct FieldParams {
    pub pose: Pose,
    /// Camera aspect: CSS stage width / height.
    pub camera_aspect: f32,
    pub width: usize,
    pub height: usize,
    pub fluid_time: f64,
    /// `tuning.flow` (drives the shape and note wobble amplitude).
    pub flow: f32,
    /// Glyph uniform `uTime` (safe playback time).
    pub glyph_time: f32,
    pub glyph_reveal: f32,
    pub glyph_melt: f32,
    pub glyph_pop: f32,
    pub accent: [f32; 3],
}

struct View {
    half_w: f32,
    half_h: f32,
    px: f32,
    py: f32,
    cos: f32,
    sin: f32,
    fx_scale: f32,
    fy_scale: f32,
    inv_fx: f32,
    inv_fy: f32,
}

impl View {
    fn new(params: &FieldParams) -> Self {
        let pose = params.pose;
        let width = params.width as f32;
        let height = params.height as f32;
        let tan_half = ((pose.fov as f32) * std::f32::consts::PI / 360.0).tan().max(1e-6);
        let depth = if pose.distance.is_finite() && pose.distance > 1e-6 { pose.distance as f32 } else { 1e-6 };
        let aspect =
            if params.camera_aspect.is_finite() && params.camera_aspect > 1e-6 { params.camera_aspect } else { 1.0 };
        let fx_scale = width / (2.0 * depth * tan_half * aspect);
        let fy_scale = height / (2.0 * depth * tan_half);
        let fx_scale = if fx_scale.is_finite() && fx_scale.abs() > 1e-12 { fx_scale } else { 1.0 };
        let fy_scale = if fy_scale.is_finite() && fy_scale.abs() > 1e-12 { fy_scale } else { 1.0 };
        Self {
            half_w: width * 0.5,
            half_h: height * 0.5,
            px: pose.x as f32,
            py: pose.y as f32,
            cos: (pose.roll as f32).cos(),
            sin: (pose.roll as f32).sin(),
            fx_scale,
            fy_scale,
            inv_fx: 1.0 / fx_scale,
            inv_fy: 1.0 / fy_scale,
        }
    }

    #[inline]
    fn field_to_world(&self, fx: f32, fy: f32) -> (f32, f32) {
        let lx = (fx - self.half_w) * self.inv_fx;
        let ly = (self.half_h - fy) * self.inv_fy;
        (self.px + lx * self.cos - ly * self.sin, self.py + lx * self.sin + ly * self.cos)
    }

    #[inline]
    fn world_to_field(&self, wx: f32, wy: f32) -> (f32, f32) {
        let dx = wx - self.px;
        let dy = wy - self.py;
        let lx = dx * self.cos + dy * self.sin;
        let ly = -dx * self.sin + dy * self.cos;
        (self.half_w + lx * self.fx_scale, self.half_h - ly * self.fy_scale)
    }
}

/// Bounding box (inclusive pixel indices) of the screen projection of four world corners.
fn pixel_bounds(view: &View, corners: [(f32, f32); 4], width: usize, height: usize) -> Option<Bounds> {
    if width == 0 || height == 0 {
        return None;
    }
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (wx, wy) in corners {
        let (fx, fy) = view.world_to_field(wx, wy);
        min_x = min_x.min(fx);
        min_y = min_y.min(fy);
        max_x = max_x.max(fx);
        max_y = max_y.max(fy);
    }
    if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
        return None;
    }
    if max_x < 0.0 || max_y < 0.0 || min_x > width as f32 || min_y > height as f32 {
        return None;
    }
    let max_ix = width as i32 - 1;
    let max_iy = height as i32 - 1;
    let x0 = (min_x.floor() as i32).clamp(0, max_ix) as usize;
    let x1 = (max_x.ceil() as i32).clamp(0, max_ix) as usize;
    let y0 = (min_y.floor() as i32).clamp(0, max_iy) as usize;
    let y1 = (max_y.ceil() as i32).clamp(0, max_iy) as usize;
    Some(Bounds { x0, x1, y0, y1 })
}

/// The shape fragment shader's contribution at local point `(lx, ly)` (after the shared shake).
#[allow(clippy::too_many_arguments)]
pub fn shape_write(
    shape: u8,
    lx: f32,
    ly: f32,
    sx: f32,
    sy: f32,
    param: f32,
    ink: f32,
    tone: f32,
    accent: f32,
) -> Write {
    let inked = (ink + accent).min(1.0);
    match shape {
        SHAPE_BLOB => {
            let qx = lx / sx;
            let qy = ly / sy;
            let k = (1.0 - (qx * qx + qy * qy)).max(0.0);
            let k2 = k * k;
            let core = k2 * k * 1.45;
            let halo = k2 * 0.55;
            Write { ink: core * ink, tone: k2 * tone * 0.6 + halo * (ink + accent), accent: core * accent }
        }
        SHAPE_RING => {
            let rx = lx / sx;
            let ry = ly / sy;
            let band = ((rx * rx + ry * ry).sqrt() - 0.88).abs();
            let core = 1.0 - smoothstep(0.012, 0.03, band);
            let halo = 1.0 - smoothstep(0.02, 0.12, band);
            Write { ink: core * ink, tone: core * tone + halo * 0.35, accent: core * accent }
        }
        SHAPE_BAR | SHAPE_ARC | SHAPE_WAVE => {
            let reach;
            let distance;
            let mut cut = 1.0_f32;
            if shape == SHAPE_BAR {
                reach = sy;
                distance = ly.abs().max(lx.abs() - sx + reach);
                if param > 0.5 {
                    cut = step(fract_f32((lx / sx * 0.5 + 0.5) * param + 0.25), 0.55);
                }
            } else if shape == SHAPE_ARC {
                reach = STROKE * sy;
                distance = ((lx * lx + ly * ly).sqrt() - 0.9 * sx).abs();
                cut = step(ly.atan2(lx).abs(), param * 3.14159 + 0.001);
            } else {
                reach = STROKE;
                let phase = 1.5708 * param * (lx / sx + 1.0);
                let amplitude = sy * 0.75;
                let slope = amplitude * phase.cos() * 1.5708 * param / sx;
                distance = (ly - amplitude * phase.sin()).abs() / (1.0 + slope * slope).sqrt();
                cut = step(lx.abs(), sx);
            }
            let soft = reach.min(STROKE);
            let core = (1.0 - smoothstep(reach - soft * 0.8, reach + soft * 1.4, distance)) * cut;
            let halo = (1.0 - smoothstep(reach, reach + FRINGE_SHAPE, distance)) * cut * (inked * 0.55).max(tone * 0.4);
            Write { ink: core * ink, tone: core * tone + halo, accent: core * accent }
        }
        _ => Write::default(),
    }
}

struct PreparedShape {
    shape: u8,
    x: f32,
    y: f32,
    cos: f32,
    sin: f32,
    sx: f32,
    sy: f32,
    ext_x: f32,
    ext_y: f32,
    ink: f32,
    tone: f32,
    accent: f32,
    param: f32,
    bounds: Bounds,
}

fn prepare_shape(view: &View, instance: &ShapeInstance, width: usize, height: usize) -> Option<PreparedShape> {
    let sx = instance.sx as f32;
    let sy = instance.sy as f32;
    if !sx.is_finite() || !sy.is_finite() || sx.abs() < 1e-9 || sy.abs() < 1e-9 {
        return None;
    }
    let x = instance.x as f32;
    let y = instance.y as f32;
    let rot = instance.rot as f32;
    let cos = rot.cos();
    let sin = rot.sin();
    let ext_x = sx + SHAPE_MARGIN;
    let ext_y = if instance.shape == SHAPE_ARC { sx + SHAPE_MARGIN } else { sy + SHAPE_MARGIN };
    let corners = [
        (x - ext_x * cos + ext_y * sin, y - ext_x * sin - ext_y * cos),
        (x + ext_x * cos + ext_y * sin, y + ext_x * sin - ext_y * cos),
        (x + ext_x * cos - ext_y * sin, y + ext_x * sin + ext_y * cos),
        (x - ext_x * cos - ext_y * sin, y - ext_x * sin + ext_y * cos),
    ];
    let bounds = pixel_bounds(view, corners, width, height)?;
    Some(PreparedShape {
        shape: instance.shape,
        x,
        y,
        cos,
        sin,
        sx,
        sy,
        ext_x,
        ext_y,
        ink: instance.ink as f32,
        tone: instance.tone as f32,
        accent: instance.accent as f32,
        param: instance.param as f32,
        bounds,
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_shape_row(
    shape: &PreparedShape,
    row: &mut [Texel],
    y: usize,
    width: usize,
    view: &View,
    params: &FieldParams,
    shake: &[[f32; 2]],
) {
    let fy = y as f32 + 0.5;
    let base = y * width;
    for (ix, texel) in row.iter_mut().enumerate().take(shape.bounds.x1 + 1).skip(shape.bounds.x0) {
        let fx = ix as f32 + 0.5;
        let (wx, wy) = view.field_to_world(fx, fy);
        let dx = wx - shape.x;
        let dy = wy - shape.y;
        let v_lx = dx * shape.cos + dy * shape.sin;
        let v_ly = -dx * shape.sin + dy * shape.cos;
        if v_lx.abs() > shape.ext_x || v_ly.abs() > shape.ext_y {
            continue;
        }
        let [shake_x, shake_y] = shake.get(base + ix).copied().unwrap_or([0.0, 0.0]);
        let lx = v_lx + shake_x * shape.cos + shake_y * shape.sin;
        let ly = v_ly + shake_y * shape.cos - shake_x * shape.sin;
        let write =
            shape_write(shape.shape, lx, ly, shape.sx, shape.sy, shape.param, shape.ink, shape.tone, shape.accent);
        if write.ink == 0.0 && write.tone == 0.0 && write.accent == 0.0 {
            continue;
        }
        texel.ink += write.ink;
        texel.tone += write.tone;
        texel.accent += write.accent;
        if write.accent != 0.0 {
            texel.tint[0] += params.accent[0] * write.accent;
            texel.tint[1] += params.accent[1] * write.accent;
            texel.tint[2] += params.accent[2] * write.accent;
        }
    }
}

/// Per-entry glyph timing (the vertex/fragment `on`, `set`, `bulge`, `keep` terms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphAnim {
    pub note: bool,
    pub accent: bool,
    pub on: f32,
    pub set: f32,
    pub bulge: f32,
    pub keep: f32,
    pub reveal: f32,
    pub melt: f32,
}

impl GlyphAnim {
    pub fn new(note: bool, accent: bool, t0: f32, time: f32, reveal: f32, melt: f32) -> Self {
        let dt = time - t0;
        let on = if dt >= 0.0 { 1.0 } else { 0.0 };
        let age = dt.max(0.0);
        let set = on * (1.0 - (-age * 4.5).exp());
        let bulge = on * (-age * 1.5).exp();
        Self { note, accent, on, set, bulge, keep: 1.0 - melt, reveal, melt }
    }

    pub fn write(&self, tight: f32, wide: f32, fringe: f32) -> Write {
        if self.note {
            let ink = tight * self.on * self.keep * self.keep * 1.12;
            let tone = (wide.max(fringe) * 1.6).min(0.55) * self.on * self.keep;
            Write { ink, tone, accent: 0.0 }
        } else {
            let keep = self.keep;
            let ink = tight * self.set * keep * keep
                + wide * (self.bulge * 1.25 + 0.3 * self.set + 0.9 * self.melt * self.set) * keep;
            let tone = (tight * (1.0 - self.set) * 0.85 + wide * (0.3 + 0.45 * self.set)) * self.reveal * keep;
            if self.accent { Write { ink: 0.0, tone, accent: ink } } else { Write { ink, tone, accent: 0.0 } }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn note_fringe(cell: &GlyphCell, qx: f32, qy: f32, shaken_x: f32, shaken_y: f32, cos: f32, sin: f32, half: f32) -> f32 {
    let mut fringe = 0.0_f32;
    for index in 0..6 {
        let angle = index as f32 * 1.0472 + 0.3;
        let ox = angle.cos() * NOTE_FRINGE;
        let oy = angle.sin() * NOTE_FRINGE;
        let oqx = (ox * cos + oy * sin) / half;
        let oqy = (-ox * sin + oy * cos) / half;
        let inside_x = qx + oqx;
        let inside_y = qy + oqy;
        if inside_x.abs().max(inside_y.abs()) <= 1.0 {
            let sample = cell.sample_wide(shaken_x + oqx, shaken_y + oqy);
            fringe = fringe.max(sample);
        }
    }
    fringe
}

struct PreparedGlyph<'a> {
    glyph: &'a GlyphEntry,
    base_x: f32,
    base_y: f32,
    cos: f32,
    sin: f32,
    half: f32,
    anim: GlyphAnim,
    bounds: Bounds,
}

fn prepare_glyph<'a>(
    view: &View,
    params: &FieldParams,
    glyph: &'a GlyphEntry,
    width: usize,
    height: usize,
) -> Option<PreparedGlyph<'a>> {
    if glyph.size <= 0.0 || !glyph.size.is_finite() {
        return None;
    }
    let rot = glyph.rot;
    let cos = rot.cos();
    let sin = rot.sin();
    let dt = params.glyph_time - glyph.t0;
    let on = dt >= 0.0;
    let age = dt.max(0.0);
    let scale_time = if on { 1.0 + params.glyph_pop * 0.18 * (-age * 2.2).exp() } else { 0.94 };
    let melt = params.glyph_melt;
    let half = glyph.size * GLYPH_WORLD as f32 * 0.5 * scale_time * (1.0 + melt * 0.25);
    if !half.is_finite() || half <= 1e-8 {
        return None;
    }
    let away = glyph.seed * GLYPH_DEGREES;
    let drift = melt * melt * (0.4 + fract_f32(glyph.seed * 7.31) * 0.9) * glyph.size;
    let base_x = glyph.x + away.cos() * drift;
    let base_y = glyph.y + away.sin() * drift;
    let corners = [
        (base_x - half * cos + half * sin, base_y - half * sin - half * cos),
        (base_x + half * cos + half * sin, base_y + half * sin - half * cos),
        (base_x + half * cos - half * sin, base_y + half * sin + half * cos),
        (base_x - half * cos - half * sin, base_y - half * sin + half * cos),
    ];
    let bounds = pixel_bounds(view, corners, width, height)?;
    let anim = GlyphAnim::new(glyph.note, glyph.accent, glyph.t0, params.glyph_time, params.glyph_reveal, melt);
    Some(PreparedGlyph { glyph, base_x, base_y, cos, sin, half, anim, bounds })
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph_row(
    prepared: &PreparedGlyph<'_>,
    row: &mut [Texel],
    y: usize,
    width: usize,
    view: &View,
    shake: &[[f32; 2]],
) {
    let glyph = prepared.glyph;
    let fy = y as f32 + 0.5;
    let base = y * width;
    for (ix, texel) in row.iter_mut().enumerate().take(prepared.bounds.x1 + 1).skip(prepared.bounds.x0) {
        let fx = ix as f32 + 0.5;
        let (wx, wy) = view.field_to_world(fx, fy);
        let dx = wx - prepared.base_x;
        let dy = wy - prepared.base_y;
        let qx = (dx * prepared.cos + dy * prepared.sin) / prepared.half;
        let qy = (-dx * prepared.sin + dy * prepared.cos) / prepared.half;
        if qx.abs() > 1.0 || qy.abs() > 1.0 {
            continue;
        }
        let (shaken_x, shaken_y) = if glyph.note {
            let [raw_x, raw_y] = shake.get(base + ix).copied().unwrap_or([0.0, 0.0]);
            let shake_x = raw_x * NOTE_SHAKE;
            let shake_y = raw_y * NOTE_SHAKE;
            (
                qx + (shake_x * prepared.cos + shake_y * prepared.sin) / prepared.half,
                qy + (-shake_x * prepared.sin + shake_y * prepared.cos) / prepared.half,
            )
        } else {
            (qx, qy)
        };
        let (tight, wide) = glyph.cell.sample(shaken_x, shaken_y);
        let fringe = if glyph.note {
            note_fringe(&glyph.cell, qx, qy, shaken_x, shaken_y, prepared.cos, prepared.sin, prepared.half)
        } else {
            0.0
        };
        let write = prepared.anim.write(tight, wide, fringe);
        if write.ink == 0.0 && write.tone == 0.0 && write.accent == 0.0 {
            continue;
        }
        texel.ink += write.ink;
        texel.tone += write.tone;
        texel.accent += write.accent;
        if write.accent != 0.0 {
            texel.tint[0] += glyph.tint[0] * write.accent;
            texel.tint[1] += glyph.tint[1] * write.accent;
            texel.tint[2] += glyph.tint[2] * write.accent;
        }
    }
}

/// Renders the additive field for one frame. Shapes are written first, then glyphs; addition is
/// commutative, matching the upstream additive blend.
pub fn render_field(field: &mut InkField, params: &FieldParams, glyphs: &[GlyphEntry], shapes: &[ShapeInstance]) {
    field.begin(params.width, params.height);
    let view = View::new(params);
    let tq = shake_time(params.fluid_time);
    let needs_shake = !shapes.is_empty() || glyphs.iter().any(|glyph| glyph.note);
    if needs_shake && params.flow > 0.0 && params.width > 0 && params.height > 0 {
        let shake = &mut field.shake;
        let flow = params.flow;
        fill_rows(shake, params.width, |y, row| {
            let fy = y as f32 + 0.5;
            for (x, slot) in row.iter_mut().enumerate() {
                let (wx, wy) = view.field_to_world(x as f32 + 0.5, fy);
                let [raw_x, raw_y] = shake_field_f32(wx, wy, tq);
                *slot = [raw_x * flow, raw_y * flow];
            }
        });
    }
    let prepared_shapes: Vec<PreparedShape> =
        shapes.iter().filter_map(|instance| prepare_shape(&view, instance, params.width, params.height)).collect();
    let prepared_glyphs: Vec<PreparedGlyph<'_>> =
        glyphs.iter().filter_map(|glyph| prepare_glyph(&view, params, glyph, params.width, params.height)).collect();
    if prepared_shapes.is_empty() && prepared_glyphs.is_empty() {
        return;
    }
    let width = params.width;
    let shake = &field.shake;
    fill_rows(&mut field.pixels, width, |y, row| {
        let shake_row = shake.get(y * width..(y + 1) * width).unwrap_or(&[]);
        for shape in &prepared_shapes {
            if y >= shape.bounds.y0 && y <= shape.bounds.y1 {
                draw_shape_row(shape, row, y, width, &view, params, shake_row);
            }
        }
        for glyph in &prepared_glyphs {
            if y >= glyph.bounds.y0 && y <= glyph.bounds.y1 {
                draw_glyph_row(glyph, row, y, width, &view, shake_row);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::styles::metaphor::shapes::static_shape;

    fn params(width: usize, height: usize) -> FieldParams {
        FieldParams {
            pose: Pose { x: 0.0, y: 0.0, distance: 10.0, roll: 0.0, fov: 30.0 },
            camera_aspect: 1.0,
            width,
            height,
            fluid_time: 0.0,
            flow: 1.0,
            glyph_time: 0.0,
            glyph_reveal: 1.0,
            glyph_melt: 0.0,
            glyph_pop: 1.0,
            accent: [0.2, 0.4, 0.8],
        }
    }

    fn blob(x: f64, y: f64, radius: f64, ink: f64, tone: f64, accent: f64) -> ShapeInstance {
        let shape = static_shape(SHAPE_BLOB);
        ShapeInstance {
            shape: shape.shape,
            x,
            y,
            sx: radius,
            sy: radius,
            rot: shape.rot,
            ink,
            tone,
            accent,
            param: shape.param,
        }
    }

    #[test]
    fn view_round_trips_field_pixels_and_world_points() {
        let params = params(160, 100);
        let view = View::new(&params);
        for (fx, fy) in [(0.5, 0.5), (80.5, 50.5), (159.5, 99.5)] {
            let (wx, wy) = view.field_to_world(fx, fy);
            let (rx, ry) = view.world_to_field(wx, wy);
            assert!((rx - fx).abs() < 1e-3, "{rx} vs {fx}");
            assert!((ry - fy).abs() < 1e-3, "{ry} vs {fy}");
        }
    }

    #[test]
    fn additive_blobs_accumulate_over_one_and_write_tint() {
        let mut field = InkField::default();
        let p = params(128, 128);
        let single = [blob(0.0, 0.0, 1.0, 1.0, 0.3, 0.0)];
        render_field(&mut field, &p, &[], &single);
        let center = field.pixels[64 * 128 + 64];
        assert!(center.ink > 1.0, "blob core must accumulate past one: {}", center.ink);
        assert!(center.tone > 0.6, "blob halo + tone: {}", center.tone);
        assert_eq!(center.accent, 0.0);
        assert_eq!(center.tint, [0.0; 3]);
        assert_eq!(field.pixels[0].ink, 0.0);

        render_field(&mut field, &p, &[], &[single[0].clone(), single[0].clone()]);
        let doubled = field.pixels[64 * 128 + 64];
        assert!((doubled.ink - center.ink * 2.0).abs() < 1e-4);
        assert!((doubled.tone - center.tone * 2.0).abs() < 1e-4);

        let accent = [blob(0.0, 0.0, 1.0, 0.0, 0.0, 1.0)];
        render_field(&mut field, &p, &[], &accent);
        let tinted = field.pixels[64 * 128 + 64];
        assert!(tinted.accent > 1.0);
        assert!((tinted.tint[0] - tinted.accent * p.accent[0]).abs() < 1e-4);
        assert!((tinted.tint[2] - tinted.accent * p.accent[2]).abs() < 1e-4);
    }

    #[test]
    fn offscreen_shapes_are_culled() {
        let mut field = InkField::default();
        let p = params(64, 64);
        let far = [blob(100.0, 0.0, 1.0, 1.0, 1.0, 0.0)];
        render_field(&mut field, &p, &[], &far);
        assert!(field.pixels.iter().all(|texel| *texel == Texel::default()));
    }

    #[test]
    fn shape_formulas_match_the_shader() {
        let blob_center = shape_write(SHAPE_BLOB, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.5, 0.0);
        assert!((blob_center.ink - 1.45).abs() < 1e-5);
        assert!((blob_center.tone - (0.5 * 0.6 + 0.55)).abs() < 1e-5);
        let blob_edge = shape_write(SHAPE_BLOB, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.5, 0.0);
        assert_eq!(blob_edge, Write::default());

        let ring = shape_write(SHAPE_RING, 0.88, 0.0, 1.0, 1.0, 0.0, 0.6, 0.4, 0.0);
        assert!((ring.ink - 0.6).abs() < 1e-4);
        assert!((ring.tone - (0.4 + 0.35)).abs() < 1e-4);
        let ring_out = shape_write(SHAPE_RING, 0.0, 0.0, 1.0, 1.0, 0.0, 0.6, 0.4, 0.0);
        assert_eq!(ring_out, Write::default());

        let bar = shape_write(SHAPE_BAR, 0.0, 0.0, 2.0, 0.05, 0.0, 1.0, 0.2, 0.0);
        assert!((bar.ink - 1.0).abs() < 1e-4);
        assert!((bar.tone - (0.2 + 0.55)).abs() < 1e-4);
        let dash = shape_write(SHAPE_BAR, 0.6, 0.0, 1.0, 0.05, 2.0, 1.0, 0.2, 0.0);
        assert_eq!(dash.ink, 0.0);

        let arc = shape_write(SHAPE_ARC, 0.9, 0.0, 1.0, 2.0, 0.5, 1.0, 0.0, 0.0);
        assert!(arc.ink > 0.99);
        let arc_out = shape_write(SHAPE_ARC, -0.45, 0.7794, 1.0, 2.0, 0.5, 1.0, 0.0, 0.0);
        assert_eq!(arc_out.ink, 0.0);
        let arc_short = shape_write(SHAPE_ARC, -0.9, 0.0, 1.0, 2.0, 0.0, 1.0, 0.0, 0.0);
        assert_eq!(arc_short.ink, 0.0);

        let wave = shape_write(SHAPE_WAVE, 0.0, 0.0, 1.0, 0.1, 2.0, 1.0, 0.0, 0.0);
        assert!(wave.ink > 0.99);
        let wave_out = shape_write(SHAPE_WAVE, 0.0, 0.5, 1.0, 0.1, 2.0, 1.0, 0.0, 0.0);
        assert_eq!(wave_out.ink, 0.0);
        let wave_cut = shape_write(SHAPE_WAVE, 1.5, 0.0, 1.0, 0.1, 2.0, 1.0, 0.0, 0.0);
        assert_eq!(wave_cut.ink, 0.0);
    }

    #[test]
    fn glyph_animation_condenses_wide_into_tight_and_keeps_a_tone_shadow() {
        let at_onset = GlyphAnim::new(false, false, 0.0, 0.0, 1.0, 0.0);
        let write = at_onset.write(0.0, 1.0, 0.0);
        assert!((write.ink - 1.25).abs() < 1e-4, "bulge ink: {}", write.ink);
        let shadow = at_onset.write(1.0, 0.0, 0.0);
        assert!((shadow.tone - 0.85).abs() < 1e-4);

        let late = GlyphAnim::new(false, false, 0.0, 10.0, 1.0, 0.0);
        let settled = late.write(1.0, 1.0, 0.0);
        assert!((settled.ink - 1.3).abs() < 1e-3, "settled ink: {}", settled.ink);
        assert!((settled.tone - 0.75).abs() < 1e-3, "settled tone: {}", settled.tone);

        let accent = GlyphAnim::new(false, true, 0.0, 10.0, 1.0, 0.0).write(1.0, 0.5, 0.0);
        assert_eq!(accent.ink, 0.0);
        assert!((accent.accent - 1.15).abs() < 1e-3);
        assert!(accent.tone > 0.0);

        let note = GlyphAnim::new(true, false, 1.0, 2.0, 1.0, 0.0);
        let note_write = note.write(0.5, 0.0, 0.25);
        assert!((note_write.ink - 0.56).abs() < 1e-4);
        assert!((note_write.tone - 0.4).abs() < 1e-4);
        assert_eq!(note_write.accent, 0.0);
        let before = GlyphAnim::new(true, false, 1.0, 0.0, 1.0, 0.0).write(1.0, 1.0, 1.0);
        assert_eq!(before, Write::default());
    }

    #[test]
    fn note_fringe_probes_six_wide_samples_inside_the_cell() {
        let count = super::super::text::GLYPH_CELL * super::super::text::GLYPH_CELL;
        let cell = GlyphCell {
            tight: vec![0u8; count].into_boxed_slice(),
            wide: vec![255u8; count].into_boxed_slice(),
            dense: false,
        };
        let wide = note_fringe(&cell, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.5);
        assert!(wide > 0.9, "wide probe inside the quad: {wide}");
        let outside = note_fringe(&cell, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.01);
        assert_eq!(outside, 0.0, "probes outside the cell are ignored");
    }

    #[test]
    fn glyph_entries_rasterise_into_the_field_and_notes_differ() {
        let count = super::super::text::GLYPH_CELL * super::super::text::GLYPH_CELL;
        let cell = Arc::new(GlyphCell {
            tight: vec![255u8; count].into_boxed_slice(),
            wide: vec![255u8; count].into_boxed_slice(),
            dense: false,
        });
        let mut field = InkField::default();
        let p = params(64, 64);
        let entry = GlyphEntry {
            cell: Arc::clone(&cell),
            x: 0.0,
            y: 0.0,
            size: 1.0,
            rot: 0.0,
            t0: 0.0,
            seed: 0.25,
            note: false,
            accent: false,
            tint: [0.0; 3],
        };
        render_field(&mut field, &p, std::slice::from_ref(&entry), &[]);
        assert!(field.pixels.iter().any(|texel| texel.ink > 0.0));
        assert!(field.pixels.iter().any(|texel| texel.tone > 0.0));

        let accent = GlyphEntry { accent: true, tint: [0.9, 0.1, 0.2], ..entry.clone() };
        render_field(&mut field, &p, &[accent], &[]);
        let tinted = field.pixels.iter().find(|texel| texel.accent > 0.0).copied().unwrap_or_default();
        assert!(tinted.accent > 0.0);
        assert!((tinted.tint[0] - tinted.accent * 0.9).abs() < 1e-4);

        let note = GlyphEntry { note: true, ..entry };
        render_field(&mut field, &p, &[note], &[]);
        assert!(field.pixels.iter().any(|texel| texel.ink > 0.0));
    }
}
