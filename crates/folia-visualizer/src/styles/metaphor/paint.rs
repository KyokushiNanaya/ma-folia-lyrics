// Native iced-canvas rendering of Metaphor's two-pass shader: paper and vignette, the ink/tone/
// accent field (shapes and glyph outlines under the camera transform), flood transition, the
// screen-fixed corner marks and film grain. The shader's per-pixel threshold/halftone/grain
// passes are approximated with vector fills and screen-space overlays.

use std::f64::consts::PI;

use iced::Font;
use iced::Point;
use iced::widget::canvas::gradient;
use iced::widget::canvas::{Frame, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Size, Vector};

use super::camera::Pose;
use super::layout::{Glyph, Layout};
use super::math::{Rng, TAU, clamp, clamp01, flow_warp, fract, shake_field};
use super::palette::{Palette, RgbF, mix, resolve_keyword_color, to_iced};
use super::shapes::{SHAPE_ARC, SHAPE_BAR, SHAPE_BLOB, SHAPE_RING, SHAPE_WAVE, ShapeInstance};
use super::state::NoteEntry;
use super::text::TextEngine;

const CORNER_MARK_INSET: f32 = 18.0;
const CORNER_MARK_ARM: f32 = 16.0;
const CORNER_MARK_WIDTH: f32 = 1.5;
const FRINGE: f64 = 0.11;
const BLOB_CORE: f64 = 0.55;
const DOT_SIZE: f64 = 7.0;

#[derive(Clone)]
pub struct FrameParams {
    pub palette: Palette,
    pub paper: RgbF,
    pub ink: RgbF,
    pub accent: RgbF,
    pub dot: RgbF,
    pub pose: Pose,
    #[allow(dead_code)]
    pub aspect: f64,
    pub still: bool,
    pub safe_time: f64,
    pub fluid_time: f64,
    pub reveal: f64,
    pub melt: f64,
    pub pop: f64,
    pub flood: f64,
    pub flow_warp: f64,
    pub flow_wobble: f64,
    pub halftone: f64,
    pub grain: f64,
    pub screen_angle: f64,
    pub seed: f64,
    pub lyric_font: Font,
    pub note_font: Font,
}

struct Ctx<'a> {
    params: &'a FrameParams,
    width: f64,
    height: f64,
    p: f64,
    aspect: f64,
}

impl Ctx<'_> {
    fn focal(pose: &Pose, height: f64) -> f64 {
        let half_height = pose.distance * (pose.fov * PI / 360.0).tan();
        if half_height.abs() < 1e-9 || !half_height.is_finite() { 1.0 } else { (height * 0.5) / half_height }
    }

    fn project_uv(&self, world_x: f64, world_y: f64) -> (f32, f32) {
        let dx = world_x - self.params.pose.x;
        let dy = world_y - self.params.pose.y;
        let cos = self.params.pose.roll.cos();
        let sin = self.params.pose.roll.sin();
        let lx = dx * cos + dy * sin;
        let ly = -dx * sin + dy * cos;
        let sx = self.width * 0.5 + lx * self.p;
        let sy = self.height * 0.5 - ly * self.p;
        ((sx / self.width.max(1e-6)) as f32, (sy / self.height.max(1e-6)) as f32)
    }

    fn flow_offset(&self, world_x: f64, world_y: f64) -> (f64, f64) {
        if self.params.flow_warp <= 0.0001 {
            return (0.0, 0.0);
        }
        let (ux, uy) = self.project_uv(world_x, world_y);
        // The develop shader's vUv has its origin at the bottom-left (WebGL); screen y is top-down.
        let uy_gl = 1.0 - f64::from(uy);
        let warp =
            flow_warp(ux, uy_gl as f32, self.aspect as f32, self.params.fluid_time, self.params.flow_warp as f32);
        let sdx = -f64::from(warp[0]) * self.width;
        let sdy = f64::from(warp[1]) * self.height;
        let cos = self.params.pose.roll.cos();
        let sin = self.params.pose.roll.sin();
        ((sdx * cos + sdy * sin) / self.p, (sdx * sin - sdy * cos) / self.p)
    }

    fn shake_offset(&self, world_x: f64, world_y: f64) -> (f64, f64) {
        if self.params.flow_wobble <= 0.0001 {
            return (0.0, 0.0);
        }
        let [sx, sy] = shake_field(world_x, world_y, self.params.fluid_time);
        (sx * self.params.flow_wobble, sy * self.params.flow_wobble)
    }
}

fn smoothstep(edge0: f64, edge1: f64, value: f64) -> f64 {
    if (edge1 - edge0).abs() < 1e-12 {
        return if value < edge0 { 0.0 } else { 1.0 };
    }
    let t = clamp01((value - edge0) / (edge1 - edge0));
    t * t * (3.0 - 2.0 * t)
}

fn point(x: f64, y: f64) -> Point {
    Point::new(x as f32, y as f32)
}

pub fn paint(
    frame: &mut Frame,
    size: Size,
    engine: &mut TextEngine,
    layout: &Layout,
    notes: &[NoteEntry],
    instances: &[ShapeInstance],
    params: &FrameParams,
) {
    let width = f64::from(size.width.max(1.0));
    let height = f64::from(size.height.max(1.0));
    // Paper.
    frame.fill_rectangle(Point::ORIGIN, size, to_iced(params.paper, 1.0));
    draw_vignette(frame, size, params);

    let p = Ctx::focal(&params.pose, height);
    let ctx = Ctx { params, width, height, p, aspect: width / height };

    frame.with_save(|frame| {
        frame.translate(Vector::new(size.width * 0.5, size.height * 0.5));
        frame.scale(p as f32);
        frame.rotate(params.pose.roll as f32);
        frame.scale_nonuniform(Vector::new(1.0, -1.0));
        draw_field(frame, engine, &ctx, layout, notes, instances);
    });

    if !params.still && params.flood > 0.02 {
        let full = smoothstep(0.38, 0.54, params.flood);
        if full > 0.002 {
            frame.fill_rectangle(Point::ORIGIN, size, to_iced(params.ink, full as f32));
        }
    }

    draw_corner_marks(frame, size, params);
    draw_grain(frame, size, params);
}

fn draw_vignette(frame: &mut Frame, size: Size, params: &FrameParams) {
    let width = f64::from(size.width);
    let height = f64::from(size.height);
    let tone = mix(params.paper, params.palette.tone, 0.82);
    let band = (width.min(height) * 0.22) as f32;
    let clear = to_iced(tone, 0.0);
    let edge = to_iced(tone, 0.22);
    let rects = [
        (Point::new(0.0, 0.0), Size::new(size.width, band), Point::new(0.0, 0.0), Point::new(0.0, band)),
        (
            Point::new(0.0, size.height - band),
            Size::new(size.width, band),
            Point::new(0.0, size.height),
            Point::new(0.0, size.height - band),
        ),
        (Point::new(0.0, 0.0), Size::new(band, size.height), Point::new(0.0, 0.0), Point::new(band, 0.0)),
        (
            Point::new(size.width - band, 0.0),
            Size::new(band, size.height),
            Point::new(size.width, 0.0),
            Point::new(size.width - band, 0.0),
        ),
    ];
    for (top_left, rect_size, start, end) in rects {
        let gradient = gradient::Linear::new(start, end).add_stop(0.0, edge).add_stop(1.0, clear);
        frame.fill_rectangle(top_left, rect_size, gradient);
    }
    // A sparse corner halftone texture so the halftone tuning is visible even on empty paper.
    let angle = if params.still { 30.0_f64.to_radians() } else { params.screen_angle };
    let cos = angle.cos();
    let sin = angle.sin();
    let side = width.min(height) * 0.24;
    let mut spacing = DOT_SIZE * params.halftone.clamp(0.5, 2.5);
    let area = 4.0 * side * side;
    let max_dots = 1400.0;
    if area / (spacing * spacing) > max_dots {
        spacing = (area / max_dots).sqrt();
    }
    let dot_color = to_iced(tone, 0.85);
    let mut dots: Vec<(f64, f64, f64)> = Vec::new();
    let corners = [(0.0, 0.0), (width - side, 0.0), (0.0, height - side), (width - side, height - side)];
    for (left, top) in corners {
        let steps = (side / spacing).ceil() as i32;
        for row in -1..=steps + 1 {
            for column in -1..=steps + 1 {
                let lx = column as f64 * spacing;
                let ly = row as f64 * spacing;
                // Rotate each corner patch's grid around the stage centre orientation.
                let gx = left + side * 0.5 + lx * cos - ly * sin;
                let gy = top + side * 0.5 + lx * sin + ly * cos;
                if gx < left || gx > left + side || gy < top || gy > top + side {
                    continue;
                }
                let nx = gx / width - 0.5;
                let ny = gy / height - 0.5;
                let vignette = smoothstep(0.42, 1.0, (nx * nx + ny * ny).sqrt() * 1.3) * 0.3;
                if vignette <= 0.02 {
                    continue;
                }
                let radius = vignette.sqrt() * 0.58 * spacing;
                dots.push((gx, gy, radius.max(0.4)));
            }
        }
    }
    if !dots.is_empty() {
        let path = Path::new(|builder| {
            for (x, y, radius) in &dots {
                builder.circle(Point::new(*x as f32, *y as f32), *radius as f32);
            }
        });
        frame.fill(&path, dot_color);
    }
}

fn draw_field(
    frame: &mut Frame,
    engine: &mut TextEngine,
    ctx: &Ctx<'_>,
    layout: &Layout,
    notes: &[NoteEntry],
    instances: &[ShapeInstance],
) {
    for instance in instances {
        draw_shape_tone(ctx, frame, instance);
    }
    for glyph in &layout.glyphs {
        draw_lyric_tone(ctx, frame, engine, glyph);
    }
    for note in notes {
        draw_note_tone(ctx, frame, engine, note);
    }
    for instance in instances {
        if instance.accent > 0.001 {
            draw_shape_core(ctx, frame, instance, ctx.params.accent, 0.0, false);
        }
    }
    for glyph in &layout.glyphs {
        if glyph.accent {
            draw_lyric_ink(ctx, frame, engine, glyph, true);
        }
    }
    for instance in instances {
        if instance.ink > 0.001 {
            draw_shape_core(ctx, frame, instance, ctx.params.ink, ctx.params.flood, true);
        }
    }
    for glyph in &layout.glyphs {
        if !glyph.accent {
            draw_lyric_ink(ctx, frame, engine, glyph, false);
        }
    }
    for note in notes {
        draw_note_ink(ctx, frame, engine, note);
    }
}

fn shape_center(ctx: &Ctx<'_>, instance: &ShapeInstance) -> (f64, f64) {
    let flow = ctx.flow_offset(instance.x, instance.y);
    let shake = ctx.shake_offset(instance.x, instance.y);
    (instance.x + flow.0 + shake.0, instance.y + flow.1 + shake.1)
}

fn shape_point(ctx: &Ctx<'_>, instance: &ShapeInstance, local_x: f64, local_y: f64) -> Point {
    let (flow_x, flow_y) = ctx.flow_offset(instance.x, instance.y);
    let cos = instance.rot.cos();
    let sin = instance.rot.sin();
    let world_x = instance.x + local_x * cos - local_y * sin;
    let world_y = instance.y + local_x * sin + local_y * cos;
    let (shake_x, shake_y) = ctx.shake_offset(world_x, world_y);
    point(world_x + flow_x + shake_x, world_y + flow_y + shake_y)
}

fn bar_segments(instance: &ShapeInstance, half_x: f64, _half_y: f64) -> Vec<(f64, f64)> {
    if instance.param <= 0.5 || half_x <= 1e-6 {
        return vec![(0.0, half_x)];
    }
    let param = instance.param;
    let start = 0.25_f64;
    let end = param + 0.25;
    let mut segments = Vec::new();
    let mut cell = 0_i32;
    let max_cell = end.ceil() as i32 + 1;
    while cell <= max_cell {
        let t0 = start.max(cell as f64);
        let t1 = end.min(cell as f64 + 0.55);
        if t1 > t0 + 1e-6 {
            let x0 = ((t0 - start) / param * 2.0 - 1.0) * half_x;
            let x1 = ((t1 - start) / param * 2.0 - 1.0) * half_x;
            if x1 > x0 {
                segments.push(((x0 + x1) / 2.0, (x1 - x0) / 2.0));
            }
        }
        cell += 1;
    }
    if segments.is_empty() { vec![(0.0, half_x)] } else { segments }
}

fn bar_path(ctx: &Ctx<'_>, instance: &ShapeInstance, half_x: f64, half_y: f64) -> Path {
    let segments = bar_segments(instance, half_x, half_y);
    Path::new(|builder| {
        for (center_x, local_half_x) in segments {
            let corners = [
                (center_x - local_half_x, -half_y),
                (center_x + local_half_x, -half_y),
                (center_x + local_half_x, half_y),
                (center_x - local_half_x, half_y),
            ];
            for (index, (lx, ly)) in corners.into_iter().enumerate() {
                let point = shape_point(ctx, instance, lx, ly);
                if index == 0 {
                    builder.move_to(point);
                } else {
                    builder.line_to(point);
                }
            }
            builder.close();
        }
    })
}

fn arc_half_angle(instance: &ShapeInstance) -> f64 {
    instance.param.clamp(0.0, 1.0) * PI
}

fn arc_path(ctx: &Ctx<'_>, instance: &ShapeInstance, radius: f64) -> Path {
    let half = arc_half_angle(instance);
    let steps = ((half / 0.12).ceil() as usize).clamp(4, 72);
    Path::new(|builder| {
        for step in 0..=steps {
            let angle = -half + (2.0 * half) * step as f64 / steps as f64;
            let point = shape_point(ctx, instance, radius * angle.cos(), radius * angle.sin());
            if step == 0 {
                builder.move_to(point);
            } else {
                builder.line_to(point);
            }
        }
    })
}

fn wave_path(ctx: &Ctx<'_>, instance: &ShapeInstance) -> Path {
    let sx = instance.sx.max(1e-6);
    let amplitude = instance.sy * 0.75;
    let param = instance.param;
    let steps = 44usize;
    Path::new(|builder| {
        for step in 0..=steps {
            let t = step as f64 / steps as f64;
            let lx = -sx + 2.0 * sx * t;
            let phase = std::f64::consts::FRAC_PI_2 * param * (lx / sx + 1.0);
            let ly = amplitude * phase.sin();
            let point = shape_point(ctx, instance, lx, ly);
            if step == 0 {
                builder.move_to(point);
            } else {
                builder.line_to(point);
            }
        }
    })
}

fn circle_path(center: (f64, f64), radius: f64) -> Path {
    Path::new(|builder| {
        builder.circle(point(center.0, center.1), radius.max(0.0001) as f32);
        builder.close();
    })
}

fn fill_shape_path(frame: &mut Frame, path: &Path, color: Color) {
    frame.fill(path, color);
}

fn stroke_shape_path(ctx: &Ctx<'_>, frame: &mut Frame, path: &Path, width: f64, color: Color) {
    // Canvas strokes apply their width after the path has been transformed to screen pixels.
    let pixel_width = (width * ctx.p).max(0.5) as f32;
    frame.stroke(
        path,
        Stroke::default()
            .with_width(pixel_width)
            .with_color(color)
            .with_line_join(LineJoin::Round)
            .with_line_cap(LineCap::Round),
    );
}

fn draw_shape_tone(ctx: &Ctx<'_>, frame: &mut Frame, instance: &ShapeInstance) {
    let inked = (instance.ink + instance.accent).min(1.0);
    if instance.tone <= 0.001 && inked <= 0.001 {
        return;
    }
    let tone_color = |alpha: f64| to_iced(ctx.params.dot, alpha.clamp(0.0, 1.0) as f32);
    let halo_factor = (inked * 0.55).max(instance.tone * 0.4);
    match instance.shape {
        SHAPE_BLOB => {
            let center = shape_center(ctx, instance);
            if inked <= 0.001 {
                let radius = instance.sx * 0.85;
                let alpha = clamp(instance.tone * 0.58, 0.0, 0.85);
                if alpha > 0.005 && radius > 0.0005 {
                    frame.fill(&circle_path(center, radius), tone_color(alpha));
                }
            } else {
                let field = 0.6 * instance.tone + 0.55 * inked;
                let outer = clamp(field * 0.28, 0.0, 0.5);
                let inner = clamp(field * 0.35, 0.0, 0.6);
                if outer > 0.005 && instance.sx > 0.0005 {
                    frame.fill(&circle_path(center, instance.sx), tone_color(outer));
                }
                if inner > 0.005 && instance.sx > 0.0005 {
                    frame.fill(&circle_path(center, instance.sx * 0.72), tone_color(inner));
                }
            }
        }
        SHAPE_BAR => {
            if halo_factor > 0.001 {
                let path = bar_path(ctx, instance, instance.sx + FRINGE, instance.sy + FRINGE);
                fill_shape_path(frame, &path, tone_color(clamp(halo_factor * 0.48, 0.0, 0.5)));
            }
            if inked <= 0.001 && instance.tone > 0.001 {
                let path = bar_path(ctx, instance, instance.sx, instance.sy);
                fill_shape_path(frame, &path, tone_color(clamp(instance.tone * 0.75, 0.0, 0.8)));
            } else if instance.tone > 0.01 {
                let path = bar_path(ctx, instance, instance.sx, instance.sy);
                fill_shape_path(frame, &path, tone_color(clamp(instance.tone * inked * 0.3, 0.0, 0.4)));
            }
        }
        SHAPE_RING => {
            let center = shape_center(ctx, instance);
            let radius = 0.88 * instance.sx;
            let core_width = (0.04 * instance.sx).max(0.006);
            if halo_factor > 0.001 && radius > 0.001 {
                let path = circle_path(center, radius);
                stroke_shape_path(
                    ctx,
                    frame,
                    &path,
                    (0.24 * instance.sx).max(core_width + 0.04),
                    tone_color(clamp(halo_factor * 0.42, 0.0, 0.4)),
                );
            }
            if inked <= 0.001 && instance.tone > 0.001 && radius > 0.001 {
                let path = circle_path(center, radius);
                stroke_shape_path(ctx, frame, &path, core_width, tone_color(clamp(instance.tone * 0.78, 0.0, 0.8)));
            }
        }
        SHAPE_ARC => {
            let core_width = (0.032 * instance.sy).max(0.006);
            let radius = 0.9 * instance.sx;
            if halo_factor > 0.001 && radius > 0.001 {
                let path = arc_path(ctx, instance, radius);
                stroke_shape_path(
                    ctx,
                    frame,
                    &path,
                    core_width + 2.0 * FRINGE,
                    tone_color(clamp(halo_factor * 0.45, 0.0, 0.45)),
                );
            }
            if inked <= 0.001 && instance.tone > 0.001 {
                let path = arc_path(ctx, instance, radius);
                stroke_shape_path(ctx, frame, &path, core_width, tone_color(clamp(instance.tone * 0.75, 0.0, 0.8)));
            } else if instance.tone > 0.01 {
                let path = arc_path(ctx, instance, radius);
                stroke_shape_path(
                    ctx,
                    frame,
                    &path,
                    core_width,
                    tone_color(clamp(instance.tone * inked * 0.3, 0.0, 0.4)),
                );
            }
        }
        SHAPE_WAVE => {
            let core_width = 0.032;
            if halo_factor > 0.001 {
                let path = wave_path(ctx, instance);
                stroke_shape_path(
                    ctx,
                    frame,
                    &path,
                    core_width + 2.0 * FRINGE,
                    tone_color(clamp(halo_factor * 0.45, 0.0, 0.45)),
                );
            }
            if inked <= 0.001 && instance.tone > 0.001 {
                let path = wave_path(ctx, instance);
                stroke_shape_path(ctx, frame, &path, core_width, tone_color(clamp(instance.tone * 0.75, 0.0, 0.8)));
            } else if instance.tone > 0.01 {
                let path = wave_path(ctx, instance);
                stroke_shape_path(
                    ctx,
                    frame,
                    &path,
                    core_width,
                    tone_color(clamp(instance.tone * inked * 0.3, 0.0, 0.4)),
                );
            }
        }
        _ => {}
    }
}

fn blob_radius(scale: f64, threshold: f64) -> f64 {
    if threshold <= 0.0 {
        return scale;
    }
    let k = (threshold / 1.45).cbrt().min(1.0);
    scale * (1.0 - k).max(0.0).sqrt()
}

fn draw_shape_core(
    ctx: &Ctx<'_>,
    frame: &mut Frame,
    instance: &ShapeInstance,
    color_rgb: RgbF,
    flood: f64,
    is_ink: bool,
) {
    let color = to_iced(color_rgb, 1.0);
    match instance.shape {
        SHAPE_BLOB => {
            let radius = if is_ink { blob_radius(instance.sx, 0.5 - flood) } else { instance.sx * BLOB_CORE };
            if radius > 0.001 {
                let center = shape_center(ctx, instance);
                frame.fill(&circle_path(center, radius), color);
            }
        }
        SHAPE_RING => {
            let radius = 0.88 * instance.sx;
            if radius > 0.001 {
                let center = shape_center(ctx, instance);
                let path = circle_path(center, radius);
                stroke_shape_path(ctx, frame, &path, (0.04 * instance.sx).max(0.006), color);
            }
        }
        SHAPE_BAR => {
            let path = bar_path(ctx, instance, instance.sx, instance.sy);
            fill_shape_path(frame, &path, color);
        }
        SHAPE_ARC => {
            let radius = 0.9 * instance.sx;
            let path = arc_path(ctx, instance, radius);
            stroke_shape_path(ctx, frame, &path, (0.032 * instance.sy).max(0.006), color);
        }
        SHAPE_WAVE => {
            let path = wave_path(ctx, instance);
            stroke_shape_path(ctx, frame, &path, 0.032, color);
        }
        _ => {}
    }
}

fn lyric_transform(ctx: &Ctx<'_>, glyph: &Glyph) -> (f64, f64, f64, f64) {
    let on = ctx.params.safe_time >= glyph.t0;
    let age = (ctx.params.safe_time - glyph.t0).max(0.0);
    let pop = ctx.params.pop;
    let scale_time = if on { 1.0 + pop * 0.18 * (-age * 2.2).exp() } else { 0.94 };
    let scale = glyph.size * scale_time * (1.0 + ctx.params.melt * 0.25);
    let away = glyph.seed * TAU;
    let drift = ctx.params.melt * ctx.params.melt * (0.4 + fract(glyph.seed * 7.31) * 0.9) * glyph.size;
    let base_x = glyph.x + away.cos() * drift;
    let base_y = glyph.y + away.sin() * drift;
    let (flow_x, flow_y) = ctx.flow_offset(base_x, base_y);
    (base_x + flow_x, base_y + flow_y, scale, glyph.rot)
}

fn note_transform(ctx: &Ctx<'_>, note: &NoteEntry) -> (f64, f64, f64, f64) {
    let on = ctx.params.safe_time >= note.t0;
    let age = (ctx.params.safe_time - note.t0).max(0.0);
    let scale_time = if on { 1.0 + ctx.params.pop * 0.18 * (-age * 2.2).exp() } else { 0.94 };
    let scale = note.size * scale_time * (1.0 + ctx.params.melt * 0.25);
    let away = note.seed * TAU;
    let drift = ctx.params.melt * ctx.params.melt * (0.4 + fract(note.seed * 7.31) * 0.9) * note.size;
    let base_x = note.x + away.cos() * drift;
    let base_y = note.y + away.sin() * drift;
    let (flow_x, flow_y) = ctx.flow_offset(base_x, base_y);
    let (shake_x, shake_y) = ctx.shake_offset(base_x, base_y);
    (base_x + flow_x + shake_x * 0.6, base_y + flow_y + shake_y * 0.6, scale, note.rot)
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph_outline(
    frame: &mut Frame,
    engine: &mut TextEngine,
    font: Font,
    char: &str,
    dense_allowed: bool,
    world_x: f64,
    world_y: f64,
    rot: f64,
    scale: f64,
    focal: f64,
    color: Color,
    stroke: Option<(f64, Color)>,
) {
    engine.ensure(font, char, dense_allowed);
    let Some(path) = engine.info(font, char, dense_allowed).and_then(|info| info.path.as_ref()) else {
        return;
    };
    if scale <= 1e-5 {
        return;
    }
    frame.with_save(|frame| {
        frame.translate(Vector::new(world_x as f32, world_y as f32));
        frame.rotate(rot as f32);
        frame.scale(scale as f32);
        frame.scale_nonuniform(Vector::new(1.0, -1.0));
        frame.fill(path, color);
        if let Some((width, stroke_color)) = stroke
            && stroke_color.a > 0.003
        {
            frame.stroke(
                path,
                Stroke::default()
                    .with_width((width * scale * focal).max(0.5) as f32)
                    .with_color(stroke_color)
                    .with_line_join(LineJoin::Round)
                    .with_line_cap(LineCap::Round),
            );
        }
    });
}

fn draw_lyric_tone(ctx: &Ctx<'_>, frame: &mut Frame, engine: &mut TextEngine, glyph: &Glyph) {
    let on = ctx.params.safe_time >= glyph.t0;
    let age = (ctx.params.safe_time - glyph.t0).max(0.0);
    let keep = 1.0 - ctx.params.melt;
    if keep <= 0.001 {
        return;
    }
    let set = if on { 1.0 - (-age * 4.5).exp() } else { 0.0 };
    let reveal = ctx.params.reveal;
    if reveal <= 0.001 {
        return;
    }
    let ghost_alpha = reveal * keep * if on { (1.0 - set) * 0.6 } else { 0.62 };
    let (x, y, scale, rot) = lyric_transform(ctx, glyph);
    engine.ensure(ctx.params.lyric_font, &glyph.char, true);
    let dense_gain =
        engine.info(ctx.params.lyric_font, &glyph.char, true).map_or(1.0, |info| if info.dense { 0.6 } else { 1.0 });
    if ghost_alpha > 0.01 {
        draw_glyph_outline(
            frame,
            engine,
            ctx.params.lyric_font,
            &glyph.char,
            true,
            x,
            y,
            rot,
            scale,
            ctx.p,
            to_iced(ctx.params.dot, ghost_alpha as f32),
            None,
        );
    }
    if on {
        let bulge = (-age * 1.5).exp();
        let halo_alpha = reveal * keep * 0.22 * dense_gain * (0.6 + 0.4 * bulge);
        if halo_alpha > 0.008 {
            draw_glyph_outline(
                frame,
                engine,
                ctx.params.lyric_font,
                &glyph.char,
                true,
                x,
                y,
                rot,
                scale,
                ctx.p,
                to_iced(ctx.params.dot, halo_alpha as f32),
                Some((0.18, to_iced(ctx.params.dot, halo_alpha as f32))),
            );
        }
    }
}

fn draw_lyric_ink(ctx: &Ctx<'_>, frame: &mut Frame, engine: &mut TextEngine, glyph: &Glyph, accent: bool) {
    let on = ctx.params.safe_time >= glyph.t0;
    if !on {
        return;
    }
    let age = (ctx.params.safe_time - glyph.t0).max(0.0);
    let keep = 1.0 - ctx.params.melt;
    if keep <= 0.0005 {
        return;
    }
    let set = 1.0 - (-age * 4.5).exp();
    let bulge = (-age * 1.5).exp();
    let core = set * keep * keep;
    let wide = set * keep * (bulge * 1.25 + 0.3 + 0.9 * ctx.params.melt);
    let alpha = (core + wide * 0.45).clamp(0.0, 1.0);
    if alpha <= 0.004 {
        return;
    }
    let color_rgb = if accent {
        glyph
            .tint
            .as_deref()
            .map_or(ctx.params.palette.accent, |color| resolve_keyword_color(color, &ctx.params.palette))
    } else {
        ctx.params.ink
    };
    let (x, y, scale, rot) = lyric_transform(ctx, glyph);
    engine.ensure(ctx.params.lyric_font, &glyph.char, true);
    let wide_gain =
        engine.info(ctx.params.lyric_font, &glyph.char, true).map_or(1.0, |info| if info.dense { 0.6 } else { 1.0 });
    let halo_alpha = (wide * 0.28 * wide_gain).clamp(0.0, 0.55);
    let fill_color = to_iced(color_rgb, alpha as f32);
    let stroke = if halo_alpha > 0.008 { Some((0.14, to_iced(color_rgb, halo_alpha as f32))) } else { None };
    draw_glyph_outline(
        frame,
        engine,
        ctx.params.lyric_font,
        &glyph.char,
        true,
        x,
        y,
        rot,
        scale,
        ctx.p,
        fill_color,
        stroke,
    );
}

fn draw_note_tone(ctx: &Ctx<'_>, frame: &mut Frame, engine: &mut TextEngine, note: &NoteEntry) {
    if ctx.params.safe_time < note.t0 {
        return;
    }
    let keep = 1.0 - ctx.params.melt;
    if keep <= 0.01 {
        return;
    }
    let (x, y, scale, rot) = note_transform(ctx, note);
    let alpha = (0.22 * keep).clamp(0.0, 0.4);
    draw_glyph_outline(
        frame,
        engine,
        ctx.params.note_font,
        &note.char,
        false,
        x,
        y,
        rot,
        scale,
        ctx.p,
        to_iced(ctx.params.dot, alpha as f32),
        Some((0.24, to_iced(ctx.params.dot, alpha as f32))),
    );
}

fn draw_note_ink(ctx: &Ctx<'_>, frame: &mut Frame, engine: &mut TextEngine, note: &NoteEntry) {
    if ctx.params.safe_time < note.t0 {
        return;
    }
    let keep = 1.0 - ctx.params.melt;
    let alpha = clamp(keep * keep * 1.12, 0.0, 1.0);
    if alpha <= 0.004 {
        return;
    }
    let (x, y, scale, rot) = note_transform(ctx, note);
    draw_glyph_outline(
        frame,
        engine,
        ctx.params.note_font,
        &note.char,
        false,
        x,
        y,
        rot,
        scale,
        ctx.p,
        to_iced(ctx.params.ink, alpha as f32),
        None,
    );
}

fn draw_corner_marks(frame: &mut Frame, size: Size, params: &FrameParams) {
    let color = to_iced(params.ink, 0.85);
    let width = CORNER_MARK_WIDTH;
    let arm = CORNER_MARK_ARM;
    let left = CORNER_MARK_INSET - width * 0.5;
    let top = CORNER_MARK_INSET - width * 0.5;
    let right = size.width - CORNER_MARK_INSET - width * 0.5;
    let bottom = size.height - CORNER_MARK_INSET - width * 0.5;
    // Vertical arms along every corner, y from 18 to 34 (or the mirrored bottom side).
    for x in [left, right] {
        frame.fill_rectangle(Point::new(x, CORNER_MARK_INSET), Size::new(width, arm), color);
        frame.fill_rectangle(Point::new(x, size.height - CORNER_MARK_INSET - arm), Size::new(width, arm), color);
    }
    // Horizontal arms along every corner, x from 18 to 34 (or the mirrored right side).
    for y in [top, bottom] {
        frame.fill_rectangle(Point::new(CORNER_MARK_INSET, y), Size::new(arm, width), color);
        frame.fill_rectangle(Point::new(size.width - CORNER_MARK_INSET - arm, y), Size::new(arm, width), color);
    }
}

fn draw_grain(frame: &mut Frame, size: Size, params: &FrameParams) {
    let grain = params.grain.clamp(0.0, 2.0);
    if grain <= 0.01 {
        return;
    }
    let width = f64::from(size.width);
    let height = f64::from(size.height);
    let beat = (params.fluid_time * 6.0).floor() as u64;
    let seed = (params.seed * 91.0).to_bits() ^ (beat.wrapping_mul(0x9e37_79b9));
    let mut rng = Rng::from_number(seed as u32);
    let count = claw_count(width * height / 240.0 * grain.min(1.6), 60.0, 9000.0);
    let mut dark: Vec<(f32, f32)> = Vec::new();
    let mut light: Vec<(f32, f32)> = Vec::new();
    for _ in 0..count {
        let x = (rng.next() * width) as f32;
        let y = (rng.next() * height) as f32;
        if rng.next() < 0.5 {
            dark.push((x, y));
        } else {
            light.push((x, y));
        }
    }
    let dot = 1.35_f32;
    let dark_path = Path::new(|builder| {
        for (x, y) in &dark {
            builder.rectangle(Point::new(*x, *y), Size::new(dot, dot));
        }
    });
    let light_path = Path::new(|builder| {
        for (x, y) in &light {
            builder.rectangle(Point::new(*x, *y), Size::new(dot, dot));
        }
    });
    let alpha = (0.055 * grain.min(1.5)).clamp(0.0, 0.12) as f32;
    frame.fill(&dark_path, Color::from_rgba8(0, 0, 0, alpha));
    frame.fill(&light_path, Color::from_rgba8(255, 255, 255, alpha));
    // Rare specks of the opposite ink/paper colour.
    let specks = claw_count(width * height / 5200.0 * grain.min(1.5), 0.0, 500.0);
    if specks > 0 {
        let speck_path = Path::new(|builder| {
            for _ in 0..specks {
                let x = (rng.next() * width) as f32;
                let y = (rng.next() * height) as f32;
                builder.rectangle(Point::new(x, y), Size::new(1.7, 1.7));
            }
        });
        frame.fill(&speck_path, to_iced(params.ink, (0.35 * grain.min(1.5)).clamp(0.0, 0.55) as f32));
    }
}

fn claw_count(value: f64, min: f64, max: f64) -> usize {
    if !value.is_finite() { min as usize } else { value.clamp(min, max) as usize }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_core_matches_the_shader_threshold_and_expands_with_flood() {
        let base = blob_radius(1.0, 0.5);
        assert!((base - 0.547_7).abs() < 0.002);
        assert!(blob_radius(1.0, 0.25) > base);
        assert!((blob_radius(1.0, 0.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn bar_dashes_have_gaps_and_stay_inside_the_bar() {
        let instance = ShapeInstance {
            shape: SHAPE_BAR,
            x: 0.0,
            y: 0.0,
            sx: 1.0,
            sy: 0.02,
            rot: 0.0,
            ink: 1.0,
            tone: 0.0,
            accent: 0.0,
            param: 4.0,
        };
        let segments = bar_segments(&instance, 1.0, 0.02);
        assert!(segments.len() >= 2);
        assert!(segments.iter().all(|(center, half)| center.abs() + half <= 1.0 + 1e-9));
        let solid = ShapeInstance { param: 0.0, ..instance };
        assert_eq!(bar_segments(&solid, 1.0, 0.02).len(), 1);
    }

    #[test]
    fn flow_and_shake_are_zero_when_disabled() {
        let params = FrameParams {
            palette: Palette { paper: [0.0; 3], ink: [1.0; 3], accent: [0.5; 3], tone: [0.5; 3] },
            paper: [0.0; 3],
            ink: [1.0; 3],
            accent: [0.5; 3],
            dot: [0.5; 3],
            pose: Pose { x: 0.0, y: 0.0, distance: 5.0, roll: 0.0, fov: 30.0 },
            aspect: 16.0 / 9.0,
            still: false,
            safe_time: 1.0,
            fluid_time: 1.0,
            reveal: 1.0,
            melt: 0.0,
            pop: 1.0,
            flood: 0.0,
            flow_warp: 0.0,
            flow_wobble: 0.0,
            halftone: 1.0,
            grain: 1.0,
            screen_angle: 0.5,
            seed: 0.3,
            lyric_font: Font::DEFAULT,
            note_font: Font::DEFAULT,
        };
        let ctx = Ctx { params: &params, width: 1280.0, height: 720.0, p: 100.0, aspect: 16.0 / 9.0 };
        assert_eq!(ctx.flow_offset(1.0, 2.0), (0.0, 0.0));
        assert_eq!(ctx.shake_offset(1.0, 2.0), (0.0, 0.0));
        let mut enabled = params.clone();
        enabled.flow_warp = 1.0;
        let ctx = Ctx { params: &enabled, width: 1280.0, height: 720.0, p: 100.0, aspect: 16.0 / 9.0 };
        let (fx, fy) = ctx.flow_offset(1.0, 2.0);
        assert!(fx.is_finite() && fy.is_finite());
        assert!(fx != 0.0 || fy != 0.0);
    }
}
