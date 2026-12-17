// Diorama (镜台): a depth-sorted point-cloud flythrough. Lyric planes approach from the
// vanishing point, hold for the line, and pass the camera while geometric formations drift by.

use std::rc::Rc;

use folia_core::{Line, Rgb, Theme};
use iced::alignment::Vertical;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Path, Text};
use iced::{Font, Point, Size, Vector};

use crate::seed::{Rng, hash01};
use crate::styles::support::{text_width, timed_words};
use crate::tuning::{Choice, Group, Item, Manifest, Values};
use crate::{LayoutCache, Scene, color};

const GEOMETRY_MODES: [Choice; 6] = [
    Choice { value: "all", label_key: "options.dioramaGeometryAll", requires: None },
    Choice { value: "clouds", label_key: "options.dioramaGeometryClouds", requires: None },
    Choice { value: "strands", label_key: "options.dioramaGeometryStrands", requires: None },
    Choice { value: "blobs", label_key: "options.dioramaGeometryBlobs", requires: None },
    Choice { value: "ribbons", label_key: "options.dioramaGeometryRibbons", requires: None },
    Choice { value: "rings", label_key: "options.dioramaGeometryRings", requires: None },
];
const ITEMS: [Item; 19] = [
    Item::Slider {
        key: "cameraSpeed",
        label_key: "options.dioramaCameraSpeed",
        hint_key: None,
        min: 0.1,
        max: 3.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "motionAmount",
        label_key: "options.dioramaMotionAmount",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Select {
        key: "geometryMode",
        label_key: "options.dioramaGeometry",
        hint_key: None,
        options: &GEOMETRY_MODES,
        default: "all",
    },
    Item::Slider {
        key: "particleDensity",
        label_key: "options.dioramaParticleDensity",
        hint_key: None,
        min: 96.0,
        max: 1536.0,
        step: 24.0,
        default: 576.0,
    },
    Item::Slider {
        key: "particleScale",
        label_key: "options.dioramaParticleScale",
        hint_key: None,
        min: 0.65,
        max: 1.6,
        step: 0.05,
        default: 1.0,
    },
    Item::Switch { key: "showParticles", label_key: "options.dioramaShowParticles", hint_key: None, default: true },
    Item::Switch {
        key: "particleGlowEnabled",
        label_key: "options.dioramaParticleGlowEnabled",
        hint_key: None,
        default: true,
    },
    Item::Slider {
        key: "particleGlowIntensity",
        label_key: "options.dioramaParticleGlowIntensity",
        hint_key: None,
        min: 0.1,
        max: 1.5,
        step: 0.05,
        default: 0.65,
    },
    Item::Slider {
        key: "backgroundParticleCircumference",
        label_key: "options.dioramaBackgroundCircumference",
        hint_key: None,
        min: 4.0,
        max: 48.0,
        step: 2.0,
        default: 28.0,
    },
    Item::Slider {
        key: "backgroundParticleRadial",
        label_key: "options.dioramaBackgroundRadial",
        hint_key: None,
        min: 1.0,
        max: 4.0,
        step: 1.0,
        default: 2.0,
    },
    Item::Switch { key: "glowEnabled", label_key: "options.dioramaGlowEnabled", hint_key: None, default: true },
    Item::Slider {
        key: "glowIntensity",
        label_key: "options.dioramaGlowIntensity",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Switch { key: "soulEnabled", label_key: "options.dioramaSoulEnabled", hint_key: None, default: true },
    Item::Slider {
        key: "soulIntensity",
        label_key: "options.dioramaSoulIntensity",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Switch {
        key: "soulActiveEnabled",
        label_key: "options.dioramaSoulActiveEnabled",
        hint_key: None,
        default: false,
    },
    Item::Switch {
        key: "gradientEnabled",
        label_key: "options.dioramaGradientEnabled",
        hint_key: None,
        default: false,
    },
    Item::Slider {
        key: "gradientIntensity",
        label_key: "options.dioramaGradientIntensity",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Switch {
        key: "keywordColoringEnabled",
        label_key: "options.dioramaKeywordColoring",
        hint_key: None,
        default: true,
    },
    Item::Slider {
        key: "particleGlowStrength",
        label_key: "options.dioramaParticleGlowStrength",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
];
const GROUPS: [Group; 1] =
    [Group { id: "vis-diorama", title_key: "options.dioramaSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("diorama_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    camera_speed: f32,
    motion: f32,
    geometry: &'static str,
    density: f32,
    particle_scale: f32,
    particles: bool,
    particle_glow: bool,
    particle_glow_intensity: f32,
    particle_glow_strength: f32,
    circ: f32,
    radial: f32,
    glow: bool,
    glow_intensity: f32,
    soul: bool,
    soul_intensity: f32,
    soul_active: bool,
    gradient: bool,
    gradient_intensity: f32,
    keyword_colors: bool,
}

impl Tuning {
    fn read(values: &Values) -> Self {
        let manifest = manifest();
        let geometry = match values.choice(manifest, "geometryMode") {
            "clouds" => "clouds",
            "strands" => "strands",
            "blobs" => "blobs",
            "ribbons" => "ribbons",
            "rings" => "rings",
            _ => "all",
        };
        Self {
            camera_speed: values.number(manifest, "cameraSpeed"),
            motion: values.number(manifest, "motionAmount"),
            geometry,
            density: values.number(manifest, "particleDensity"),
            particle_scale: values.number(manifest, "particleScale"),
            particles: values.flag(manifest, "showParticles"),
            particle_glow: values.flag(manifest, "particleGlowEnabled"),
            particle_glow_intensity: values.number(manifest, "particleGlowIntensity"),
            particle_glow_strength: values.number(manifest, "particleGlowStrength"),
            circ: values.number(manifest, "backgroundParticleCircumference"),
            radial: values.number(manifest, "backgroundParticleRadial"),
            glow: values.flag(manifest, "glowEnabled"),
            glow_intensity: values.number(manifest, "glowIntensity"),
            soul: values.flag(manifest, "soulEnabled"),
            soul_intensity: values.number(manifest, "soulIntensity"),
            soul_active: values.flag(manifest, "soulActiveEnabled"),
            gradient: values.flag(manifest, "gradientEnabled"),
            gradient_intensity: values.number(manifest, "gradientIntensity"),
            keyword_colors: values.flag(manifest, "keywordColoringEnabled"),
        }
    }
}

pub struct PlaneWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub x: f32,
    pub width: f32,
}

#[derive(Default)]
pub struct PlaneRow {
    pub words: Vec<PlaneWord>,
    pub width: f32,
    pub height: f32,
}

pub struct PlaneLayout {
    pub rows: Vec<PlaneRow>,
    pub width: f32,
    pub height: f32,
    pub px: f32,
}

struct Colors {
    sky_top: Rgb,
    sky_bottom: Rgb,
    primary: Rgb,
    accent: Rgb,
    muted: Rgb,
    deep: Rgb,
}

fn colors(theme: &Theme) -> Colors {
    let dark = luminance(theme.background) < 0.45;
    Colors {
        sky_top: if dark {
            theme.background.mix(Rgb::hex(0x060914), 0.55)
        } else {
            theme.background.mix(Rgb::hex(0xe9e4f2), 0.35)
        },
        sky_bottom: if dark {
            theme.background.mix(theme.accent, 0.10)
        } else {
            theme.background.mix(Rgb::hex(0xf5ead9), 0.4)
        },
        primary: theme.primary,
        accent: if theme.accent == theme.background { theme.primary } else { theme.accent },
        muted: theme.secondary,
        deep: theme.background,
    }
}

fn luminance(rgb: Rgb) -> f32 {
    (0.2126 * f32::from(rgb.r) + 0.7152 * f32::from(rgb.g) + 0.0722 * f32::from(rgb.b)) / 255.0
}

pub fn draw(scene: &Scene<'_>, layouts: &mut LayoutCache<PlaneLayout>, frame: &mut Frame, size: Size) {
    let tuning = Tuning::read(&scene.tuning);
    let palette = colors(scene.theme);
    let center = Point::new(size.width / 2.0, size.height * 0.50);
    let focal = size.height * 0.92;
    let camera_z = scene.time as f32 * 11.0 * tuning.camera_speed.max(0.05);
    let camera_x = (scene.time as f32 * 0.16).sin() * 1.5 * tuning.motion;
    let camera_y = (scene.time as f32 * 0.13).cos() * 0.8 * tuning.motion;
    let roll = (scene.time as f32 * 0.10).sin() * 0.035 * tuning.motion;
    sky(scene, &palette, frame, size);
    dust(scene, &palette, &tuning, frame, size, center, focal, camera_x, camera_y, roll);
    if tuning.particles {
        formations(scene, &palette, &tuning, frame, size, center, focal, camera_x, camera_y, roll, camera_z);
    }
    planes(scene, layouts, &palette, &tuning, frame, size, center, focal);
    fog(&palette, frame, size);
}

fn sky(scene: &Scene<'_>, palette: &Colors, frame: &mut Frame, size: Size) {
    let bands = 18;
    for band in 0..bands {
        let t = band as f32 / (bands - 1) as f32;
        let rgb = palette.sky_top.mix(palette.sky_bottom, t);
        let y = size.height * band as f32 / bands as f32;
        frame.fill_rectangle(
            Point::new(0.0, y),
            Size::new(size.width, size.height / bands as f32 + 1.0),
            color(rgb, 1.0),
        );
    }
    // A soft glow at the vanishing point.
    for ring in (1..=5).rev() {
        let radius = size.height * 0.06 * ring as f32;
        frame
            .fill(&Path::circle(Point::new(size.width / 2.0, size.height * 0.5), radius), color(palette.accent, 0.018));
    }
    let _ = scene;
}

fn rotate2(point: Point, center: Point, angle: f32) -> Point {
    if angle.abs() < 0.0001 {
        return point;
    }
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    let (sin, cos) = angle.sin_cos();
    Point::new(center.x + dx * cos - dy * sin, center.y + dx * sin + dy * cos)
}

fn project(
    point: [f32; 3],
    camera_x: f32,
    camera_y: f32,
    z: f32,
    center: Point,
    focal: f32,
    roll: f32,
) -> Option<(Point, f32)> {
    if z <= 0.6 {
        return None;
    }
    let scale = focal / z;
    let screen = Point::new(center.x + (point[0] - camera_x) * scale, center.y - (point[1] - camera_y) * scale);
    let screen = rotate2(screen, center, roll);
    if screen.x < -size_margin(focal) || screen.x > focal * 8.0 || screen.y < -focal || screen.y > focal * 6.0 {
        // The actual visibility check happens against the canvas bounds in callers; this loose guard
        // only drops extreme near-camera projections.
    }
    Some((screen, scale))
}

fn size_margin(focal: f32) -> f32 {
    focal * 4.0
}

fn dust(
    scene: &Scene<'_>,
    palette: &Colors,
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    center: Point,
    focal: f32,
    camera_x: f32,
    camera_y: f32,
    roll: f32,
) {
    let seed = crate::seed::hash(&format!("{}-dust", scene.seed));
    let count = ((tuning.circ * tuning.radial).round() as usize).clamp(12, 220);
    let camera_z = scene.time as f32 * 11.0 * tuning.camera_speed.max(0.05);
    let mut points: Vec<([f32; 3], f32, f32)> = Vec::with_capacity(count);
    for index in 0..count {
        let angle = hash01(seed, index as u32, 0x71) * std::f32::consts::TAU;
        let radius = 5.0 + hash01(seed, index as u32, 0x72) * 17.0;
        let base_z = 2.0 + hash01(seed, index as u32, 0x73) * 100.0;
        let z = 2.0 + (base_z - camera_z * 0.55).rem_euclid(100.0);
        let x = angle.cos() * radius;
        let y = angle.sin() * radius * 0.62;
        let brightness = 0.16 + hash01(seed, index as u32, 0x74) * 0.46;
        points.push(([x, y, z], brightness, 0.45 + hash01(seed, index as u32, 0x75) * 0.9));
    }
    points.sort_by(|a, b| b.0[2].total_cmp(&a.0[2]));
    for (point, brightness, scale) in points {
        let Some((screen, _)) = project(point, camera_x, camera_y, point[2], center, focal, roll) else { continue };
        if screen.x < -20.0 || screen.y < -20.0 || screen.x > size.width + 20.0 || screen.y > size.height + 20.0 {
            continue;
        }
        let depth_fade = (1.0 - point[2] / 110.0).clamp(0.08, 1.0);
        let radius = (1.0 + scale * 0.012) * scale;
        let rgb = if (point[2] as u32 + brightness as u32) % 5 == 0 { palette.accent } else { palette.primary };
        frame.fill(&Path::circle(screen, radius.max(0.6)), color(rgb, brightness * depth_fade * 0.75));
    }
}

fn formation_point(seed: u32, kind: usize, index: usize, count: usize) -> [f32; 3] {
    let t = if count > 1 { index as f32 / (count - 1) as f32 } else { 0.0 };
    let a = hash01(seed, index as u32, 0x11) * 2.0 - 1.0;
    let b = hash01(seed, index as u32, 0x12) * 2.0 - 1.0;
    let c = hash01(seed, index as u32, 0x13) * 2.0 - 1.0;
    match kind {
        1 => {
            // Strands / double helix.
            let angle = t * std::f32::consts::TAU * 2.2 + a * 0.15;
            [angle.cos() * 0.55, angle.sin() * 0.55, t * 2.0 - 1.0]
        }
        2 => {
            // Spherical blob shell.
            let theta = a * std::f32::consts::PI;
            let phi = b * std::f32::consts::TAU;
            [theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos()]
        }
        3 => {
            // Ribbon waves.
            let angle = t * std::f32::consts::TAU * 1.4;
            [t * 2.0 - 1.0, angle.sin() * 0.42 + a * 0.08, angle.cos() * 0.5 + b * 0.08]
        }
        4 => {
            // Rings / torus.
            let theta = t * std::f32::consts::TAU;
            let phi = a * std::f32::consts::TAU;
            let major = 0.82;
            let minor = 0.2;
            [(major + minor * phi.cos()) * theta.cos(), (major + minor * phi.cos()) * theta.sin(), minor * phi.sin()]
        }
        _ => {
            // Clouds: loose volumetric cloud with a few brighter core points.
            if index % 5 == 0 { [a * 0.3, b * 0.3, c * 0.3] } else { [a, b, c] }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn formations(
    scene: &Scene<'_>,
    palette: &Colors,
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    center: Point,
    focal: f32,
    camera_x: f32,
    camera_y: f32,
    roll: f32,
    camera_z: f32,
) {
    let spacing = 27.0;
    let first_station = (camera_z / spacing).floor() as i32 - 1;
    let station_count = 4;
    let per_station = ((tuning.density / 576.0) * 82.0).round().clamp(16.0, 200.0) as usize;
    let mut points: Vec<(Point, f32, Rgb, f32, bool)> = Vec::new();
    for offset in 0..station_count {
        let station = first_station + offset;
        let world_z = station as f32 * spacing + 9.0;
        let z = world_z - camera_z;
        if !(1.2..=95.0).contains(&z) {
            continue;
        }
        let seed = crate::seed::mix(crate::seed::hash(scene.seed), station as u32 ^ 0x51f3);
        let mut rng = Rng::from_number(seed);
        let kind = match tuning.geometry {
            "clouds" => 0,
            "strands" => 1,
            "blobs" => 2,
            "ribbons" => 3,
            "rings" => 4,
            _ => rng.index(5),
        };
        let angle = rng.next_f32() * std::f32::consts::TAU;
        let orbit = 4.2 + rng.next_f32() * 6.5;
        let offset_x = angle.cos() * orbit;
        let offset_y = angle.sin() * orbit * 0.7;
        let size_scale = 1.9 + rng.next_f32() * 2.6;
        let rgb = if station.rem_euclid(3) == 0 {
            palette.accent
        } else if station.rem_euclid(3) == 1 {
            palette.primary
        } else {
            palette.primary.mix(palette.accent, 0.55)
        };
        let fade = (1.0 - z / 100.0).clamp(0.12, 1.0);
        let station_brightness = 0.5 + rng.next_f32() * 0.4;
        for index in 0..per_station {
            let local = formation_point(seed, kind, index, per_station);
            let point = [local[0] * size_scale + offset_x, local[1] * size_scale + offset_y, world_z];
            let Some((screen, scale)) = project(point, camera_x, camera_y, z, center, focal, roll) else { continue };
            if screen.x < -60.0 || screen.y < -60.0 || screen.x > size.width + 60.0 || screen.y > size.height + 60.0 {
                continue;
            }
            let radius = (scale * 0.0105 * tuning.particle_scale).clamp(0.55, 9.0);
            let brightness = station_brightness * (0.65 + hash01(seed, index as u32, 0x77) * 0.5) * fade;
            let is_bright = index % 7 == 0;
            points.push((
                screen,
                radius,
                if is_bright { rgb.mix(palette.primary, 0.35) } else { rgb },
                brightness,
                is_bright,
            ));
        }
    }
    points.sort_by(|a, b| b.0.y.total_cmp(&a.0.y));
    for (point, radius, rgb, brightness, bright) in points {
        if tuning.particle_glow && (bright || tuning.particle_glow_intensity > 0.4) {
            let halo = radius * (3.2 + tuning.particle_glow_intensity * 2.4);
            frame.fill(
                &Path::circle(point, halo),
                color(
                    rgb,
                    0.035 * tuning.particle_glow_intensity * brightness * tuning.particle_glow_strength.max(0.1),
                ),
            );
        }
        frame.fill(&Path::circle(point, radius), color(rgb, (0.45 + brightness * 0.5).clamp(0.15, 0.96)));
        if bright {
            frame.fill(&Path::circle(point, radius * 0.5), color(rgb.mix(Rgb::hex(0xffffff), 0.4), 0.9));
        }
    }
}

fn build_layout(line: &Line, scene: &Scene<'_>, size: Size) -> PlaneLayout {
    let words = timed_words(line);
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let mut px = (size.height * 0.082).clamp(24.0, 126.0) * scene.font_scale.clamp(0.55, 2.2);
    let max_width = size.width * 0.68;
    for _ in 0..7 {
        let gap = px * 0.20;
        let mut rows: Vec<PlaneRow> = Vec::new();
        let mut current = PlaneRow { words: Vec::new(), width: 0.0, height: px * 1.15 };
        let mut cursor = 0.0_f32;
        for word in &words {
            let text = word.text.trim();
            if text.is_empty() {
                continue;
            }
            let width = text_width(text, font, px).max(1.0);
            if !current.words.is_empty() && cursor + width > max_width {
                current.width = cursor - gap;
                rows.push(std::mem::take(&mut current));
                current.height = px * 1.15;
                cursor = 0.0;
            }
            current.words.push(PlaneWord { text: text.to_owned(), start: word.start, end: word.end, x: cursor, width });
            cursor += width + gap;
        }
        if !current.words.is_empty() {
            current.width = cursor - gap;
            rows.push(current);
        }
        if rows.len() <= 4 || px <= 12.0 {
            let width = rows.iter().map(|row| row.width).fold(0.0_f32, f32::max);
            let height: f32 = rows.iter().map(|row| row.height + px * 0.22).sum::<f32>() - px * 0.22;
            return PlaneLayout { rows, width, height: height.max(0.0), px };
        }
        px *= 0.87;
    }
    PlaneLayout { rows: Vec::new(), width: 0.0, height: 0.0, px }
}

fn plane_state(index: usize, time: f64, scene: &Scene<'_>) -> Option<(f32, f32)> {
    let line = scene.lyrics.lines.get(index)?;
    let next_start = scene.lyrics.lines.get(index + 1).map_or(f64::INFINITY, |next| next.start);
    let enter_start = line.start - 1.35;
    let cruise_end = line.end.min(next_start).max(line.start + 0.5);
    let exit_end = cruise_end + 1.35;
    if time < enter_start || time > exit_end {
        return None;
    }
    if time < line.start {
        let duration = (line.start - enter_start).max(0.2);
        let p = ((time - enter_start) / duration).clamp(0.0, 1.0) as f32;
        let eased = 1.0 - (1.0 - p).powi(3);
        Some((38.0 + (7.0 - 38.0) * eased, (p * 1.6).clamp(0.0, 1.0)))
    } else if time <= cruise_end {
        let settle = ((time - line.start) / 0.45).clamp(0.0, 1.0) as f32;
        let overshoot = (1.0 - settle).powi(2) * 0.8;
        Some((7.0 + overshoot, 1.0))
    } else {
        let duration = (exit_end - cruise_end).max(0.2);
        let p = ((time - cruise_end) / duration).clamp(0.0, 1.0) as f32;
        Some((7.0 - p.powi(2) * 5.2, (1.0 - p).powf(1.4)))
    }
}

#[allow(clippy::too_many_arguments)]
fn planes(
    scene: &Scene<'_>,
    layouts: &mut LayoutCache<PlaneLayout>,
    palette: &Colors,
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    center: Point,
    focal: f32,
) {
    let active = scene.lyrics.line_at(scene.time);
    let start_index = active.map_or(0, |index| index.saturating_sub(1));
    let end_index = active.map_or(1, |index| (index + 2).min(scene.lyrics.lines.len().saturating_sub(1)));
    let mut visible: Vec<(usize, f32, f32)> = Vec::new();
    if !scene.lyrics.lines.is_empty() {
        for index in start_index..=end_index {
            if let Some((z, alpha)) = plane_state(index, scene.time, scene) {
                visible.push((index, z, alpha));
            }
        }
    }
    visible.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut drew = false;
    for (index, z, alpha) in visible {
        let Some(line) = scene.lyrics.lines.get(index) else { continue };
        let layout = layouts.get_or_insert(line, size, scene.font_scale, scene.layout_key(), || {
            Rc::new(build_layout(line, scene, size))
        });
        let seed = crate::seed::mix(crate::seed::hash(scene.seed), index as u32 + 0x81);
        let yaw = (hash01(seed, 1, 3) - 0.5) * 0.26;
        let tilt = (hash01(seed, 2, 3) - 0.5) * 0.10;
        let offset = (hash01(seed, 3, 3) - 0.5) * 0.10;
        let scale = 7.0 / z.max(0.8);
        let plane_center = Point::new(
            center.x + offset * size.width * scale,
            center.y + ((hash01(seed, 4, 3) - 0.5) * 0.05 * size.height * scale),
        );
        let fade = alpha.clamp(0.0, 1.0);
        frame.with_save(|frame| {
            frame.translate(Vector::new(plane_center.x, plane_center.y));
            frame.rotate(tilt * scale.clamp(0.4, 1.4));
            frame.scale_nonuniform(Vector::new(scale * (1.0 - yaw.abs() * 0.35), scale));
            draw_plane_text(scene, line, index, &layout, palette, tuning, frame, fade);
        });
        drew = true;
    }
    if !drew {
        draw_title(scene, palette, tuning, frame, size, center);
    }
    let _ = focal;
}

fn word_rgb(scene: &Scene<'_>, palette: &Colors, tuning: &Tuning, word: &PlaneWord, index: usize, total: usize) -> Rgb {
    if tuning.keyword_colors {
        for found in folia_core::word_color_ranges(&word.text, &scene.theme.word_colors) {
            if found.range.start == 0 && found.range.end == word.text.len() {
                return found.color;
            }
        }
    }
    if tuning.gradient {
        let t = if total > 1 { index as f32 / (total - 1) as f32 } else { 0.0 };
        return palette.primary.mix(palette.accent, (t * tuning.gradient_intensity).clamp(0.0, 1.0));
    }
    palette.primary
}

#[allow(clippy::too_many_arguments)]
fn draw_plane_text(
    scene: &Scene<'_>,
    _line: &Line,
    line_index: usize,
    layout: &PlaneLayout,
    palette: &Colors,
    tuning: &Tuning,
    frame: &mut Frame,
    fade: f32,
) {
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let total_words = layout.rows.iter().map(|row| row.words.len()).sum::<usize>().max(1);
    let mut y = -layout.height / 2.0;
    let mut word_index = 0usize;
    for row in &layout.rows {
        let row_left = -row.width / 2.0;
        for word in &row.words {
            let current = scene.time >= word.start && scene.time < word.end;
            let sung = scene.time >= word.end;
            let rgb = if current || sung {
                word_rgb(scene, palette, tuning, word, word_index, total_words)
            } else {
                palette.muted
            };
            let alpha = (if current {
                1.0
            } else if sung {
                0.92
            } else {
                0.42
            }) * fade;
            let center = Point::new(row_left + word.x + word.width / 2.0, y + row.height / 2.0);
            if tuning.soul && tuning.soul_intensity > 0.01 {
                let ghost_time = if current && tuning.soul_active {
                    (scene.time - word.start).max(0.0)
                } else if sung {
                    (scene.time - word.end).min(1.1)
                } else {
                    0.0
                };
                if ghost_time > 0.0 {
                    let drift = ghost_time as f32;
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: Point::new(center.x + drift * layout.px * 0.18, center.y - drift * layout.px * 0.36),
                        color: color(rgb, (1.0 - drift * 0.55).clamp(0.0, 1.0) * 0.20 * tuning.soul_intensity * fade),
                        size: (layout.px * (1.0 + drift * 0.12)).into(),
                        font,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: iced::widget::text::Shaping::Advanced,
                        ..Text::default()
                    });
                }
            }
            if current && tuning.glow && tuning.glow_intensity > 0.01 {
                for ring in [1.16_f32, 1.08] {
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: center,
                        color: color(palette.accent, 0.11 * tuning.glow_intensity * alpha),
                        size: (layout.px * ring).into(),
                        font,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: iced::widget::text::Shaping::Advanced,
                        ..Text::default()
                    });
                }
            }
            frame.fill_text(Text {
                content: word.text.clone(),
                position: Point::new(center.x + layout.px * 0.025, center.y + layout.px * 0.035),
                color: color(palette.deep, 0.55 * alpha),
                size: layout.px.into(),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
            frame.fill_text(Text {
                content: word.text.clone(),
                position: center,
                color: color(rgb, alpha),
                size: layout.px.into(),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
            if current {
                // A thin light bar under the current word marks the sung unit.
                frame.fill_rectangle(
                    Point::new(center.x - word.width / 2.0, center.y + layout.px * 0.56),
                    Size::new(word.width, (layout.px * 0.045).max(2.0)),
                    color(palette.accent, 0.9 * fade),
                );
            }
            word_index += 1;
        }
        y += row.height + layout.px * 0.22;
    }
    let _ = (_line, line_index);
}

fn draw_title(scene: &Scene<'_>, palette: &Colors, tuning: &Tuning, frame: &mut Frame, size: Size, center: Point) {
    let title = if scene.title.trim().is_empty() { "镜台".to_owned() } else { scene.title.trim().to_owned() };
    let artist = scene.artist.trim();
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let mut px = (size.height * 0.095).clamp(30.0, 150.0) * scene.font_scale.clamp(0.55, 2.2);
    while text_width(&title, font, px) > size.width * 0.72 && px > 16.0 {
        px *= 0.92;
    }
    if tuning.glow {
        for ring in [1.15_f32, 1.06] {
            frame.fill_text(Text {
                content: title.clone(),
                position: center,
                color: color(palette.accent, 0.08 * tuning.glow_intensity),
                size: (px * ring).into(),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
        }
    }
    frame.fill_text(Text {
        content: title,
        position: center,
        color: color(palette.primary, 0.96),
        size: px.into(),
        font,
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    if !artist.is_empty() {
        frame.fill_text(Text {
            content: artist.to_uppercase(),
            position: Point::new(center.x, center.y + px * 0.92),
            color: color(palette.muted, 0.85),
            size: (px * 0.22).into(),
            font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
    frame.fill_text(Text {
        content: "镜台 / DIORAMA".to_owned(),
        position: Point::new(size.width / 2.0, size.height * 0.86),
        color: color(palette.muted, 0.5),
        size: (size.height * 0.014).clamp(10.0, 15.0).into(),
        font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
}

fn fog(palette: &Colors, frame: &mut Frame, size: Size) {
    let bands = 10;
    for band in 0..bands {
        let t = band as f32 / bands as f32;
        let alpha = t * t * 0.20;
        let inset = 0.0;
        frame.fill_rectangle(
            Point::new(inset, 0.0),
            Size::new(size.width, size.height * 0.10 * (1.0 - t)),
            color(palette.deep, alpha),
        );
        frame.fill_rectangle(
            Point::new(inset, size.height - size.height * 0.10 * (1.0 - t)),
            Size::new(size.width, size.height * 0.10 * (1.0 - t)),
            color(palette.deep, alpha),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use folia_core::Lyrics;

    #[test]
    fn formation_points_are_deterministic_and_finite() {
        for kind in 0..5 {
            let a = formation_point(42, kind, 3, 60);
            let b = formation_point(42, kind, 3, 60);
            assert_eq!(a, b);
            assert!(a.iter().all(|value| value.is_finite()));
            assert!(a.iter().all(|value| value.abs() <= 1.8));
        }
    }

    #[test]
    fn planes_approach_then_pass_the_camera() {
        let lyrics = Lyrics {
            lines: vec![Line { text: "one two".to_owned(), start: 2.0, end: 4.0, ..Line::default() }],
            ..Lyrics::default()
        };
        let audio = folia_core::AudioFrame::default();
        let theme = Theme::MIDNIGHT;
        let scene = Scene {
            render_quality: folia_core::LyricRenderQuality::default(),
            static_mode: false,
            typography: crate::Typography::default(),
            style: crate::Style::Diorama,
            lyrics: &lyrics,
            time: 1.0,
            theme: &theme,
            daylight: false,
            smart_beat: folia_core::SmartBeat::default(),
            paused: false,
            font_scale: 1.0,
            seed: "diorama-test",
            stage: None,
            tuning: Values::default(),
            backdrop: true,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            portrait: None,
            preview: false,
            audio: &audio,
        };
        let (z_early, alpha_early) = plane_state(0, 1.0, &scene).unwrap_or((0.0, 0.0));
        let (z_mid, alpha_mid) = plane_state(0, 3.0, &scene).unwrap_or((0.0, 0.0));
        let (z_late, alpha_late) = plane_state(0, 4.8, &scene).unwrap_or((0.0, 0.0));
        assert!(z_early > z_mid);
        assert!(alpha_mid > alpha_early);
        assert!(z_late < z_mid);
        assert!(alpha_late < alpha_mid);
        assert!(plane_state(0, 9.0, &scene).is_none());
    }
}
