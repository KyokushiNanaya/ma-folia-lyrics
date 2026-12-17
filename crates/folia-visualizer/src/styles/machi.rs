// Machi (町景): three procedural miniature town dioramas — a convenience-store corner, a
// filling-station lot and a Kowloon bar alley — whose signs carry the lyrics. Time of day and
// weather resolve from the song seed when set to auto, so a paused or seeked frame is repeatable.

use folia_core::{Line, Rgb, Theme};
use iced::alignment::Vertical;
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Path, Stroke, Text};
use iced::{Font, Point, Rectangle, Size, Vector};

use crate::seed::{Rng, hash, hash01, mix};
use crate::styles::support::{pop, text_width, timed_words, wrap_words};
use crate::tuning::{Choice, Group, Item, Manifest, Values};
use crate::{Scene, color};

const SCENES: [Choice; 4] = [
    Choice { value: "auto", label_key: "options.machiSceneAuto", requires: None },
    Choice { value: "konbini", label_key: "options.machiScene_konbini", requires: None },
    Choice { value: "station", label_key: "options.machiScene_station", requires: None },
    Choice { value: "kowloon", label_key: "options.machiScene_kowloon", requires: None },
];
const TIMES: [Choice; 4] = [
    Choice { value: "auto", label_key: "options.machiTimeAuto", requires: None },
    Choice { value: "day", label_key: "options.machiTimeDay", requires: None },
    Choice { value: "dusk", label_key: "options.machiTimeDusk", requires: None },
    Choice { value: "night", label_key: "options.machiTimeNight", requires: None },
];
const WEATHERS: [Choice; 5] = [
    Choice { value: "auto", label_key: "options.machiWeatherAuto", requires: None },
    Choice { value: "clear", label_key: "options.machiWeatherClear", requires: None },
    Choice { value: "rain", label_key: "options.machiWeatherRain", requires: None },
    Choice { value: "fog", label_key: "options.machiWeatherFog", requires: None },
    Choice { value: "snow", label_key: "options.machiWeatherSnow", requires: None },
];
const CAMERAS: [Choice; 2] = [
    Choice { value: "default", label_key: "options.machiCameraDefault", requires: None },
    Choice { value: "custom", label_key: "options.machiCameraCustom", requires: None },
];
const ITEMS: [Item; 16] = [
    Item::Select { key: "scene", label_key: "options.machiScene", hint_key: None, options: &SCENES, default: "auto" },
    Item::Select {
        key: "timeOfDay",
        label_key: "options.machiTimeOfDay",
        hint_key: None,
        options: &TIMES,
        default: "auto",
    },
    Item::Select {
        key: "weather",
        label_key: "options.machiWeather",
        hint_key: None,
        options: &WEATHERS,
        default: "auto",
    },
    Item::Select {
        key: "camera",
        label_key: "options.machiCameraMode",
        hint_key: None,
        options: &CAMERAS,
        default: "default",
    },
    Item::Switch { key: "motion", label_key: "options.machiCameraMotion", hint_key: None, default: true },
    Item::Slider {
        key: "motionSpeed",
        label_key: "options.machiMotionSpeed",
        hint_key: None,
        min: 0.2,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "aperture",
        label_key: "options.machiAperture",
        hint_key: None,
        min: 1.4,
        max: 16.0,
        step: 0.1,
        default: 8.0,
    },
    Item::Switch { key: "dof", label_key: "options.machiDof", hint_key: None, default: true },
    Item::Slider {
        key: "focus",
        label_key: "options.machiFocus",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.5,
    },
    Item::Switch { key: "tiltShift", label_key: "options.machiTiltShift", hint_key: None, default: false },
    Item::Switch { key: "reflections", label_key: "options.machiReflections", hint_key: None, default: true },
    Item::Switch { key: "shadows", label_key: "options.machiShadows", hint_key: None, default: true },
    Item::Switch { key: "bloom", label_key: "options.machiBloom", hint_key: None, default: true },
    Item::Switch { key: "autoQuality", label_key: "options.machiAutoQuality", hint_key: None, default: true },
    Item::Switch { key: "ambientActors", label_key: "options.machiAmbientActors", hint_key: None, default: true },
    Item::Switch { key: "ownSky", label_key: "options.machiOwnSky", hint_key: None, default: true },
];
const GROUPS: [Group; 1] =
    [Group { id: "vis-machi", title_key: "options.machiSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("machi_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    scene: usize,
    time: usize,
    weather: usize,
    motion: bool,
    speed: f32,
    reflections: bool,
    shadows: bool,
    bloom: bool,
    ambient_actors: bool,
}

impl Tuning {
    fn read(scene: &Scene<'_>, values: &Values) -> Self {
        let manifest = manifest();
        let seed = hash(scene.seed);
        let scene_index = match values.choice(manifest, "scene") {
            "konbini" => 0,
            "station" => 1,
            "kowloon" => 2,
            _ => (seed % 3) as usize,
        };
        let time = match values.choice(manifest, "timeOfDay") {
            "day" => 0,
            "dusk" => 1,
            "night" => 2,
            _ => (mix(seed, 0x71a3) % 3) as usize,
        };
        let weather = match values.choice(manifest, "weather") {
            "clear" => 0,
            "rain" => 1,
            "fog" => 2,
            "snow" => 3,
            _ => {
                let roll = Rng::from_number(mix(seed, 0x5eaa)).next_f32();
                if roll < 0.35 {
                    1
                } else if roll < 0.65 {
                    0
                } else if roll < 0.85 {
                    2
                } else {
                    3
                }
            }
        };
        Self {
            scene: scene_index,
            time,
            weather,
            motion: values.flag(manifest, "motion"),
            speed: values.number(manifest, "motionSpeed"),
            reflections: values.flag(manifest, "reflections"),
            shadows: values.flag(manifest, "shadows"),
            bloom: values.flag(manifest, "bloom"),
            ambient_actors: values.flag(manifest, "ambientActors"),
        }
    }
}

fn lum(rgb: Rgb) -> f32 {
    (0.2126 * f32::from(rgb.r) + 0.7152 * f32::from(rgb.g) + 0.0722 * f32::from(rgb.b)) / 255.0
}

fn contrast(rgb: Rgb) -> Rgb {
    if lum(rgb) > 0.5 { Rgb::hex(0x0d1018) } else { Rgb::hex(0xfff7ef) }
}

#[derive(Clone, Copy)]
struct Mood {
    sky_top: Rgb,
    sky_bottom: Rgb,
    far: Rgb,
    facade: Rgb,
    side: Rgb,
    road: Rgb,
    sidewalk: Rgb,
    window_lit: Rgb,
    window_dark: Rgb,
    wire: Rgb,
    fog: Rgb,
    ambient: Rgb,
    lit_ratio: f32,
    glow: f32,
    wet: f32,
}

#[derive(Clone, Copy)]
struct Looks {
    mood: Mood,
    neon: [Rgb; 5],
    accent: Rgb,
    screen_ink: Rgb,
    screen_dim: Rgb,
    bezel: Rgb,
}

fn looks(theme: &Theme, time: usize, weather: usize) -> Looks {
    let base = match time {
        0 => Mood {
            sky_top: Rgb::hex(0x77b7de),
            sky_bottom: Rgb::hex(0xf2e5d3),
            far: Rgb::hex(0xaebdca),
            facade: Rgb::hex(0xd9d2c7),
            side: Rgb::hex(0xb4aea8),
            road: Rgb::hex(0x59616b),
            sidewalk: Rgb::hex(0x969a9e),
            window_lit: Rgb::hex(0xffe2a0),
            window_dark: Rgb::hex(0x6f8498),
            wire: Rgb::hex(0x333a45),
            fog: Rgb::hex(0xd7e2e8),
            ambient: Rgb::hex(0xfff6df),
            lit_ratio: 0.12,
            glow: 0.30,
            wet: 0.0,
        },
        1 => Mood {
            sky_top: Rgb::hex(0x342d5c),
            sky_bottom: Rgb::hex(0xf39a6b),
            far: Rgb::hex(0x69567a),
            facade: Rgb::hex(0x57495f),
            side: Rgb::hex(0x383044),
            road: Rgb::hex(0x302e3c),
            sidewalk: Rgb::hex(0x5a5361),
            window_lit: Rgb::hex(0xffce7a),
            window_dark: Rgb::hex(0x383b55),
            wire: Rgb::hex(0x171420),
            fog: Rgb::hex(0x8a7d94),
            ambient: Rgb::hex(0xffc17e),
            lit_ratio: 0.5,
            glow: 0.78,
            wet: 0.25,
        },
        _ => Mood {
            sky_top: Rgb::hex(0x060a16),
            sky_bottom: Rgb::hex(0x15213f),
            far: Rgb::hex(0x162036),
            facade: Rgb::hex(0x1b2132),
            side: Rgb::hex(0x101522),
            road: Rgb::hex(0x111621),
            sidewalk: Rgb::hex(0x262c3c),
            window_lit: Rgb::hex(0xffd288),
            window_dark: Rgb::hex(0x26324c),
            wire: Rgb::hex(0x05080e),
            fog: Rgb::hex(0x24324d),
            ambient: Rgb::hex(0xffdca0),
            lit_ratio: 0.72,
            glow: 1.0,
            wet: 0.45,
        },
    };
    let weather_tint = match weather {
        1 => Some((Rgb::hex(0x192233), 0.38)),
        2 => Some((base.fog, 0.42)),
        3 => Some((Rgb::hex(0xdfe9f5), 0.18)),
        _ => None,
    };
    let mut mood = base;
    if let Some((tint, amount)) = weather_tint {
        mood.sky_top = mood.sky_top.mix(tint, amount);
        mood.sky_bottom = mood.sky_bottom.mix(tint, amount * 0.85);
        mood.side = mood.side.mix(tint, amount * 0.25);
        mood.facade = mood.facade.mix(tint, amount * 0.15);
        mood.far = mood.far.mix(tint, amount * 0.35);
    }
    if weather == 1 {
        mood.wet = mood.wet.max(0.9);
        mood.glow = (mood.glow + 0.1).min(1.0);
        mood.lit_ratio = (mood.lit_ratio + 0.08).min(0.85);
    } else if weather == 3 {
        mood.wet = mood.wet.max(0.35);
    } else if weather == 2 {
        mood.glow *= 0.72;
    }
    mood.sky_bottom = mood.sky_bottom.mix(theme.accent, 0.07);
    mood.facade = mood.facade.mix(theme.background, 0.16);
    mood.side = mood.side.mix(theme.background, 0.20);
    let accent = theme.accent;
    let neon = [
        accent.mix(Rgb::hex(0xff4d8d), 0.46),
        accent.mix(Rgb::hex(0x43d9e6), 0.44),
        accent.mix(Rgb::hex(0xffd166), 0.45),
        accent.mix(Rgb::hex(0x9d7bff), 0.45),
        accent.mix(Rgb::hex(0x68e08f), 0.42),
    ];
    Looks {
        mood,
        neon,
        accent: if lum(accent) < 0.2 { Rgb::hex(0xffd166) } else { accent },
        screen_ink: Rgb::hex(0xf2f7ff),
        screen_dim: Rgb::hex(0x73829d),
        bezel: Rgb::hex(0x080b12),
    }
}

pub fn draw(scene: &Scene<'_>, frame: &mut Frame, size: Size) {
    if size.width <= 1.0 || size.height <= 1.0 {
        return;
    }
    let tuning = Tuning::read(scene, &scene.tuning);
    let world = looks(scene.theme, tuning.time, tuning.weather);
    let time = scene.time;
    let speed = tuning.speed.max(0.05);
    let center = Point::new(size.width / 2.0, size.height / 2.0);
    let drift_x = if tuning.motion { (time * 0.07 * speed as f64).sin() as f32 * size.width * 0.014 } else { 0.0 };
    let drift_y = if tuning.motion { (time * 0.05 * speed as f64).cos() as f32 * size.height * 0.004 } else { 0.0 };
    let zoom = if tuning.motion { 1.0 + (time * 0.043 * speed as f64).sin() as f32 * 0.010 } else { 1.0 };
    frame.with_save(|frame| {
        frame.translate(Vector::new(center.x + drift_x, center.y + drift_y));
        frame.scale(zoom);
        frame.translate(Vector::new(-center.x, -center.y));
        sky(frame, size, &world, tuning.time);
        match tuning.scene {
            0 => konbini(frame, scene, size, &world, &tuning),
            1 => station(frame, scene, size, &world, &tuning),
            _ => kowloon(frame, scene, size, &world, &tuning),
        }
        weather(frame, scene, size, &world, &tuning);
    });
    overlay(scene, frame, size, &world, &tuning);
}

fn sky(frame: &mut Frame, size: Size, world: &Looks, time: usize) {
    let bands = 18;
    for band in 0..bands {
        let t = band as f32 / (bands - 1) as f32;
        let rgb = world.mood.sky_top.mix(world.mood.sky_bottom, t);
        frame.fill_rectangle(
            Point::new(0.0, size.height * band as f32 / bands as f32),
            Size::new(size.width, size.height / bands as f32 + 1.0),
            color(rgb, 1.0),
        );
    }
    let seed = 0x5a1a_u32;
    if time > 0 {
        let mut rng = Rng::from_number(seed);
        for _ in 0..46 {
            let x = rng.next_f32() * size.width;
            let y = rng.next_f32() * size.height * 0.48;
            let alpha = if time == 2 { 0.28 + rng.next_f32() * 0.5 } else { 0.12 + rng.next_f32() * 0.22 };
            frame.fill(&Path::circle(Point::new(x, y), 0.8 + rng.next_f32() * 0.8), color(Rgb::hex(0xf4f8ff), alpha));
        }
    }
    // Sun, sunset or moon.
    let (center, radius, rgb) = match time {
        0 => (Point::new(size.width * 0.79, size.height * 0.17), size.height * 0.055, Rgb::hex(0xfff2c2)),
        1 => (Point::new(size.width * 0.70, size.height * 0.48), size.height * 0.085, Rgb::hex(0xffb27a)),
        _ => (Point::new(size.width * 0.76, size.height * 0.16), size.height * 0.052, Rgb::hex(0xf3f0dc)),
    };
    if time < 2 {
        for ring in (1..=3).rev() {
            frame.fill(&Path::circle(center, radius * (1.0 + ring as f32 * 0.55)), color(rgb, 0.035));
        }
    }
    frame.fill(&Path::circle(center, radius), color(rgb, if time == 1 { 0.88 } else { 0.92 }));
    if time == 2 {
        frame.fill(
            &Path::circle(Point::new(center.x + radius * 0.35, center.y - radius * 0.25), radius * 0.86),
            color(world.mood.sky_top.mix(world.mood.sky_bottom, 0.1), 0.92),
        );
    }
}

fn skyline(frame: &mut Frame, size: Size, horizon: f32, seed: u32, world: &Looks) {
    let mut rng = Rng::from_number(seed);
    let mut x = -10.0;
    while x < size.width + 10.0 {
        let width = size.width * (0.035 + rng.next_f32() * 0.055);
        let height = size.height * (0.05 + rng.next_f32() * 0.10);
        let y = horizon - height;
        let shade = world.mood.far.mix(world.mood.sky_bottom, rng.next_f32() * 0.25);
        frame.fill_rectangle(Point::new(x, y), Size::new(width + 1.0, height), color(shade, 1.0));
        if world.mood.lit_ratio > 0.08 && rng.next_f32() < 0.7 {
            for row in 0..3 {
                for col in 0..2 {
                    if rng.next_f32() < world.mood.lit_ratio * 0.8 {
                        frame.fill_rectangle(
                            Point::new(x + width * (0.25 + col as f32 * 0.35), y + height * (0.18 + row as f32 * 0.24)),
                            Size::new(width * 0.10, height * 0.06),
                            color(world.mood.window_lit, 0.55),
                        );
                    }
                }
            }
        }
        x += width + 2.0;
    }
}

fn ground(frame: &mut Frame, size: Size, horizon: f32, world: &Looks, sidewalk: f32, shadows: bool) {
    frame.fill_rectangle(
        Point::new(0.0, horizon),
        Size::new(size.width, size.height - horizon),
        color(world.mood.road, 1.0),
    );
    let walk_bottom = horizon + size.height * sidewalk;
    frame.fill_rectangle(
        Point::new(0.0, horizon),
        Size::new(size.width, walk_bottom - horizon),
        color(world.mood.sidewalk, 1.0),
    );
    frame.fill_rectangle(
        Point::new(0.0, walk_bottom - 1.5),
        Size::new(size.width, 1.5),
        color(world.mood.wire.mix(Rgb::hex(0xffffff), 0.25), 0.35),
    );
    if shadows {
        frame.fill_rectangle(
            Point::new(0.0, horizon),
            Size::new(size.width, size.height * 0.018),
            color(world.mood.wire, 0.22),
        );
    }
    // Perspective pavement seams.
    let vanish = Point::new(size.width * 0.5, horizon);
    for index in 0..10 {
        let x = size.width * index as f32 / 9.0;
        let target = Point::new(size.width * 0.5 + (x - size.width * 0.5) * 1.8, size.height);
        frame.stroke(
            &Path::line(vanish, target),
            Stroke::default().with_width(1.0).with_color(color(world.mood.sidewalk.mix(world.mood.road, 0.5), 0.22)),
        );
    }
}

fn window_grid(
    frame: &mut Frame,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    cols: usize,
    rows: usize,
    seed: u32,
    world: &Looks,
    lit_bias: f32,
) {
    let gap = (width / cols as f32 * 0.28).max(2.0);
    let cw = (width - gap * (cols as f32 + 1.0)) / cols as f32;
    let ch = (height - gap * (rows as f32 + 1.0)) / rows as f32;
    if cw <= 1.0 || ch <= 1.0 {
        return;
    }
    let ratio = (world.mood.lit_ratio + lit_bias).clamp(0.0, 1.0);
    for row in 0..rows {
        for col in 0..cols {
            let index = (row * cols + col) as u32;
            let lit = hash01(seed, index, 0x22) < ratio;
            let rgb = if lit {
                world.mood.window_lit.mix(world.neon[index as usize % world.neon.len()], 0.28)
            } else {
                world.mood.window_dark
            };
            let alpha = if lit { 0.86 } else { 0.75 };
            frame.fill_rectangle(
                Point::new(x + gap + col as f32 * (cw + gap), y + gap + row as f32 * (ch + gap)),
                Size::new(cw, ch),
                color(rgb, alpha),
            );
            if lit && world.mood.glow > 0.5 {
                frame.fill_rectangle(
                    Point::new(x + gap + col as f32 * (cw + gap) - 1.0, y + gap + row as f32 * (ch + gap) - 1.0),
                    Size::new(cw + 2.0, ch + 2.0),
                    color(rgb, 0.09),
                );
            }
        }
    }
}

fn building(frame: &mut Frame, rect: Rectangle, seed: u32, world: &Looks, cols: usize, rows: usize) {
    frame.fill_rectangle(rect.position(), rect.size(), color(world.mood.facade, 1.0));
    let side = (rect.width * 0.09).max(4.0);
    frame.fill_rectangle(
        Point::new(rect.x + rect.width - side, rect.y),
        Size::new(side, rect.height),
        color(world.mood.side, 1.0),
    );
    frame.fill_rectangle(
        Point::new(rect.x, rect.y),
        Size::new(rect.width, (rect.height * 0.015).max(2.0)),
        color(world.mood.facade.mix(Rgb::hex(0xffffff), 0.12), 0.7),
    );
    window_grid(
        frame,
        rect.x,
        rect.y + rect.height * 0.08,
        rect.width - side,
        rect.height * 0.84,
        cols,
        rows,
        seed,
        world,
        0.0,
    );
    if world.mood.glow > 0.4 {
        frame.fill_rectangle(
            Point::new(rect.x + rect.width * 0.04, rect.y + rect.height * 0.02),
            Size::new(rect.width * 0.18, 2.0),
            color(world.neon[(seed as usize) % world.neon.len()], 0.55),
        );
    }
}

fn glow(frame: &mut Frame, rect: Rectangle, rgb: Rgb, strength: f32, bloom: bool) {
    if !bloom || strength <= 0.01 {
        return;
    }
    for ring in [1, 2, 3] {
        let grow = rect.width.min(rect.height) * 0.10 * ring as f32;
        frame.fill(
            &Path::rounded_rectangle(
                Point::new(rect.x - grow, rect.y - grow),
                Size::new(rect.width + grow * 2.0, rect.height + grow * 2.0),
                Radius::from(6.0 + grow * 0.25),
            ),
            color(rgb, 0.026 * strength),
        );
    }
}

fn fit_px(text: &str, font: Font, base: f32, max_width: f32, min_px: f32) -> f32 {
    let mut px = base.max(min_px);
    let width = text_width(text, font, px);
    if width > max_width && width > 0.0 {
        px = (px * max_width / width).max(min_px);
    }
    px
}

fn sign_text(
    frame: &mut Frame,
    scene: &Scene<'_>,
    text: &str,
    center: Point,
    px: f32,
    rgb: Rgb,
    alpha: f32,
    glow_amount: f32,
    font: Font,
) {
    if glow_amount > 0.02 {
        for ring in [1.14_f32, 1.06] {
            frame.fill_text(Text {
                content: text.to_owned(),
                position: center,
                color: color(rgb, 0.10 * glow_amount * alpha),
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
        content: text.to_owned(),
        position: center,
        color: color(rgb, alpha),
        size: px.into(),
        font,
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    let _ = scene;
}

fn vertical_sign(
    frame: &mut Frame,
    scene: &Scene<'_>,
    text: &str,
    x: f32,
    y: f32,
    px: f32,
    rgb: Rgb,
    world: &Looks,
    boxed: bool,
    flicker: bool,
    time: f64,
) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return;
    }
    let height = px * 1.08 * chars.len() as f32 + px * 0.55;
    let width = px * 1.35;
    let alpha: f32 = if flicker {
        let pulse = (time * 11.0 + x as f64 * 0.17).sin() * 0.5 + 0.5;
        if pulse < 0.35 { (0.35 + pulse * 0.6) as f32 } else { 0.94 }
    } else {
        0.95_f32
    };
    if boxed {
        frame.fill_rectangle(
            Point::new(x - width / 2.0, y - px * 0.35),
            Size::new(width, height),
            color(world.bezel, 0.88),
        );
        frame.stroke(
            &Path::rectangle(Point::new(x - width / 2.0, y - px * 0.35), Size::new(width, height)),
            Stroke::default().with_width(1.4).with_color(color(rgb, 0.8 * alpha)),
        );
    }
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    for (index, ch) in chars.iter().enumerate() {
        let cy = y + px * 0.42 + index as f32 * px * 1.08;
        sign_text(frame, scene, &ch.to_string(), Point::new(x, cy), px, rgb, alpha, world.mood.glow, font);
    }
}

fn small_sign(
    frame: &mut Frame,
    scene: &Scene<'_>,
    text: &str,
    rect: Rectangle,
    background: Rgb,
    ink: Rgb,
    px: f32,
    world: &Looks,
    rotation: f32,
) {
    frame.with_save(|frame| {
        let center = Point::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        frame.translate(Vector::new(center.x, center.y));
        frame.rotate(rotation);
        frame.translate(Vector::new(-center.x, -center.y));
        glow(frame, rect, background, world.mood.glow, true);
        frame.fill(&Path::rounded_rectangle(rect.position(), rect.size(), Radius::from(3.0)), color(background, 0.94));
        frame.stroke(
            &Path::rounded_rectangle(rect.position(), rect.size(), Radius::from(3.0)),
            Stroke::default().with_width(1.2).with_color(color(ink.mix(background, 0.4), 0.5)),
        );
        let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
        let fitted = fit_px(text, font, px, rect.width * 0.86, 6.0);
        frame.fill_text(Text {
            content: text.to_owned(),
            position: center,
            color: color(ink, 0.96),
            size: fitted.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    });
}

fn max_screen_line(line: &Line) -> usize {
    line.words.iter().map(|word| word.text.chars().count()).sum::<usize>()
}

fn draw_screen(
    frame: &mut Frame,
    scene: &Scene<'_>,
    line: Option<&Line>,
    rect: Rectangle,
    looks: &Looks,
    tuning: &Tuning,
    time: f64,
    label: &str,
) {
    glow(frame, rect, looks.accent, looks.mood.glow, tuning.bloom);
    frame.fill_rectangle(
        Point::new(rect.x - 3.0, rect.y - 3.0),
        Size::new(rect.width + 6.0, rect.height + 6.0),
        color(looks.bezel, 0.96),
    );
    frame.stroke(
        &Path::rectangle(Point::new(rect.x - 3.0, rect.y - 3.0), Size::new(rect.width + 6.0, rect.height + 6.0)),
        Stroke::default().with_width(1.2).with_color(color(looks.accent.mix(looks.bezel, 0.45), 0.6)),
    );
    frame.fill_rectangle(rect.position(), rect.size(), color(Rgb::hex(0x08101d), 0.97));
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let pad = (rect.height * 0.085).clamp(5.0, 16.0);
    let header_h = (rect.height * 0.13).clamp(7.0, 15.0);
    let inner = Rectangle::new(
        Point::new(rect.x + pad, rect.y + pad),
        Size::new(rect.width - pad * 2.0, rect.height - pad * 2.0),
    );
    let content = Rectangle::new(
        Point::new(inner.x, inner.y + header_h),
        Size::new(inner.width, (inner.height - header_h).max(1.0)),
    );
    if content.height <= 1.0 || content.width <= 1.0 {
        return;
    }
    // Header strip.
    let tiny = (rect.height * 0.075).clamp(6.5, 12.0);
    frame.fill_text(Text {
        content: format!("● {label}"),
        position: Point::new(inner.x + 1.0, inner.y + header_h * 0.45),
        color: color(looks.accent, 0.9),
        size: tiny.into(),
        font,
        align_x: iced::widget::text::Alignment::Left,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    let stamp = format!("{:02}:{:02}", ((time.max(0.0) / 60.0).floor() as i64) % 100, ((time.max(0.0) as i64) % 60));
    frame.fill_text(Text {
        content: stamp,
        position: Point::new(inner.x + inner.width - 1.0, inner.y + header_h * 0.45),
        color: color(looks.screen_dim, 0.95),
        size: tiny.into(),
        font,
        align_x: iced::widget::text::Alignment::Right,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    if let Some(line) = line {
        let words = timed_words(line);
        let mut px = (content.height * 0.40).clamp(8.0, 64.0).min(content.width * 0.14).max(8.0);
        let mut rows = wrap_words(&words, font, px, content.width - 2.0, px * 0.25);
        for _ in 0..10 {
            let widest = rows.iter().map(|row| row.width).fold(0.0_f32, f32::max);
            if rows.len() <= 2 && widest <= content.width - 2.0 {
                break;
            }
            px *= 0.86;
            if px < 7.0 {
                px = 7.0;
                break;
            }
            rows = wrap_words(&words, font, px, content.width - 2.0, px * 0.25);
        }
        let row_height = px * 1.22;
        let total_height = rows.len() as f32 * row_height;
        let mut y = content.y + (content.height - total_height) / 2.0;
        for row in &rows {
            let mut x = content.x + (content.width - row.width) / 2.0;
            for word in &row.words {
                let current = time >= word.start && time < word.end;
                let sung = time >= word.end;
                let rgb = if current {
                    looks.accent
                } else if sung {
                    looks.screen_ink
                } else {
                    looks.screen_dim
                };
                if current && tuning.bloom {
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: Point::new(x + word.width / 2.0, y + row_height * 0.5),
                        color: color(looks.accent, 0.18),
                        size: (px * 1.12).into(),
                        font,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: iced::widget::text::Shaping::Advanced,
                        ..Text::default()
                    });
                }
                frame.fill_text(Text {
                    content: word.text.clone(),
                    position: Point::new(x, y + row_height * 0.5),
                    color: color(
                        rgb,
                        if sung {
                            0.96
                        } else if current {
                            1.0
                        } else {
                            0.72
                        },
                    ),
                    size: px.into(),
                    font,
                    align_x: iced::widget::text::Alignment::Left,
                    align_y: Vertical::Center,
                    shaping: iced::widget::text::Shaping::Advanced,
                    ..Text::default()
                });
                x += word.width + px * 0.25;
            }
            y += row_height;
        }
        let _ = max_screen_line(line);
    } else {
        // Idle screen: the song title, or a music note.
        let title = if scene.title.trim().is_empty() { "♪".to_owned() } else { scene.title.trim().to_owned() };
        let px = fit_px(&title, font, content.height * 0.42, content.width * 0.86, 8.0);
        frame.fill_text(Text {
            content: title,
            position: Point::new(content.x + content.width / 2.0, content.y + content.height * 0.5),
            color: color(looks.accent, 0.9),
            size: px.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
    // LED raster lines.
    let step = (content.height * 0.055).clamp(2.4, 5.0);
    let mut y = content.y;
    while y < content.y + content.height {
        frame.fill_rectangle(Point::new(content.x, y), Size::new(content.width, 1.0), color(Rgb::hex(0x02040a), 0.20));
        y += step;
    }
    let _ = (inner, pop);
}

fn draw_ticker(
    frame: &mut Frame,
    scene: &Scene<'_>,
    text: &str,
    rect: Rectangle,
    looks: &Looks,
    tuning: &Tuning,
    time: f64,
) {
    let font = scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT });
    frame.fill_rectangle(rect.position(), rect.size(), color(looks.bezel, 0.92));
    frame.stroke(
        &Path::rectangle(rect.position(), rect.size()),
        Stroke::default().with_width(1.0).with_color(color(looks.accent.mix(looks.bezel, 0.5), 0.45)),
    );
    let pad = (rect.height * 0.24).clamp(2.0, 6.0);
    let inner = Rectangle::new(
        Point::new(rect.x + pad, rect.y + 1.0),
        Size::new((rect.width - pad * 2.0).max(1.0), (rect.height - 2.0).max(1.0)),
    );
    let px = (rect.height * 0.55).clamp(6.0, 16.0);
    let content = format!("♪  {text}   ·   ♪  {text}   ·   ");
    let width = text_width(&content, font, px).max(1.0);
    let p = if px > 0.0 { px * 0.25 } else { 1.0 };
    let ty = rect.y + rect.height * 0.5;
    let _ = tuning;
    if width <= inner.width {
        frame.fill_text(Text {
            content: text.to_owned(),
            position: Point::new(inner.x + inner.width / 2.0, ty),
            color: color(looks.accent, 0.9),
            size: px.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
        return;
    }
    let speed = 48.0_f32;
    let offset = (time as f32 * speed) % width;
    frame.with_clip(inner, |frame| {
        let mut x = inner.x - offset;
        while x < inner.x + inner.width {
            frame.fill_text(Text {
                content: content.clone(),
                position: Point::new(x, ty),
                color: color(looks.accent, 0.88),
                size: px.into(),
                font,
                align_x: iced::widget::text::Alignment::Left,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
            x += width + p;
        }
    });
}

fn active_and_next<'a>(scene: &'a Scene<'_>) -> (Option<&'a Line>, Option<&'a Line>, Option<&'a Line>, usize) {
    let active_index = scene.lyrics.line_at(scene.time);
    match active_index {
        Some(index) => {
            let current = scene.lyrics.lines.get(index);
            let next = scene.lyrics.lines.get(index + 1);
            (current, next, next, index)
        }
        None => {
            let first = scene.lyrics.lines.first();
            (None, first, first, 0)
        }
    }
}

fn ticker_text<'a>(scene: &'a Scene<'_>, current: Option<&'a Line>, next: Option<&'a Line>) -> String {
    if let Some(next) = next
        && !next.text.trim().is_empty()
    {
        return next.text.clone();
    }
    if let Some(current) = current
        && !current.text.trim().is_empty()
    {
        return format!(
            "{}  ·  {}",
            current.text,
            if scene.artist.trim().is_empty() { scene.title.as_str() } else { scene.artist.as_str() }
        );
    }
    if !scene.title.trim().is_empty() {
        return format!("{}  ·  {}", scene.title, scene.artist);
    }
    "Machi".to_owned()
}

fn reflections(
    frame: &mut Frame,
    size: Size,
    horizon: f32,
    world: &Looks,
    tuning: &Tuning,
    strips: &[(f32, f32, Rgb, f32)],
) {
    if !tuning.reflections || world.mood.wet <= 0.03 {
        return;
    }
    let bottom = size.height;
    let ground = Rectangle::new(Point::new(0.0, horizon), Size::new(size.width, (bottom - horizon).max(1.0)));
    let wet = world.mood.wet;
    frame.with_clip(ground, |frame| {
        for &(x, width, rgb, strength) in strips {
            let alpha = strength * wet;
            if alpha <= 0.01 {
                continue;
            }
            for band in 0..7 {
                let t = band as f32 / 7.0;
                let y = horizon + t * (bottom - horizon);
                let h = (bottom - horizon) * (0.09 + t * 0.05);
                let x_spread = width * (0.10 + t * 0.25);
                frame.fill_rectangle(
                    Point::new(x - x_spread, y),
                    Size::new(width + x_spread * 2.0, h),
                    color(rgb, alpha * (0.22 - t * 0.24).max(0.02)),
                );
            }
            let streak = width * 0.16;
            for slot in 0..3 {
                let sx = x + width * (0.25 + slot as f32 * 0.25);
                let len = (bottom - horizon) * (0.5 + wet * 0.3);
                frame.fill_rectangle(Point::new(sx, horizon), Size::new(streak, len), color(rgb, alpha * 0.07));
            }
        }
        // Puddles and ripples.
        let seed = 0x7711;
        for index in 0..16 {
            let x = hash01(seed, index, 3) * size.width;
            let y = horizon + (bottom - horizon) * (0.20 + hash01(seed, index, 4) * 0.72);
            let w = size.width * (0.025 + hash01(seed, index, 5) * 0.06);
            let h = w * 0.20;
            frame.fill(
                &Path::rounded_rectangle(Point::new(x - w / 2.0, y - h / 2.0), Size::new(w, h), Radius::from(h / 2.0)),
                color(world.mood.sky_bottom.mix(Rgb::hex(0xffffff), 0.25), 0.055 * wet),
            );
        }
    });
}

fn lamp(frame: &mut Frame, x: f32, ground_y: f32, top_y: f32, world: &Looks, bloom: bool, left: bool) {
    let pole = world.mood.wire.mix(world.mood.facade, 0.3);
    frame.fill_rectangle(Point::new(x - 1.5, top_y), Size::new(3.0, ground_y - top_y), color(pole, 0.95));
    let dir = if left { 1.0 } else { -1.0 };
    let head_x = x + dir * 18.0;
    frame.fill_rectangle(Point::new(x.min(head_x), top_y - 3.0), Size::new((head_x - x).abs(), 3.0), color(pole, 0.95));
    let lamp_rgb = world.mood.ambient;
    if bloom && world.mood.glow > 0.2 {
        for ring in (1..=3).rev() {
            frame.fill(
                &Path::circle(Point::new(head_x, top_y + 3.0), 18.0 + ring as f32 * 16.0),
                color(lamp_rgb, 0.028 * world.mood.glow),
            );
        }
    }
    frame.fill(
        &Path::rounded_rectangle(Point::new(head_x - 7.0, top_y - 1.0), Size::new(14.0, 5.0), Radius::from(2.0)),
        color(lamp_rgb, if world.mood.glow > 0.4 { 0.95 } else { 0.55 }),
    );
}

fn wires(frame: &mut Frame, size: Size, horizon: f32, world: &Looks) {
    let stroke = Stroke::default().with_width(1.2).with_color(color(world.mood.wire, 0.78));
    let y = horizon * 0.34;
    for index in 0..3 {
        let sag = 22.0 + index as f32 * 7.0;
        let path = Path::new(|builder| {
            let points = 32;
            for step in 0..=points {
                let t = step as f32 / points as f32;
                let x = -10.0 + (size.width + 20.0) * t;
                let y = y + index as f32 * 9.0 + (t * std::f32::consts::PI).sin() * sag;
                if step == 0 {
                    builder.move_to(Point::new(x, y));
                } else {
                    builder.line_to(Point::new(x, y));
                }
            }
        });
        frame.stroke(&path, stroke);
    }
}

fn store_sign(
    frame: &mut Frame,
    scene: &Scene<'_>,
    rect: Rectangle,
    background: Rgb,
    world: &Looks,
    tuning: &Tuning,
    fallback: &str,
) {
    glow(frame, rect, background, world.mood.glow, tuning.bloom);
    frame.fill_rectangle(rect.position(), rect.size(), color(background, 0.95));
    frame.stroke(
        &Path::rectangle(rect.position(), rect.size()),
        Stroke::default().with_width(1.0).with_color(color(background.mix(Rgb::hex(0xffffff), 0.35), 0.6)),
    );
    let text = if scene.title.trim().is_empty() { fallback } else { scene.title.trim() };
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let px = fit_px(text, font, rect.height * 0.56, rect.width * 0.82, 6.0);
    frame.fill_text(Text {
        content: text.to_owned(),
        position: Point::new(rect.x + rect.width / 2.0, rect.y + rect.height * 0.5),
        color: color(contrast(background), 0.96),
        size: px.into(),
        font,
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
}

fn konbini(frame: &mut Frame, scene: &Scene<'_>, size: Size, world: &Looks, tuning: &Tuning) {
    let (w, h) = (size.width, size.height);
    let horizon = h * 0.63;
    let seed = hash(&format!("{}-konbini", scene.seed));
    skyline(frame, size, horizon, seed, world);
    ground(frame, size, horizon, world, 0.075, tuning.shadows);
    wires(frame, size, horizon, world);
    // Left convenience store block.
    let left = Rectangle::new(Point::new(w * 0.015, h * 0.24), Size::new(w * 0.34, horizon - h * 0.24));
    building(frame, left, seed ^ 0x11, world, 5, 3);
    let glass = Rectangle::new(Point::new(w * 0.04, h * 0.455), Size::new(w * 0.285, horizon - h * 0.47));
    let interior = world.mood.window_lit.mix(Rgb::hex(0xfff3d6), 0.35);
    frame.fill_rectangle(glass.position(), glass.size(), color(interior, 0.92));
    glow(frame, glass, interior, world.mood.glow * 0.7, tuning.bloom);
    for col in 0..5 {
        let x = glass.x + glass.width * (col as f32 + 0.5) / 5.0;
        frame.fill_rectangle(Point::new(x - 1.0, glass.y), Size::new(2.0, glass.height), color(world.mood.side, 0.9));
        for shelf in 0..3 {
            let sy = glass.y + glass.height * (0.25 + shelf as f32 * 0.22);
            frame.fill_rectangle(
                Point::new(x - glass.width * 0.09, sy),
                Size::new(glass.width * 0.09, 2.0),
                color(world.mood.side.mix(interior, 0.4), 0.42),
            );
        }
    }
    frame.stroke(
        &Path::rectangle(glass.position(), glass.size()),
        Stroke::default().with_width(2.0).with_color(color(world.mood.side, 0.9)),
    );
    let door = Rectangle::new(
        Point::new(glass.x + glass.width * 0.76, glass.y + glass.height * 0.25),
        Size::new(glass.width * 0.18, glass.height * 0.75),
    );
    frame.fill_rectangle(door.position(), door.size(), color(world.mood.window_dark.mix(interior, 0.35), 0.92));
    frame.stroke(
        &Path::rectangle(door.position(), door.size()),
        Stroke::default().with_width(1.5).with_color(color(world.mood.side, 0.9)),
    );
    store_sign(
        frame,
        scene,
        Rectangle::new(Point::new(w * 0.04, h * 0.405), Size::new(w * 0.285, h * 0.045)),
        world.neon[1].mix(world.accent, 0.25),
        world,
        tuning,
        "MART 24H",
    );
    // Right building block.
    let right = Rectangle::new(Point::new(w * 0.68, h * 0.28), Size::new(w * 0.32, horizon - h * 0.28));
    building(frame, right, seed ^ 0x22, world, 4, 5);
    // Vending machines on the sidewalk corner.
    for machine in 0..2 {
        let x = w * (0.365 + machine as f32 * 0.075);
        let machine_rect = Rectangle::new(Point::new(x, h * 0.535), Size::new(w * 0.06, h * 0.095));
        frame.fill_rectangle(
            machine_rect.position(),
            machine_rect.size(),
            color(world.neon[(machine + 2) % world.neon.len()].mix(Rgb::hex(0x10131c), 0.45), 0.95),
        );
        frame.fill_rectangle(
            Point::new(machine_rect.x + 4.0, machine_rect.y + 5.0),
            Size::new(machine_rect.width - 8.0, machine_rect.height * 0.55),
            color(world.mood.window_lit, 0.86),
        );
        frame.fill_rectangle(
            Point::new(machine_rect.x + 4.0, machine_rect.y + machine_rect.height - 6.0),
            Size::new(machine_rect.width - 8.0, 3.0),
            color(Rgb::hex(0x05070c), 0.8),
        );
    }
    // Main lyric screen above the right building.
    let screen = Rectangle::new(Point::new(w * 0.615, h * 0.10), Size::new(w * 0.32, h * 0.18));
    frame.stroke(
        &Path::line(Point::new(screen.x + 14.0, screen.y + screen.height), Point::new(screen.x + 14.0, h * 0.30)),
        Stroke::default().with_width(3.0).with_color(color(world.mood.side, 0.9)),
    );
    frame.stroke(
        &Path::line(
            Point::new(screen.x + screen.width - 14.0, screen.y + screen.height),
            Point::new(screen.x + screen.width - 14.0, h * 0.30),
        ),
        Stroke::default().with_width(3.0).with_color(color(world.mood.side, 0.9)),
    );
    let (current, next, _, _) = active_and_next(scene);
    draw_screen(frame, scene, current, screen, world, tuning, scene.time, "KONBINI / ON AIR");
    let ticker = Rectangle::new(Point::new(w * 0.635, h * 0.295), Size::new(w * 0.30, h * 0.034));
    let ticker_string = ticker_text(scene, current, next);
    draw_ticker(frame, scene, &ticker_string, ticker, world, tuning, scene.time);
    // Vertical neon signs on the right building.
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    vertical_sign(frame, scene, "珈琲", w * 0.705, h * 0.32, h * 0.036, world.neon[0], world, true, false, scene.time);
    vertical_sign(frame, scene, "夜", w * 0.925, h * 0.36, h * 0.042, world.neon[2], world, true, true, scene.time);
    small_sign(
        frame,
        scene,
        "OPEN",
        Rectangle::new(Point::new(w * 0.79, h * 0.56), Size::new(w * 0.12, h * 0.035)),
        world.neon[4],
        contrast(world.neon[4]),
        h * 0.022,
        world,
        -0.025,
    );
    // Utility pole and street lamps.
    let pole_x = w * 0.60;
    frame.fill_rectangle(
        Point::new(pole_x - 3.0, h * 0.06),
        Size::new(6.0, horizon - h * 0.06),
        color(world.mood.wire.mix(world.mood.facade, 0.3), 0.95),
    );
    frame.fill_rectangle(Point::new(pole_x - 28.0, h * 0.13), Size::new(56.0, 4.0), color(world.mood.wire, 0.9));
    lamp(frame, w * 0.42, horizon, h * 0.38, world, tuning.bloom, false);
    lamp(frame, w * 0.97, horizon, h * 0.36, world, tuning.bloom, true);
    // Zebra crossing in the foreground.
    for stripe in 0..5 {
        let t = stripe as f32 / 4.0;
        let x = w * (0.36 + t * 0.28);
        let top_y = h * 0.76;
        let bottom_y = h * 0.93;
        let top_w = w * 0.022;
        let bottom_w = w * 0.055;
        let stripe_path = Path::new(|builder| {
            builder.move_to(Point::new(x, top_y));
            builder.line_to(Point::new(x + top_w, top_y));
            builder.line_to(Point::new(x + bottom_w, bottom_y));
            builder.line_to(Point::new(x + bottom_w - top_w * 1.7, bottom_y));
            builder.close();
        });
        frame.fill(&stripe_path, color(Rgb::hex(0xe8edf5), 0.42 * (0.5 + world.mood.glow * 0.5)));
    }
    let reflections_list = [
        (screen.x, screen.width, world.accent, 0.35),
        (glass.x, glass.width, interior, 0.30),
        (w * 0.68, w * 0.045, world.neon[0], 0.35),
        (w * 0.90, w * 0.045, world.neon[2], 0.32),
    ];
    reflections(frame, size, horizon, world, tuning, &reflections_list);
    let _ = font;
}

fn station(frame: &mut Frame, scene: &Scene<'_>, size: Size, world: &Looks, tuning: &Tuning) {
    let (w, h) = (size.width, size.height);
    let horizon = h * 0.65;
    let seed = hash(&format!("{}-station", scene.seed));
    skyline(frame, size, horizon, seed ^ 0x51, world);
    ground(frame, size, horizon, world, 0.06, tuning.shadows);
    wires(frame, size, horizon, world);
    // Back kiosk / service building.
    let back = Rectangle::new(Point::new(w * 0.04, h * 0.36), Size::new(w * 0.44, horizon - h * 0.36));
    building(frame, back, seed ^ 0x31, world, 5, 3);
    let kiosk_glass = Rectangle::new(Point::new(w * 0.07, h * 0.50), Size::new(w * 0.37, horizon - h * 0.51));
    frame.fill_rectangle(
        kiosk_glass.position(),
        kiosk_glass.size(),
        color(world.mood.window_lit.mix(Rgb::hex(0xfff1cf), 0.4), 0.86),
    );
    for col in 0..4 {
        let x = kiosk_glass.x + kiosk_glass.width * col as f32 / 4.0;
        frame.fill_rectangle(
            Point::new(x, kiosk_glass.y),
            Size::new(2.0, kiosk_glass.height),
            color(world.mood.side, 0.85),
        );
    }
    store_sign(
        frame,
        scene,
        Rectangle::new(Point::new(w * 0.07, h * 0.415), Size::new(w * 0.37, h * 0.055)),
        world.accent.mix(world.neon[2], 0.35),
        world,
        tuning,
        "STATION",
    );
    // Canopy over the pumps.
    let canopy_y = h * 0.385;
    let canopy = Rectangle::new(Point::new(w * 0.13, canopy_y), Size::new(w * 0.63, h * 0.05));
    frame.fill_rectangle(
        canopy.position(),
        canopy.size(),
        color(world.mood.facade.mix(Rgb::hex(0xffffff), 0.12), 0.98),
    );
    frame.fill_rectangle(
        Point::new(canopy.x, canopy.y + canopy.height),
        Size::new(canopy.width, 4.0),
        color(world.mood.side, 0.95),
    );
    frame.stroke(
        &Path::rectangle(canopy.position(), canopy.size()),
        Stroke::default().with_width(1.0).with_color(color(world.neon[2], 0.55)),
    );
    for pillar in [0.18_f32, 0.70] {
        let px = w * pillar;
        frame.fill_rectangle(
            Point::new(px - 4.0, canopy.y + canopy.height),
            Size::new(8.0, horizon - canopy.y - canopy.height),
            color(world.mood.facade.mix(world.mood.side, 0.35), 0.98),
        );
        frame.fill_rectangle(Point::new(px - 6.0, horizon - 7.0), Size::new(12.0, 7.0), color(world.mood.side, 0.95));
    }
    // Canopy fascia sign.
    let fascia = Rectangle::new(Point::new(w * 0.15, canopy_y + h * 0.012), Size::new(w * 0.27, h * 0.028));
    frame.fill_rectangle(fascia.position(), fascia.size(), color(world.neon[2].mix(world.bezel, 0.25), 0.94));
    let brand = if scene.title.trim().is_empty() { "SELF SERVICE".to_owned() } else { scene.title.trim().to_owned() };
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let brand_px = fit_px(&brand, font, fascia.height * 0.68, fascia.width * 0.86, 6.0);
    frame.fill_text(Text {
        content: brand,
        position: Point::new(fascia.x + fascia.width / 2.0, fascia.y + fascia.height / 2.0),
        color: color(contrast(world.neon[2].mix(world.bezel, 0.25)), 0.96),
        size: brand_px.into(),
        font,
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    // Pumps under the canopy.
    for pump in [0.24_f32, 0.45] {
        let px = w * pump;
        let pump_rect = Rectangle::new(Point::new(px - w * 0.028, h * 0.52), Size::new(w * 0.056, h * 0.105));
        frame.fill_rectangle(
            pump_rect.position(),
            pump_rect.size(),
            color(world.mood.facade.mix(world.neon[1], 0.18), 0.98),
        );
        frame.fill_rectangle(
            Point::new(pump_rect.x + 4.0, pump_rect.y + 6.0),
            Size::new(pump_rect.width - 8.0, pump_rect.height * 0.36),
            color(world.neon[1], 0.85),
        );
        frame.fill_rectangle(
            Point::new(pump_rect.x + 4.0, pump_rect.y + pump_rect.height - 12.0),
            Size::new(pump_rect.width - 8.0, 4.0),
            color(world.mood.side, 0.9),
        );
        frame.fill_rectangle(
            Point::new(pump_rect.x + pump_rect.width * 0.4, pump_rect.y - 4.0),
            Size::new(3.0, 4.0),
            color(world.mood.wire, 0.9),
        );
    }
    // Big roadside screen on a pylon at the right.
    let screen = Rectangle::new(Point::new(w * 0.64, h * 0.11), Size::new(w * 0.32, h * 0.18));
    frame.fill_rectangle(
        Point::new(screen.x + screen.width / 2.0 - 6.0, screen.y + screen.height),
        Size::new(12.0, horizon - screen.y - screen.height),
        color(world.mood.facade.mix(world.mood.side, 0.4), 0.97),
    );
    frame.stroke(
        &Path::rectangle(
            Point::new(screen.x - 2.0, screen.y - 2.0),
            Size::new(screen.width + 4.0, screen.height + 4.0),
        ),
        Stroke::default().with_width(1.5).with_color(color(world.neon[0], 0.55)),
    );
    let (current, next, _, _) = active_and_next(scene);
    draw_screen(frame, scene, current, screen, world, tuning, scene.time, "ROADSIDE / LIVE");
    let ticker = Rectangle::new(Point::new(w * 0.645, h * 0.298), Size::new(w * 0.31, h * 0.032));
    draw_ticker(frame, scene, &ticker_text(scene, current, next), ticker, world, tuning, scene.time);
    // Motel / price pylon on the left.
    let sign_box = Rectangle::new(Point::new(w * 0.03, h * 0.18), Size::new(w * 0.085, h * 0.11));
    vertical_sign(
        frame,
        scene,
        "営業中",
        w * 0.072,
        h * 0.205,
        h * 0.034,
        world.neon[3],
        world,
        true,
        false,
        scene.time,
    );
    frame.fill_rectangle(
        Point::new(w * 0.072 - 3.0, h * 0.29),
        Size::new(6.0, horizon - h * 0.29),
        color(world.mood.wire, 0.9),
    );
    let _ = sign_box;
    small_sign(
        frame,
        scene,
        "GAS",
        Rectangle::new(Point::new(w * 0.045, h * 0.53), Size::new(w * 0.10, h * 0.038)),
        world.neon[2],
        contrast(world.neon[2]),
        h * 0.025,
        world,
        0.0,
    );
    // Parked cars in the foreground.
    if tuning.ambient_actors {
        car(frame, w * 0.62, h * 0.675, w * 0.17, h * 0.065, world, world.neon[3]);
        car(frame, w * 0.82, h * 0.71, w * 0.12, h * 0.05, world, world.neon[1]);
    }
    lamp(frame, w * 0.57, horizon, h * 0.34, world, tuning.bloom, true);
    lamp(frame, w * 0.975, horizon, h * 0.32, world, tuning.bloom, true);
    // Road lane paint.
    for dash in 0..4 {
        let y = h * (0.70 + dash as f32 * 0.065);
        let width = w * (0.05 + dash as f32 * 0.02);
        frame.fill_rectangle(Point::new(w * 0.34, y), Size::new(width, 4.0), color(Rgb::hex(0xe8edf5), 0.32));
    }
    let reflections_list = [
        (screen.x, screen.width, world.accent, 0.4),
        (kiosk_glass.x, kiosk_glass.width, world.mood.window_lit, 0.28),
        (w * 0.65, w * 0.10, world.neon[0], 0.30),
    ];
    reflections(frame, size, horizon, world, tuning, &reflections_list);
}

fn car(frame: &mut Frame, x: f32, y: f32, w: f32, h: f32, world: &Looks, paint: Rgb) {
    let body = paint.mix(world.mood.side, 0.35);
    frame.fill(
        &Path::rounded_rectangle(Point::new(x, y + h * 0.34), Size::new(w, h * 0.54), Radius::from(h * 0.22)),
        color(body, 0.96),
    );
    frame.fill(
        &Path::rounded_rectangle(Point::new(x + w * 0.20, y), Size::new(w * 0.58, h * 0.52), Radius::from(h * 0.24)),
        color(body.mix(Rgb::hex(0xffffff), 0.12), 0.96),
    );
    frame.fill(
        &Path::rounded_rectangle(
            Point::new(x + w * 0.25, y + h * 0.08),
            Size::new(w * 0.48, h * 0.30),
            Radius::from(h * 0.14),
        ),
        color(world.mood.window_dark.mix(world.mood.window_lit, 0.25), 0.9),
    );
    for wheel in [0.20_f32, 0.78] {
        let cx = x + w * wheel;
        let cy = y + h * 0.86;
        frame.fill(&Path::circle(Point::new(cx, cy), h * 0.19), color(Rgb::hex(0x080a10), 0.98));
        frame.fill(
            &Path::circle(Point::new(cx, cy), h * 0.09),
            color(world.mood.side.mix(Rgb::hex(0xffffff), 0.2), 0.8),
        );
    }
    let head = world.mood.ambient;
    frame.fill(
        &Path::rounded_rectangle(
            Point::new(x + w * 0.015, y + h * 0.46),
            Size::new(w * 0.08, h * 0.11),
            Radius::from(2.0),
        ),
        color(head, 0.9),
    );
    frame.fill(
        &Path::rounded_rectangle(
            Point::new(x + w * 0.91, y + h * 0.46),
            Size::new(w * 0.075, h * 0.11),
            Radius::from(2.0),
        ),
        color(Rgb::hex(0xff5a5a), 0.85),
    );
    if world.mood.glow > 0.4 {
        frame
            .fill(&Path::circle(Point::new(x + w * 0.02, y + h * 0.52), h * 0.22), color(head, 0.08 * world.mood.glow));
    }
}

fn kowloon(frame: &mut Frame, scene: &Scene<'_>, size: Size, world: &Looks, tuning: &Tuning) {
    let (w, h) = (size.width, size.height);
    let horizon = h * 0.66;
    let seed = hash(&format!("{}-kowloon", scene.seed));
    skyline(frame, size, horizon, seed ^ 0x71, world);
    // Center alley glow.
    for ring in (1..=3).rev() {
        frame.fill(
            &Path::circle(Point::new(w * 0.5, horizon - h * 0.02), w * 0.035 * ring as f32),
            color(world.neon[2].mix(world.mood.ambient, 0.5), 0.025 * world.mood.glow),
        );
    }
    ground(frame, size, horizon, world, 0.045, tuning.shadows);
    // Dense left tenements.
    building(
        frame,
        Rectangle::new(Point::new(-w * 0.01, -h * 0.02), Size::new(w * 0.24, horizon + h * 0.02)),
        seed ^ 0x81,
        world,
        5,
        15,
    );
    building(
        frame,
        Rectangle::new(Point::new(w * 0.22, h * 0.18), Size::new(w * 0.13, horizon - h * 0.18)),
        seed ^ 0x82,
        world,
        3,
        11,
    );
    // Right tenements.
    building(
        frame,
        Rectangle::new(Point::new(w * 0.76, -h * 0.05), Size::new(w * 0.25, horizon + h * 0.05)),
        seed ^ 0x83,
        world,
        5,
        16,
    );
    building(
        frame,
        Rectangle::new(Point::new(w * 0.65, h * 0.20), Size::new(w * 0.12, horizon - h * 0.20)),
        seed ^ 0x84,
        world,
        3,
        10,
    );
    // Bar storefront at the left foot.
    let bar = Rectangle::new(Point::new(w * 0.02, h * 0.50), Size::new(w * 0.20, horizon - h * 0.50));
    frame.fill_rectangle(bar.position(), bar.size(), color(world.mood.side.mix(world.mood.facade, 0.45), 0.96));
    frame.fill_rectangle(
        Point::new(bar.x + w * 0.025, bar.y + h * 0.045),
        Size::new(bar.width - w * 0.05, bar.height - h * 0.06),
        color(world.mood.window_lit.mix(world.neon[0], 0.28), 0.82),
    );
    for col in 0..3 {
        let x = bar.x + bar.width * (col as f32 + 1.0) / 4.0;
        frame.fill_rectangle(
            Point::new(x - 1.5, bar.y + h * 0.045),
            Size::new(3.0, bar.height - h * 0.06),
            color(world.mood.side, 0.9),
        );
    }
    small_sign(
        frame,
        scene,
        "酒場",
        Rectangle::new(Point::new(w * 0.065, h * 0.455), Size::new(w * 0.085, h * 0.045)),
        world.neon[0],
        contrast(world.neon[0]),
        h * 0.032,
        world,
        -0.02,
    );
    // Right side shop.
    frame.fill_rectangle(
        Point::new(w * 0.82, h * 0.56),
        Size::new(w * 0.15, horizon - h * 0.56),
        color(world.mood.window_lit.mix(world.neon[2], 0.3), 0.72),
    );
    small_sign(
        frame,
        scene,
        "麻雀",
        Rectangle::new(Point::new(w * 0.845, h * 0.505), Size::new(w * 0.09, h * 0.045)),
        world.neon[3],
        contrast(world.neon[3]),
        h * 0.03,
        world,
        0.018,
    );
    // Main screen bridging the alley.
    let screen = Rectangle::new(Point::new(w * 0.335, h * 0.10), Size::new(w * 0.33, h * 0.175));
    frame.fill_rectangle(
        Point::new(screen.x - 10.0, screen.y + screen.height * 0.35),
        Size::new(10.0, 4.0),
        color(world.mood.side, 0.9),
    );
    frame.fill_rectangle(
        Point::new(screen.x + screen.width, screen.y + screen.height * 0.35),
        Size::new(10.0, 4.0),
        color(world.mood.side, 0.9),
    );
    let (current, next, _, _) = active_and_next(scene);
    draw_screen(frame, scene, current, screen, world, tuning, scene.time, "KOWLOON / ON AIR");
    let ticker = Rectangle::new(Point::new(w * 0.355, h * 0.285), Size::new(w * 0.29, h * 0.032));
    draw_ticker(frame, scene, &ticker_text(scene, current, next), ticker, world, tuning, scene.time);
    // Neon signs and lanterns.
    vertical_sign(frame, scene, "不夜", w * 0.08, h * 0.21, h * 0.048, world.neon[0], world, true, true, scene.time);
    vertical_sign(frame, scene, "雨夜", w * 0.205, h * 0.285, h * 0.040, world.neon[1], world, true, false, scene.time);
    vertical_sign(frame, scene, "城寨", w * 0.92, h * 0.22, h * 0.048, world.neon[2], world, true, false, scene.time);
    vertical_sign(frame, scene, "夢", w * 0.80, h * 0.30, h * 0.045, world.neon[3], world, true, true, scene.time);
    small_sign(
        frame,
        scene,
        "BAR",
        Rectangle::new(Point::new(w * 0.70, h * 0.47), Size::new(w * 0.085, h * 0.035)),
        world.neon[0],
        contrast(world.neon[0]),
        h * 0.023,
        world,
        -0.03,
    );
    small_sign(
        frame,
        scene,
        "夜市",
        Rectangle::new(Point::new(w * 0.25, h * 0.455), Size::new(w * 0.095, h * 0.035)),
        world.neon[1],
        contrast(world.neon[1]),
        h * 0.022,
        world,
        0.025,
    );
    // Hanging lanterns across the alley.
    for index in 0..5 {
        let x = w * (0.32 + index as f32 * 0.09);
        let sway = (scene.time * 0.8 + index as f64 * 0.6).sin() as f32 * 3.0;
        let y = h * (0.36 + (index as f32 * 0.03).sin() * 0.02);
        let center = Point::new(x + sway, y);
        let rgb = if index % 2 == 0 { Rgb::hex(0xff6b5e) } else { world.neon[2] };
        frame.stroke(
            &Path::line(Point::new(x, h * 0.30), center),
            Stroke::default().with_width(1.0).with_color(color(world.mood.wire, 0.8)),
        );
        if tuning.bloom {
            frame.fill(&Path::circle(center, h * 0.045), color(rgb, 0.06 * world.mood.glow));
        }
        frame.fill(
            &Path::rounded_rectangle(
                Point::new(center.x - h * 0.017, center.y - h * 0.022),
                Size::new(h * 0.034, h * 0.05),
                Radius::from(h * 0.016),
            ),
            color(rgb, 0.92),
        );
        frame.fill_rectangle(
            Point::new(center.x - h * 0.012, center.y - h * 0.02),
            Size::new(h * 0.024, 3.0),
            color(Rgb::hex(0xfff0c0), 0.7),
        );
    }
    // Wires and foreground poles.
    wires(frame, size, horizon, world);
    frame.fill_rectangle(
        Point::new(w * 0.30 - 2.0, h * 0.28),
        Size::new(4.0, horizon - h * 0.28),
        color(world.mood.wire.mix(world.mood.facade, 0.25), 0.9),
    );
    frame.fill_rectangle(
        Point::new(w * 0.70 - 2.0, h * 0.31),
        Size::new(4.0, horizon - h * 0.31),
        color(world.mood.wire.mix(world.mood.facade, 0.25), 0.9),
    );
    // Wet alley with narrow foam boxes and a drain.
    for box_index in 0..4 {
        let x = w * (0.26 + box_index as f32 * 0.115);
        let y = h * (0.73 + (box_index % 2) as f32 * 0.025);
        frame.fill_rectangle(
            Point::new(x, y),
            Size::new(w * 0.045, h * 0.03),
            color(world.mood.facade.mix(world.neon[box_index % 2], 0.15), 0.85),
        );
        frame.fill_rectangle(
            Point::new(x, y),
            Size::new(w * 0.045, 2.0),
            color(world.neon[(box_index + 1) % world.neon.len()], 0.55),
        );
    }
    let reflections_list = [
        (screen.x, screen.width, world.accent, 0.42),
        (w * 0.03, w * 0.17, world.neon[0], 0.36),
        (w * 0.06, w * 0.04, world.neon[0], 0.35),
        (w * 0.19, w * 0.035, world.neon[1], 0.30),
        (w * 0.67, w * 0.05, world.neon[2], 0.30),
        (w * 0.78, w * 0.04, world.neon[3], 0.30),
    ];
    reflections(frame, size, horizon, world, tuning, &reflections_list);
}

fn weather(frame: &mut Frame, scene: &Scene<'_>, size: Size, world: &Looks, tuning: &Tuning) {
    let (w, h) = (size.width, size.height);
    let seed = mix(hash(scene.seed), 0x77aa);
    match tuning.weather {
        1 => {
            let count = 130;
            let time = scene.time as f32;
            for index in 0..count {
                let x = hash01(seed, index, 1) * (w + 80.0) - 40.0;
                let base_y = hash01(seed, index, 2) * (h + 40.0);
                let speed = 240.0 + hash01(seed, index, 3) * 220.0;
                let y = (base_y + time * speed).rem_euclid(h + 40.0) - 20.0;
                let slant = 6.0 + hash01(seed, index, 4) * 5.0;
                let alpha = 0.16 + hash01(seed, index, 5) * 0.22;
                frame.stroke(
                    &Path::line(Point::new(x, y), Point::new(x - slant, y + 16.0)),
                    Stroke::default().with_width(1.0).with_color(color(Rgb::hex(0xc8dcf4), alpha)),
                );
            }
            // Splash rings near the ground.
            for index in 0..18 {
                let x = hash01(seed, index, 7) * w;
                let y = h * (0.64 + hash01(seed, index, 8) * 0.34);
                let phase = ((scene.time * 1.3 + hash01(seed, index, 9) as f64 * 3.0) % 1.0) as f32;
                let radius = 2.0 + phase * 9.0;
                frame.stroke(
                    &Path::circle(Point::new(x, y), radius),
                    Stroke::default().with_width(1.0).with_color(color(Rgb::hex(0xc8dcf4), (1.0 - phase) * 0.25)),
                );
            }
        }
        2 => {
            let time = scene.time as f32;
            for band in 0..5 {
                let y = h * (0.40 + band as f32 * 0.09);
                let offset = (time * (7.0 + band as f32 * 2.0)).sin() * w * 0.04;
                frame.fill_rectangle(
                    Point::new(offset - w * 0.05, y),
                    Size::new(w * 1.1, h * 0.075),
                    color(world.mood.fog, 0.055),
                );
            }
            frame.fill_rectangle(Point::new(0.0, h * 0.52), Size::new(w, h * 0.22), color(world.mood.fog, 0.12));
        }
        3 => {
            let time = scene.time as f32;
            for index in 0..95 {
                let base_x = hash01(seed, index, 11) * w;
                let x = base_x + (time * 0.6 + index as f32).sin() * 16.0;
                let speed = 28.0 + hash01(seed, index, 12) * 46.0;
                let y = (hash01(seed, index, 13) * h + time * speed).rem_euclid(h + 10.0) - 5.0;
                let radius = 1.0 + hash01(seed, index, 14) * 2.0;
                frame.fill(&Path::circle(Point::new(x, y), radius), color(Rgb::hex(0xf2f7ff), 0.46 + radius * 0.12));
            }
        }
        _ => {}
    }
}

fn overlay(scene: &Scene<'_>, frame: &mut Frame, size: Size, world: &Looks, tuning: &Tuning) {
    let inset = (size.width.min(size.height) * 0.028).clamp(10.0, 28.0);
    let arm = size.width.min(size.height) * 0.028;
    let stroke = Stroke::default().with_width(1.0).with_color(color(Rgb::hex(0xf2f6ff), 0.32));
    for (x, y, sx, sy) in [
        (inset, inset, 1.0, 1.0),
        (size.width - inset, inset, -1.0, 1.0),
        (inset, size.height - inset, 1.0, -1.0),
        (size.width - inset, size.height - inset, -1.0, -1.0),
    ] {
        frame.stroke(&Path::line(Point::new(x, y), Point::new(x + arm * sx, y)), stroke);
        frame.stroke(&Path::line(Point::new(x, y), Point::new(x, y + arm * sy)), stroke);
    }
    let names = ["KONBINI", "STATION", "KOWLOON"];
    let times = ["DAY", "DUSK", "NIGHT"];
    let weather = ["CLEAR", "RAIN", "FOG", "SNOW"];
    let label = format!(
        "町景 / MACHI  ·  {}  ·  {}  ·  {}",
        names.get(tuning.scene).copied().unwrap_or("MACHI"),
        times.get(tuning.time).copied().unwrap_or("NIGHT"),
        weather.get(tuning.weather).copied().unwrap_or("CLEAR")
    );
    let font = scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT });
    frame.fill_text(Text {
        content: label,
        position: Point::new(inset + 10.0, inset + 12.0),
        color: color(Rgb::hex(0xf2f6ff), 0.62),
        size: (size.height * 0.0125).clamp(9.0, 14.0).into(),
        font,
        align_x: iced::widget::text::Alignment::Left,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    let _ = world;
}

#[cfg(test)]
mod tests {
    use super::*;
    use folia_core::Lyrics;

    fn theme() -> &'static Theme {
        static THEME: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
        THEME.get_or_init(|| Theme::MIDNIGHT)
    }

    fn scene_for<'a>(lyrics: &'a Lyrics, audio: &'a folia_core::AudioFrame, seed: &'a str) -> Scene<'a> {
        Scene {
            render_quality: folia_core::LyricRenderQuality::default(),
            static_mode: false,
            typography: crate::Typography::default(),
            style: crate::Style::Machi,
            lyrics,
            time: 12.0,
            theme: theme(),
            daylight: false,
            smart_beat: folia_core::SmartBeat::default(),
            paused: false,
            font_scale: 1.0,
            seed,
            stage: None,
            tuning: Values::default(),
            backdrop: true,
            title: "町".to_owned(),
            artist: "歌手".to_owned(),
            album: String::new(),
            portrait: None,
            preview: false,
            audio,
        }
    }

    #[test]
    fn auto_choices_are_stable_and_within_range() {
        let lyrics = Lyrics::default();
        let audio = folia_core::AudioFrame::default();
        let scene = scene_for(&lyrics, &audio, "machi-test");
        let first = Tuning::read(&scene, &scene.tuning);
        let second = Tuning::read(&scene, &scene.tuning);
        assert_eq!(first.scene, second.scene);
        assert_eq!(first.time, second.time);
        assert_eq!(first.weather, second.weather);
        assert!(first.scene < 3);
        assert!(first.time < 3);
        assert!(first.weather < 4);
    }

    #[test]
    fn explicit_choices_override_auto() {
        let lyrics = Lyrics::default();
        let audio = folia_core::AudioFrame::default();
        let mut scene = scene_for(&lyrics, &audio, "machi-test");
        let mut values = Values::default();
        let manifest = manifest();
        values.set_choice(manifest, "scene", "kowloon");
        values.set_choice(manifest, "timeOfDay", "dusk");
        values.set_choice(manifest, "weather", "snow");
        scene.tuning = values;
        let tuning = Tuning::read(&scene, &scene.tuning);
        assert_eq!(tuning.scene, 2);
        assert_eq!(tuning.time, 1);
        assert_eq!(tuning.weather, 3);
    }

    #[test]
    fn every_time_and_weather_has_a_valid_palette() {
        for time in 0..3 {
            for weather in 0..4 {
                let looks = looks(theme(), time, weather);
                for rgb in [
                    looks.mood.sky_top,
                    looks.mood.sky_bottom,
                    looks.mood.facade,
                    looks.mood.road,
                    looks.mood.window_lit,
                    looks.screen_ink,
                    looks.screen_dim,
                    looks.bezel,
                ] {
                    assert!(lum(rgb).is_finite());
                }
                assert!(looks.mood.lit_ratio >= 0.0 && looks.mood.lit_ratio <= 1.0);
            }
        }
    }

    #[test]
    fn screen_text_fitting_never_returns_zero_size() {
        let font = iced::Font::DEFAULT;
        let px = fit_px("a very long lyric line that must fit a small storefront sign", font, 30.0, 120.0, 6.0);
        assert!((6.0..=30.0).contains(&px));
    }
}
