// Fume's geometric background (`FumeBackground.ts`): the deterministic paper-halo shapes,
// their double gradient strokes, the audio-reactive sparks, the parallax and the iced canvas paint.

use std::f64::consts::PI;

use folia_core::{AudioFrame, Rgb, Theme};
use iced::widget::canvas::path::Arc;
use iced::widget::canvas::{Frame, Gradient, LineCap, Path, Stroke, Style, gradient};
use iced::{Point, Radians};

use super::layout::{PaperBounds, Viewport};
use super::math::{clamp, js_number, mix, mix_rgb, seeded};
use super::paint::View;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Ring,
    Square,
    Cross,
    Spark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeColor {
    Secondary,
    Accent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioBand {
    #[allow(dead_code)]
    Bass,
    LowMid,
    Mid,
    Vocal,
    Treble,
}

#[derive(Clone, Debug)]
pub struct BackgroundShape {
    pub kind: ShapeKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
    pub rotation_speed: f64,
    pub stroke_width: f64,
    pub opacity: f64,
    pub color: ShapeColor,
    pub depth: f64,
    pub audio_band: Option<AudioBand>,
    pub ring_gap_start: Option<f64>,
    pub ring_gap_size: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct BackgroundScene {
    pub width: f64,
    pub height: f64,
    pub shapes: Vec<BackgroundShape>,
}

const SHAPE_KINDS: [ShapeKind; 6] =
    [ShapeKind::Ring, ShapeKind::Square, ShapeKind::Cross, ShapeKind::Ring, ShapeKind::Square, ShapeKind::Cross];
const SPARK_BANDS: [AudioBand; 5] =
    [AudioBand::Treble, AudioBand::Vocal, AudioBand::Mid, AudioBand::Treble, AudioBand::LowMid];

fn normalize_bounds(bounds: &PaperBounds, world_width: f64, world_height: f64) -> PaperBounds {
    PaperBounds {
        left: clamp(bounds.left.min(bounds.right), 0.0, world_width),
        top: clamp(bounds.top.min(bounds.bottom), 0.0, world_height),
        right: clamp(bounds.left.max(bounds.right), 0.0, world_width),
        bottom: clamp(bounds.top.max(bounds.bottom), 0.0, world_height),
    }
}

fn choose_paper_halo_anchor(
    paper_bounds: &PaperBounds,
    world_width: f64,
    world_height: f64,
    width: f64,
    height: f64,
    seed_key: &str,
) -> (f64, f64) {
    let inside_chance = seeded(&format!("{seed_key}:inside-chance"));
    if inside_chance < 0.22 {
        return (
            clamp(
                mix(
                    paper_bounds.left + width * 0.12,
                    paper_bounds.right - width * 0.12,
                    seeded(&format!("{seed_key}:inside-x")),
                ),
                0.0,
                world_width,
            ),
            clamp(
                mix(
                    paper_bounds.top + height * 0.12,
                    paper_bounds.bottom - height * 0.12,
                    seeded(&format!("{seed_key}:inside-y")),
                ),
                0.0,
                world_height,
            ),
        );
    }
    let side = ((seeded(&format!("{seed_key}:side")) * 4.0).floor() as i64).rem_euclid(4);
    let overflow_x = width * mix(0.16, 0.24, seeded(&format!("{seed_key}:overflow-x")));
    let overflow_y = height * mix(0.16, 0.24, seeded(&format!("{seed_key}:overflow-y")));
    let span_jitter_x = width * mix(-0.18, 0.18, seeded(&format!("{seed_key}:span-jitter-x")));
    let span_jitter_y = height * mix(-0.18, 0.18, seeded(&format!("{seed_key}:span-jitter-y")));
    if side == 0 {
        return (
            clamp(paper_bounds.left - overflow_x, 0.0, world_width),
            clamp(
                mix(
                    paper_bounds.top - height * 0.12,
                    paper_bounds.bottom + height * 0.12,
                    seeded(&format!("{seed_key}:y")),
                ) + span_jitter_y,
                0.0,
                world_height,
            ),
        );
    }
    if side == 1 {
        return (
            clamp(paper_bounds.right + overflow_x, 0.0, world_width),
            clamp(
                mix(
                    paper_bounds.top - height * 0.12,
                    paper_bounds.bottom + height * 0.12,
                    seeded(&format!("{seed_key}:y")),
                ) + span_jitter_y,
                0.0,
                world_height,
            ),
        );
    }
    if side == 2 {
        return (
            clamp(
                mix(
                    paper_bounds.left - width * 0.12,
                    paper_bounds.right + width * 0.12,
                    seeded(&format!("{seed_key}:x")),
                ) + span_jitter_x,
                0.0,
                world_width,
            ),
            clamp(paper_bounds.top - overflow_y, 0.0, world_height),
        );
    }
    (
        clamp(
            mix(paper_bounds.left - width * 0.12, paper_bounds.right + width * 0.12, seeded(&format!("{seed_key}:x")))
                + span_jitter_x,
            0.0,
            world_width,
        ),
        clamp(paper_bounds.bottom + overflow_y, 0.0, world_height),
    )
}

/// `buildFumeBackgroundScene`.
pub fn build_background_scene(
    viewport: Viewport,
    world: (f64, f64),
    paper_bounds: Option<&PaperBounds>,
    seed: &str,
) -> BackgroundScene {
    let (world_width_in, world_height_in) = world;
    if viewport.width <= 0.0 || viewport.height <= 0.0 || world_width_in <= 0.0 || world_height_in <= 0.0 {
        return BackgroundScene {
            width: world_width_in.max(viewport.width).max(1.0),
            height: world_height_in.max(viewport.height).max(1.0),
            shapes: Vec::new(),
        };
    }
    let world_width = world_width_in.max(viewport.width * 1.2);
    let world_height = world_height_in.max(viewport.height * 1.2);
    let base_unit = clamp(viewport.width.min(viewport.height) * 0.72, 320.0, 760.0);
    let default_paper_bounds = PaperBounds {
        left: world_width * 0.24,
        top: world_height * 0.18,
        right: world_width * 0.76,
        bottom: world_height * 0.82,
    };
    let resolved_paper_bounds =
        normalize_bounds(paper_bounds.unwrap_or(&default_paper_bounds), world_width, world_height);
    let shape_count = if world_width > world_height { 8 } else { 7 };
    let spark_count = if world_width > world_height { 12 } else { 9 };
    let spark_area_left = world_width * 0.2;
    let spark_area_right = world_width * 0.8;
    let spark_area_top = world_height * 0.18;
    let spark_area_bottom = world_height * 0.82;
    let spark_area_width = spark_area_right - spark_area_left;
    let spark_area_height = spark_area_bottom - spark_area_top;
    let spark_columns = (spark_count as f64 * (world_width / world_height.max(1.0))).sqrt().ceil().max(1.0) as usize;
    let spark_rows = (spark_count as f64 / spark_columns as f64).ceil().max(1.0) as usize;
    let spark_cell_width = spark_area_width / spark_columns as f64;
    let spark_cell_height = spark_area_height / spark_rows as f64;

    let mut shapes: Vec<BackgroundShape> = Vec::with_capacity(shape_count + spark_count);
    for index in 0..shape_count {
        let local_seed = format!("{seed}:{}:{}:{}", js_number(world_width), js_number(world_height), index);
        let kind = SHAPE_KINDS[index % SHAPE_KINDS.len()];
        let width = base_unit * mix(0.82, 1.36, seeded(&format!("{local_seed}:size")));
        let height = width;
        let (x, y) =
            choose_paper_halo_anchor(&resolved_paper_bounds, world_width, world_height, width, height, &local_seed);
        shapes.push(BackgroundShape {
            kind,
            x,
            y,
            width,
            height,
            rotation: mix(-PI * 0.2, PI * 0.2, seeded(&format!("{local_seed}:rotation"))),
            rotation_speed: mix(-0.045, 0.045, seeded(&format!("{local_seed}:rotation-speed"))),
            stroke_width: mix(0.25, 2.1, seeded(&format!("{local_seed}:stroke-width"))),
            opacity: mix(0.01, 0.16, seeded(&format!("{local_seed}:opacity"))),
            color: if seeded(&format!("{local_seed}:color")) > 0.5 {
                ShapeColor::Accent
            } else {
                ShapeColor::Secondary
            },
            depth: seeded(&format!("{local_seed}:depth")),
            audio_band: None,
            ring_gap_start: if kind == ShapeKind::Ring {
                Some(mix(-PI, PI, seeded(&format!("{local_seed}:gap-start"))))
            } else {
                None
            },
            ring_gap_size: if kind == ShapeKind::Ring {
                Some(mix(PI * 0.12, PI * 0.24, seeded(&format!("{local_seed}:gap-size"))))
            } else {
                None
            },
        });
    }
    for index in 0..spark_count {
        let local_seed = format!("{seed}:{}:{}:spark:{}", js_number(world_width), js_number(world_height), index);
        let width = base_unit * mix(0.1, 0.24, seeded(&format!("{local_seed}:size")));
        let column = (index % spark_columns) as f64;
        let row = (index / spark_columns) as f64;
        let jitter_x = mix(-0.32, 0.32, seeded(&format!("{local_seed}:jitter-x"))) * spark_cell_width;
        let jitter_y = mix(-0.32, 0.32, seeded(&format!("{local_seed}:jitter-y"))) * spark_cell_height;
        let x =
            clamp(spark_area_left + (column + 0.5) * spark_cell_width + jitter_x, spark_area_left, spark_area_right);
        let y = clamp(spark_area_top + (row + 0.5) * spark_cell_height + jitter_y, spark_area_top, spark_area_bottom);
        shapes.push(BackgroundShape {
            kind: ShapeKind::Spark,
            x,
            y,
            width,
            height: width,
            rotation: mix(-PI, PI, seeded(&format!("{local_seed}:rotation"))),
            rotation_speed: mix(-0.18, 0.18, seeded(&format!("{local_seed}:rotation-speed"))),
            stroke_width: mix(0.75, 1.7, seeded(&format!("{local_seed}:stroke-width"))),
            opacity: mix(0.08, 0.22, seeded(&format!("{local_seed}:opacity"))),
            color: if seeded(&format!("{local_seed}:color")) > 0.5 {
                ShapeColor::Accent
            } else {
                ShapeColor::Secondary
            },
            depth: seeded(&format!("{local_seed}:depth")),
            audio_band: Some(SPARK_BANDS[index % SPARK_BANDS.len()]),
            ring_gap_start: None,
            ring_gap_size: None,
        });
    }
    shapes.sort_by(|left, right| left.depth.partial_cmp(&right.depth).unwrap_or(std::cmp::Ordering::Equal));
    BackgroundScene { width: world_width, height: world_height, shapes }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parallax {
    pub camera_x: f64,
    pub camera_y: f64,
    pub origin_x: f64,
    pub origin_y: f64,
    pub strength: f64,
}

fn audio_band_value(audio: &AudioFrame, band: AudioBand) -> f64 {
    let value = match band {
        AudioBand::Bass => audio.bass,
        AudioBand::LowMid => audio.low_mid,
        AudioBand::Mid => audio.mid,
        AudioBand::Vocal => audio.vocal,
        AudioBand::Treble => audio.treble,
    };
    f64::from(value)
}

fn local_to_stage(view: &View, center_x: f64, center_y: f64, rotation: f64, local_x: f64, local_y: f64) -> Point {
    let (sin, cos) = rotation.sin_cos();
    let rotated_x = local_x * cos - local_y * sin;
    let rotated_y = local_x * sin + local_y * cos;
    view.point(center_x + rotated_x, center_y + rotated_y)
}

fn polygon_path(view: &View, center_x: f64, center_y: f64, rotation: f64, local_points: &[(f64, f64)]) -> Path {
    Path::new(|path| {
        for (index, &(local_x, local_y)) in local_points.iter().enumerate() {
            let point = local_to_stage(view, center_x, center_y, rotation, local_x, local_y);
            if index == 0 {
                path.move_to(point);
            } else {
                path.line_to(point);
            }
        }
        path.close();
    })
}

fn square_points(size: f64) -> Vec<(f64, f64)> {
    let half = size * 0.5;
    vec![(-half, -half), (half, -half), (half, half), (-half, half)]
}

fn cross_points(size: f64) -> Vec<(f64, f64)> {
    let arm = size * 0.3;
    let outer = size * 0.5;
    vec![
        (-arm, -outer),
        (arm, -outer),
        (arm, -arm),
        (outer, -arm),
        (outer, arm),
        (arm, arm),
        (arm, outer),
        (-arm, outer),
        (-arm, arm),
        (-outer, arm),
        (-outer, -arm),
        (-arm, -arm),
    ]
}

fn spark_points(size: f64) -> Vec<(f64, f64)> {
    let outer = size * 0.5;
    let inner = size * 0.13;
    vec![
        (0.0, -outer),
        (inner, -inner),
        (outer, 0.0),
        (inner, inner),
        (0.0, outer),
        (-inner, inner),
        (-outer, 0.0),
        (-inner, -inner),
    ]
}

fn line_gradient_layout(
    view: &View,
    center_x: f64,
    center_y: f64,
    rotation: f64,
    width: f64,
    height: f64,
) -> (Point, Point) {
    let start = local_to_stage(view, center_x, center_y, rotation, -width * 0.55, -height * 0.28);
    let end = local_to_stage(view, center_x, center_y, rotation, width * 0.55, height * 0.28);
    (start, end)
}

#[allow(clippy::too_many_arguments)]
fn line_gradient(
    view: &View,
    center_x: f64,
    center_y: f64,
    rotation: f64,
    width: f64,
    height: f64,
    secondary: Rgb,
    accent: Rgb,
    opacity: f64,
) -> gradient::Linear {
    let (start, end) = line_gradient_layout(view, center_x, center_y, rotation, width, height);
    gradient::Linear::new(start, end)
        .add_stop(0.0, crate::color(secondary, (opacity * 0.18) as f32))
        .add_stop(0.28, crate::color(mix_rgb(secondary, accent, 0.24), (opacity * 0.58) as f32))
        .add_stop(0.54, crate::color(mix_rgb(secondary, accent, 0.62), (opacity * 0.92) as f32))
        .add_stop(1.0, crate::color(accent, (opacity * 0.7) as f32))
}

fn stroke_with_width(width: f32, line_cap: LineCap) -> Stroke<'static> {
    let mut stroke = Stroke::default().with_width(width);
    stroke.line_cap = line_cap;
    stroke
}

/// `drawFumeBackground`.
#[allow(clippy::too_many_arguments)]
pub fn draw_background(
    frame: &mut Frame,
    scene: &BackgroundScene,
    theme: &Theme,
    time: f64,
    audio: &AudioFrame,
    parallax: Option<&Parallax>,
    object_opacity_multiplier: f64,
    view: &View,
) {
    let multiplier = clamp(object_opacity_multiplier, 0.0, 2.0);
    let secondary = theme.secondary;
    let accent = theme.accent;
    for shape in &scene.shapes {
        let band_value = shape.audio_band.map(|band| audio_band_value(audio, band));
        let (audio_scale, audio_opacity_boost) = match band_value {
            Some(value) => {
                let response = clamp((value - 10.0) / 190.0, 0.0, 1.0);
                (mix(0.95, 1.45, response), mix(0.85, 1.55, response))
            }
            None => (1.0, 1.0),
        };
        let shape_color = if shape.color == ShapeColor::Accent { accent } else { secondary };
        let layer_response = mix(0.58, 1.16, shape.depth);
        let parallax_strength = parallax.map_or(1.0, |parallax| parallax.strength);
        let (parallax_offset_x, parallax_offset_y) = match parallax {
            Some(parallax) => (
                (parallax.camera_x - parallax.origin_x) * (1.0 - layer_response) * parallax_strength,
                (parallax.camera_y - parallax.origin_y) * (1.0 - layer_response) * parallax_strength,
            ),
            None => (0.0, 0.0),
        };
        let rendered_x = shape.x + parallax_offset_x;
        let rendered_y = shape.y + parallax_offset_y;
        let rendered_width = shape.width * audio_scale;
        let rendered_height = shape.height * audio_scale;
        let rendered_rotation = shape.rotation + time * shape.rotation_speed;
        let opacity = clamp(shape.opacity * audio_opacity_boost * multiplier, 0.0, 0.42);
        if shape.kind == ShapeKind::Spark {
            let path = polygon_path(view, rendered_x, rendered_y, rendered_rotation, &spark_points(rendered_width));
            let width = (shape.stroke_width * view.scale) as f32;
            let shadow_alpha = shape.opacity * audio_opacity_boost * 0.75 * multiplier;
            let shadow_blur = (10.0 * audio_scale) as f32;
            if shadow_alpha > 0.002 && shadow_blur > 0.01 && width > 0.0 {
                for spread in [0.5_f32, 1.0, 1.5, 2.0] {
                    let glow_stroke = stroke_with_width(width + shadow_blur * spread, LineCap::Butt)
                        .with_color(crate::color(shape_color, (clamp(shadow_alpha, 0.0, 1.0) * 0.22) as f32));
                    frame.stroke(&path, glow_stroke);
                }
            }
            let stroke = stroke_with_width(width, LineCap::Butt)
                .with_color(crate::color(shape_color, clamp(opacity, 0.0, 0.42) as f32));
            frame.stroke(&path, stroke);
        } else {
            let stroke_width = shape.stroke_width;
            let base_width = ((stroke_width * 0.28).max(0.14) * view.scale) as f32;
            let top_width = ((stroke_width * 0.92).max(0.78) * view.scale) as f32;
            let base_gradient = line_gradient(
                view,
                rendered_x,
                rendered_y,
                rendered_rotation,
                rendered_width,
                rendered_height,
                secondary,
                accent,
                clamp(opacity * 0.56, 0.0, 1.0),
            );
            let top_gradient = line_gradient(
                view,
                rendered_x,
                rendered_y,
                rendered_rotation,
                rendered_width,
                rendered_height,
                secondary,
                accent,
                clamp(opacity, 0.0, 1.0),
            );
            match shape.kind {
                ShapeKind::Ring => {
                    let gap_start = shape.ring_gap_start.unwrap_or(-PI * 0.18);
                    let gap_size = clamp(shape.ring_gap_size.unwrap_or(PI * 0.2), 0.18, PI * 0.6);
                    let center = view.point(rendered_x, rendered_y);
                    let radius = (rendered_width * 0.5 * view.scale) as f32;
                    // Rings are circles (the original's ellipse radii are both width / 2), so the
                    // context rotation folds into the arc's start and end angles.
                    let start_angle = gap_start + gap_size + rendered_rotation;
                    let end_angle = gap_start + PI * 2.0 + rendered_rotation;
                    let path = Path::new(|path| {
                        path.arc(Arc {
                            center,
                            radius,
                            start_angle: Radians(start_angle as f32),
                            end_angle: Radians(end_angle as f32),
                        });
                    });
                    let mut base = stroke_with_width(base_width, LineCap::Round);
                    base.style = Style::Gradient(Gradient::Linear(base_gradient));
                    frame.stroke(&path, base);
                    let mut top = stroke_with_width(top_width, LineCap::Round);
                    top.style = Style::Gradient(Gradient::Linear(top_gradient));
                    frame.stroke(&path, top);
                }
                ShapeKind::Square | ShapeKind::Cross => {
                    let points = if shape.kind == ShapeKind::Square {
                        square_points(rendered_width)
                    } else {
                        cross_points(rendered_width)
                    };
                    let path = polygon_path(view, rendered_x, rendered_y, rendered_rotation, &points);
                    let mut base = stroke_with_width(base_width, LineCap::Butt);
                    base.style = Style::Gradient(Gradient::Linear(base_gradient));
                    frame.stroke(&path, base);
                    let mut top = stroke_with_width(top_width, LineCap::Butt);
                    top.style = Style::Gradient(Gradient::Linear(top_gradient));
                    frame.stroke(&path, top);
                }
                ShapeKind::Spark => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport() -> Viewport {
        Viewport { width: 1280.0, height: 720.0 }
    }

    fn bounds() -> PaperBounds {
        PaperBounds { left: 200.0, top: 150.0, right: 2800.0, bottom: 1850.0 }
    }

    #[test]
    fn scene_shapes_are_deterministic_and_sorted_by_depth() {
        let first = build_background_scene(viewport(), (3000.0, 2000.0), Some(&bounds()), "song:Midnight Default");
        let second = build_background_scene(viewport(), (3000.0, 2000.0), Some(&bounds()), "song:Midnight Default");
        assert_eq!(first.width, 3000.0);
        assert_eq!(first.height, 2000.0);
        assert_eq!(first.shapes.len(), 8 + 12, "wide worlds get eight shapes and twelve sparks");
        assert_eq!(second.shapes.len(), first.shapes.len());
        for (left, right) in first.shapes.iter().zip(&second.shapes) {
            assert_eq!(left.kind, right.kind);
            assert_eq!(left.x.to_bits(), right.x.to_bits());
            assert_eq!(left.y.to_bits(), right.y.to_bits());
            assert_eq!(left.rotation.to_bits(), right.rotation.to_bits());
            assert_eq!(left.opacity.to_bits(), right.opacity.to_bits());
        }
        assert!(first.shapes.windows(2).all(|pair| pair[0].depth <= pair[1].depth));
        assert_eq!(first.shapes.iter().filter(|shape| shape.kind == ShapeKind::Spark).count(), 12);
        assert_eq!(first.shapes.iter().filter(|shape| shape.audio_band.is_some()).count(), 12);
        for shape in first.shapes.iter().filter(|shape| shape.kind != ShapeKind::Spark) {
            assert!((0.0..=3000.0).contains(&shape.x));
            assert!((0.0..=2000.0).contains(&shape.y));
        }
        assert!(
            first
                .shapes
                .iter()
                .filter(|shape| shape.kind == ShapeKind::Ring)
                .all(|shape| shape.ring_gap_start.is_some())
        );
        assert!(
            first
                .shapes
                .iter()
                .filter(|shape| shape.kind == ShapeKind::Square)
                .all(|shape| shape.ring_gap_start.is_none())
        );
    }

    #[test]
    fn tall_worlds_get_fewer_shapes_and_sparks() {
        let scene = build_background_scene(viewport(), (1000.0, 3000.0), None, "seed");
        assert_eq!(scene.shapes.len(), 7 + 9);
    }

    #[test]
    fn different_seeds_compose_different_shapes() {
        let first = build_background_scene(viewport(), (3000.0, 2000.0), Some(&bounds()), "a");
        let second = build_background_scene(viewport(), (3000.0, 2000.0), Some(&bounds()), "b");
        assert!(first.shapes.iter().zip(&second.shapes).any(|(left, right)| left.x.to_bits() != right.x.to_bits()));
    }

    #[test]
    fn invalid_inputs_yield_an_empty_scene() {
        let scene = build_background_scene(Viewport { width: 0.0, height: 720.0 }, (3000.0, 2000.0), None, "seed");
        assert!(scene.shapes.is_empty());
        assert_eq!(scene.width, 3000.0);
        let scene = build_background_scene(viewport(), (0.0, 2000.0), None, "seed");
        assert!(scene.shapes.is_empty());
        assert_eq!(scene.width, 1280.0);
    }

    #[test]
    fn local_points_rotate_then_translate_and_map_through_the_view() {
        let view = View { scale: 2.0, offset_x: 10.0, offset_y: 20.0 };
        let point = local_to_stage(&view, 100.0, 50.0, std::f64::consts::FRAC_PI_2, 10.0, 0.0);
        assert!((f64::from(point.x) - (10.0 + (100.0) * 2.0)).abs() < 1e-3);
        assert!((f64::from(point.y) - (20.0 + (60.0) * 2.0)).abs() < 1e-3);
    }
}
