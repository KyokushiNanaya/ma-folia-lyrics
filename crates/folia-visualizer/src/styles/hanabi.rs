// Hanabi (花火): a Japanese lyric-PV shot list. Words sit on bright colour blocks, fireworks
// open across the rising sky, and MG stickers, collage tape and a frame surround the line.

use std::rc::Rc;

use folia_core::{Line, Rgb, Theme};
use iced::alignment::Vertical;
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Path, Stroke, Text};
use iced::{Font, Point, Size, Vector};

use crate::seed::{Rng, hash01};
use crate::styles::program::{CachedProgram, SegmentKind};
use crate::styles::support::{pop, timed_words, wrap_words};
use crate::tuning::{Choice, Group, Item, Manifest, Values};
use crate::{LayoutCache, Scene, color};

const COLOR_MODES: [Choice; 3] = [
    Choice { value: "theme", label_key: "options.hanabiColorModeTheme", requires: None },
    Choice { value: "vivid", label_key: "options.hanabiColorModeVivid", requires: None },
    Choice { value: "mixed", label_key: "options.hanabiColorModeMixed", requires: None },
];
const ITEMS: [Item; 13] = [
    Item::Select {
        key: "colorMode",
        label_key: "options.hanabiColorMode",
        hint_key: None,
        options: &COLOR_MODES,
        default: "mixed",
    },
    Item::Slider {
        key: "sparkAmount",
        label_key: "options.hanabiSparkAmount",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "ornamentAmount",
        label_key: "options.hanabiOrnamentAmount",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "textMotion",
        label_key: "options.hanabiTextMotion",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "blockOpacity",
        label_key: "options.hanabiBlockOpacity",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 1.0,
    },
    Item::Slider {
        key: "riseSpeed",
        label_key: "options.hanabiRiseSpeed",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "spin",
        label_key: "options.hanabiSpin",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "ambient",
        label_key: "options.hanabiAmbient",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "glow",
        label_key: "options.hanabiGlow",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "sky",
        label_key: "options.hanabiSky",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.85,
    },
    Item::Slider {
        key: "collage",
        label_key: "options.hanabiCollage",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Switch { key: "launches", label_key: "options.hanabiLaunches", hint_key: None, default: true },
    Item::Switch { key: "overlayFrame", label_key: "options.hanabiOverlayFrame", hint_key: None, default: true },
];
const GROUPS: [Group; 1] =
    [Group { id: "vis-hanabi", title_key: "options.hanabiSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("hanabi_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    color_mode: &'static str,
    sparks: f32,
    ornaments: f32,
    motion: f32,
    block_opacity: f32,
    rise: f32,
    spin: f32,
    ambient: f32,
    glow: f32,
    sky: f32,
    collage: f32,
    launches: bool,
    overlay_frame: bool,
}

impl Tuning {
    fn read(values: &Values) -> Self {
        let manifest = manifest();
        Self {
            color_mode: match values.choice(manifest, "colorMode") {
                "theme" => "theme",
                "vivid" => "vivid",
                _ => "mixed",
            },
            sparks: values.number(manifest, "sparkAmount"),
            ornaments: values.number(manifest, "ornamentAmount"),
            motion: values.number(manifest, "textMotion"),
            block_opacity: values.number(manifest, "blockOpacity"),
            rise: values.number(manifest, "riseSpeed"),
            spin: values.number(manifest, "spin"),
            ambient: values.number(manifest, "ambient"),
            glow: values.number(manifest, "glow"),
            sky: values.number(manifest, "sky"),
            collage: values.number(manifest, "collage"),
            launches: values.flag(manifest, "launches"),
            overlay_frame: values.flag(manifest, "overlayFrame"),
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    sky_top: Rgb,
    sky_bottom: Rgb,
    blocks: [Rgb; 4],
    sparks: [Rgb; 5],
    paper: Rgb,
    accent: Rgb,
}

const CANDY: [Rgb; 5] =
    [Rgb::hex(0xff5d8f), Rgb::hex(0x5ad1e6), Rgb::hex(0xffd166), Rgb::hex(0xb388ff), Rgb::hex(0xff8a5c)];

fn palette(theme: &Theme, mode: &str) -> Palette {
    let paper = theme.background;
    let dark = luminance(paper) < 0.45;
    let mix_amount = match mode {
        "theme" => 0.92,
        "vivid" => 0.15,
        _ => 0.48,
    };
    let tint = |base: Rgb| base.mix(theme.accent, mix_amount);
    let blocks = [tint(CANDY[0]).mix(theme.accent, 0.16), tint(CANDY[2]), tint(CANDY[1]), tint(CANDY[3])];
    let sparks = [tint(CANDY[0]), tint(CANDY[1]), tint(CANDY[2]), tint(CANDY[3]), tint(CANDY[4])];
    Palette {
        sky_top: if dark { paper.mix(Rgb::hex(0x0b1024), 0.62) } else { paper.mix(Rgb::hex(0xffe2d1), 0.38) },
        sky_bottom: if dark { paper.mix(theme.accent, 0.14) } else { paper.mix(Rgb::hex(0xffd6c7), 0.52) },
        blocks,
        sparks,
        paper,
        accent: theme.accent,
    }
}

fn luminance(rgb: Rgb) -> f32 {
    (0.2126 * f32::from(rgb.r) + 0.7152 * f32::from(rgb.g) + 0.0722 * f32::from(rgb.b)) / 255.0
}

fn contrast(rgb: Rgb) -> Rgb {
    if luminance(rgb) > 0.52 { Rgb::hex(0x1b1422) } else { Rgb::hex(0xfffaf3) }
}

pub struct BlockWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub x: f32,
    pub width: f32,
    pub row: usize,
}

pub struct HanabiLayout {
    pub words: Vec<BlockWord>,
    pub rows: usize,
    pub max_width: f32,
    pub px: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub gap: f32,
    pub row_height: f32,
    pub align: u8,
    pub total_height: f32,
}

pub fn draw(
    scene: &Scene<'_>,
    program: &mut CachedProgram,
    layouts: &mut LayoutCache<HanabiLayout>,
    frame: &mut Frame,
    size: Size,
) {
    let tuning = Tuning::read(&scene.tuning);
    let palette = palette(scene.theme, tuning.color_mode);
    let program = program.get(scene.lyrics, scene.seed);
    let (segment_index, segment) = match program.segment_at(scene.time) {
        Some((index, segment)) => (index, segment.clone()),
        None => {
            background(scene, &palette, tuning, frame, size, 0.0, 0.0);
            return;
        }
    };
    let duration = (segment.end - segment.start).max(0.1);
    let progress = ((scene.time - segment.start) / duration).clamp(0.0, 1.0) as f32;
    let rise = (segment_index as f32 * 0.38 + progress * 0.16) * size.height * tuning.rise;
    let spin = ((segment_index as f32 * 0.19) + progress * 0.06) * tuning.spin;
    background(scene, &palette, tuning, frame, size, rise, spin);
    fireworks(
        scene,
        program,
        segment_index,
        section_index(program, &segment),
        &palette,
        tuning,
        frame,
        size,
        rise,
        spin,
    );

    let active = scene.lyrics.line_at(scene.time);
    let mut drew_line = false;
    if let Some(index) = active
        && let Some(line) = scene.lyrics.lines.get(index)
        && scene.time <= line.end.max(line.start + 0.25) + 0.5
    {
        let layout = layouts.get_or_insert(line, size, scene.font_scale, scene.layout_key(), || {
            Rc::new(build_layout(line, index, scene, size, tuning))
        });
        draw_line(scene, line, index, &layout, &palette, tuning, frame, size);
        drew_line = true;
    }
    if !drew_line {
        title_card(scene, &palette, tuning, frame, size, segment.kind);
    }
    if tuning.collage > 0.05 {
        collage(scene, &palette, tuning, frame, size, segment_index, progress);
    }
    if tuning.overlay_frame {
        frame_marks(scene, &palette, frame, size, segment_index);
    }
}

fn section_index(_program: &crate::styles::program::SongProgram, _segment: &crate::styles::program::Segment) -> usize {
    0
}

fn background(
    scene: &Scene<'_>,
    palette: &Palette,
    tuning: Tuning,
    frame: &mut Frame,
    size: Size,
    rise: f32,
    spin: f32,
) {
    let bands = 20;
    for band in 0..bands {
        let t = band as f32 / (bands - 1) as f32;
        let rgb = palette.sky_top.mix(palette.sky_bottom, t);
        let y0 = size.height * band as f32 / bands as f32;
        let h = size.height / bands as f32 + 1.0;
        frame.fill_rectangle(Point::new(0.0, y0), Size::new(size.width, h), color(rgb, 0.55 + 0.35 * tuning.sky));
    }
    let center = Point::new(size.width / 2.0, size.height / 2.0);
    if tuning.glow > 0.05 {
        for ring in (1..=4).rev() {
            let radius = size.width.min(size.height) * (0.18 + ring as f32 * 0.13);
            frame.fill(
                &Path::circle(center, radius),
                color(palette.sky_bottom.mix(palette.sparks[0], 0.42), 0.008 * ring as f32 * tuning.glow),
            );
        }
    }
    let seed = crate::seed::hash(scene.seed);
    let count = (60.0 * tuning.ambient.max(0.15)) as usize;
    for index in 0..count {
        let base_x = hash01(seed, index as u32, 0x51a7) * size.width;
        let base_y = hash01(seed, index as u32, 0x91b3) * (size.height * 0.78);
        let y = (base_y - rise * (0.15 + (index % 3) as f32 * 0.12)).rem_euclid(size.height);
        let angle = spin * (0.5 + (index % 5) as f32 * 0.12);
        let point = rotate(Point::new(base_x, y), center, angle);
        let twinkle = ((scene.time * (0.7 + index as f64 * 0.03) + index as f64 * 1.9).sin() * 0.5 + 0.5) as f32;
        let radius = if index % 11 == 0 { 1.8 } else { 1.0 + (index % 3) as f32 * 0.25 };
        frame.fill(&Path::circle(point, radius), color(palette.paper, 0.16 + twinkle * 0.48));
        if index % 13 == 0 {
            let rgb = palette.sparks[index % palette.sparks.len()];
            frame.fill(&Path::circle(point, radius * 0.7), color(rgb, 0.55 + twinkle * 0.35));
        }
    }
}

struct Burst {
    at: f64,
    center: Point,
    radius: f32,
    seed: u32,
    color: usize,
    split: bool,
}

fn fireworks(
    scene: &Scene<'_>,
    program: &crate::styles::program::SongProgram,
    segment_index: usize,
    _section: usize,
    palette: &Palette,
    tuning: Tuning,
    frame: &mut Frame,
    size: Size,
    _rise: f32,
    spin: f32,
) {
    let world_center = Point::new(size.width / 2.0, size.height / 2.0);
    let mut bursts: Vec<Burst> = Vec::new();
    for index in segment_index.saturating_sub(1)..=segment_index {
        let Some(segment) = program.segments.get(index) else { continue };
        let seed = program.scene_seed(index, 0x2001);
        let mut rng = Rng::from_number(seed);
        // A main opening burst right after the scene starts.
        bursts.push(Burst {
            at: segment.start + 0.12,
            center: Point::new(
                size.width * (0.25 + rng.next_f32() * 0.5),
                size.height * (0.16 + rng.next_f32() * 0.22),
            ),
            radius: size.height * (0.16 + rng.next_f32() * 0.10),
            seed,
            color: rng.index(palette.sparks.len()),
            split: rng.next_f32() > 0.55,
        });
        // One smaller burst opens with each lyric line.
        if segment.is_lyric() {
            for line in segment.first_line..(segment.first_line + segment.line_count).min(scene.lyrics.lines.len()) {
                if let Some(lyric) = scene.lyrics.lines.get(line) {
                    let line_seed = crate::seed::mix(seed, line as u32 + 17);
                    let mut line_rng = Rng::from_number(line_seed);
                    bursts.push(Burst {
                        at: lyric.start + 0.02,
                        center: Point::new(
                            size.width * (0.16 + line_rng.next_f32() * 0.68),
                            size.height * (0.12 + line_rng.next_f32() * 0.30),
                        ),
                        radius: size.height * (0.085 + line_rng.next_f32() * 0.055),
                        seed: line_seed,
                        color: line_rng.index(palette.sparks.len()),
                        split: false,
                    });
                }
            }
        }
        // Ambient bursts fill long stretches.
        let ambient_count = (4.0 * tuning.ambient).round() as usize;
        for slot in 0..ambient_count {
            let at = segment.start + 0.55 * (slot as f64 + 1.0);
            if at >= segment.end {
                break;
            }
            let ambient_seed = crate::seed::mix(seed, slot as u32 + 101);
            let mut ambient_rng = Rng::from_number(ambient_seed);
            bursts.push(Burst {
                at,
                center: Point::new(
                    size.width * (0.12 + ambient_rng.next_f32() * 0.76),
                    size.height * (0.11 + ambient_rng.next_f32() * 0.32),
                ),
                radius: size.height * (0.065 + ambient_rng.next_f32() * 0.045),
                seed: ambient_seed,
                color: ambient_rng.index(palette.sparks.len()),
                split: false,
            });
        }
    }
    for burst in bursts {
        let age = scene.time - burst.at;
        let life = 1.55;
        if tuning.launches && (-0.42..0.0).contains(&age) {
            let launch = ((age + 0.42) / 0.42).clamp(0.0, 1.0) as f32;
            let start = Point::new(burst.center.x + 14.0, size.height + 8.0);
            let curve = 1.0 - (1.0 - launch).powi(2);
            let head =
                Point::new(start.x + (burst.center.x - start.x) * curve, start.y + (burst.center.y - start.y) * curve);
            let color_rgb = palette.sparks[burst.color % palette.sparks.len()];
            frame
                .stroke(&Path::line(start, head), Stroke::default().with_width(1.6).with_color(color(color_rgb, 0.65)));
            frame.fill(&Path::circle(head, 2.0), color(palette.paper, 0.9));
        }
        if age < 0.0 || age > life {
            continue;
        }
        let t = (age / life) as f32;
        let ease = 1.0_f32 - (1.0_f32 - t.min(1.0)).powi(3);
        let radius = burst.radius * ease;
        let gravity = size.height * 0.035 * t * t;
        let center = rotate(Point::new(burst.center.x, burst.center.y + gravity), world_center, spin);
        let count = ((28.0 * tuning.sparks.max(0.2)) as usize).clamp(8, 90);
        let base_color = palette.sparks[burst.color % palette.sparks.len()];
        let secondary = palette.sparks[(burst.color + 2) % palette.sparks.len()];
        draw_ring(scene, frame, center, radius, burst.seed, count, base_color, t, life as f32, tuning, spin);
        if burst.split {
            let split_t = ((age - 0.22) / (life - 0.22)).max(0.0) as f32;
            if age > 0.22 && split_t < 1.0 {
                let inner_radius = radius * 0.62;
                draw_ring(
                    scene,
                    frame,
                    center,
                    inner_radius,
                    burst.seed ^ 0x77aa,
                    count / 2,
                    secondary,
                    split_t,
                    (life - 0.22) as f32,
                    tuning,
                    spin,
                );
            }
        }
        if age < 0.5 && tuning.glow > 0.05 {
            let flash = (1.0 - age / 0.5) as f32;
            frame.fill(
                &Path::circle(center, burst.radius * 0.16 * flash),
                color(palette.paper, 0.22 * flash * tuning.glow),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ring(
    _scene: &Scene<'_>,
    frame: &mut Frame,
    center: Point,
    radius: f32,
    seed: u32,
    count: usize,
    base: Rgb,
    t: f32,
    _life: f32,
    tuning: Tuning,
    spin: f32,
) {
    let fade = (1.0 - t).powf(1.45);
    if fade <= 0.01 {
        return;
    }
    let orbit = spin * 0.8;
    for index in 0..count {
        let angle = hash01(seed, index as u32, 0x1f3d) * std::f32::consts::TAU + spin * 0.15;
        let speed = 0.62 + hash01(seed, index as u32, 0x3aa1) * 0.4;
        let distance = radius * speed;
        let tail = (radius * 0.10 * fade).max(1.0);
        let direction = Vector::new(angle.cos(), angle.sin());
        let head = Point::new(
            center.x + direction.x * (distance + tail),
            center.y + direction.y * (distance + tail) + radius * 0.12 * t * t,
        );
        let tail_point =
            Point::new(center.x + direction.x * distance, center.y + direction.y * distance + radius * 0.12 * t * t);
        let head = rotate(head, center, orbit);
        let tail_point = rotate(tail_point, center, orbit);
        let color_rgb = if index % 4 == 0 { base.mix(Rgb::hex(0xffffff), 0.35) } else { base };
        let alpha = (0.35 + 0.65 * fade) * 0.94;
        if tuning.glow > 0.05 {
            frame.stroke(
                &Path::line(center, head),
                Stroke::default().with_width(3.6).with_color(color(color_rgb, alpha * 0.08 * tuning.glow)),
            );
        }
        frame.stroke(
            &Path::line(tail_point, head),
            Stroke::default().with_width(1.8).with_color(color(color_rgb, alpha)),
        );
        frame.fill(&Path::circle(head, 1.5 + (1.0 - t) * 1.2), color(color_rgb.mix(Rgb::hex(0xffffff), 0.25), alpha));
    }
}

fn rotate(point: Point, center: Point, angle: f32) -> Point {
    if angle.abs() < 0.0001 {
        return point;
    }
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    let (sin, cos) = angle.sin_cos();
    Point::new(center.x + dx * cos - dy * sin, center.y + dx * sin + dy * cos)
}

fn build_layout(line: &Line, index: usize, scene: &Scene<'_>, size: Size, tuning: Tuning) -> HanabiLayout {
    let words = timed_words(line);
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let max_width = size.width * 0.74;
    let mut px = (size.height * 0.105).clamp(30.0, 142.0) * scene.font_scale.clamp(0.55, 2.2);
    let seed = crate::seed::mix(crate::seed::hash(scene.seed), index as u32 + 11);
    let align = (seed % 4) as u8;
    let mut result: Option<HanabiLayout> = None;
    for _ in 0..8 {
        let pad_x = px * 0.16;
        let pad_y = px * 0.075;
        let gap = px * 0.11;
        let row_height = px * 1.04 + pad_y * 2.0 + px * 0.18;
        let wrapped = wrap_words(&words, font, px, max_width - pad_x * 2.0, gap + pad_x * 2.0);
        if wrapped.len() <= 3 || px <= 15.0 {
            let rows = wrapped.len().max(1);
            let mut placed = Vec::new();
            for (cursor_row, row) in wrapped.iter().enumerate() {
                let mut x = 0.0;
                for word in &row.words {
                    let width = word.width + pad_x * 2.0;
                    placed.push(BlockWord {
                        text: word.text.clone(),
                        start: word.start,
                        end: word.end,
                        x,
                        width,
                        row: cursor_row,
                    });
                    x += width + gap;
                }
            }
            let max_row_width = placed.iter().map(|word| word.x + word.width).fold(0.0_f32, f32::max);
            let total_height = rows as f32 * row_height;
            result = Some(HanabiLayout {
                words: placed,
                rows,
                max_width: max_row_width,
                px,
                pad_x,
                pad_y,
                gap,
                row_height,
                align,
                total_height,
            });
            let _ = tuning;
            break;
        }
        px *= 0.88;
    }
    result.unwrap_or(HanabiLayout {
        words: Vec::new(),
        rows: 0,
        max_width: 0.0,
        px,
        pad_x: 0.0,
        pad_y: 0.0,
        gap: 0.0,
        row_height: 0.0,
        align,
        total_height: 0.0,
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_line(
    scene: &Scene<'_>,
    line: &Line,
    index: usize,
    layout: &HanabiLayout,
    palette: &Palette,
    tuning: Tuning,
    frame: &mut Frame,
    size: Size,
) {
    if layout.words.is_empty() {
        return;
    }
    let next_start = scene.lyrics.lines.get(index + 1).map(|next| next.start).unwrap_or(f64::INFINITY);
    let end = line.end.min(next_start).max(line.start + 0.4);
    let exit = ((scene.time - end) / 0.38).clamp(0.0, 1.0) as f32;
    let enter_at = line.start - 0.28;
    let top = size.height * 0.43 - layout.total_height / 2.0;
    let left_margin = (size.width - layout.max_width) / 2.0;
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let seed = crate::seed::mix(crate::seed::hash(scene.seed), index as u32 + 11);
    let tilt = if index % 2 == 0 { -0.018 } else { 0.016 };

    for (word_index, word) in layout.words.iter().enumerate() {
        let local_enter = enter_at + word_index as f64 * 0.045 * f64::from(tuning.motion);
        let appear = pop(((scene.time - local_enter) / 0.34).clamp(0.0, 1.0)) as f32;
        if appear <= 0.01 {
            continue;
        }
        let row_offset = match layout.align {
            0..=2 => 0.0,
            _ => {
                if word.row % 2 == 0 {
                    0.0
                } else {
                    layout.px * 0.32
                }
            }
        };
        let row_shift = match layout.align {
            1 => -layout.max_width * 0.16,
            _ => 0.0,
        };
        let row_width = layout
            .words
            .iter()
            .filter(|other| other.row == word.row)
            .map(|other| other.x + other.width)
            .fold(0.0_f32, f32::max);
        let row_left = if layout.align == 1 {
            left_margin + row_shift
        } else if layout.align == 2 {
            left_margin + layout.max_width - row_width
        } else {
            left_margin + (layout.max_width - row_width) / 2.0 + row_offset
        };
        let x = row_left + word.x;
        let y = top + word.row as f32 * layout.row_height + (1.0 - appear) * layout.px * 0.7;
        let center = Point::new(x + word.width / 2.0, y + layout.row_height / 2.0);
        let block = palette.blocks[(word_index + index + (seed as usize)) % palette.blocks.len()];
        let text_rgb = contrast(block);
        let sung = scene.time >= word.start && scene.time < word.end;
        let pulse = if sung {
            let progress = ((scene.time - word.start) / (word.end - word.start).max(0.08)).clamp(0.0, 1.0) as f32;
            1.0 + 0.045 * (progress * std::f32::consts::PI).sin() * tuning.motion
        } else {
            1.0
        };
        let scale = appear * pulse;
        let alpha = (1.0 - exit).max(0.0);
        if alpha <= 0.003 {
            continue;
        }
        let y_offset = -exit * layout.px * 0.75;
        frame.with_save(|frame| {
            frame.translate(Vector::new(center.x, center.y + y_offset));
            frame.rotate(tilt * (word.row as f32 - layout.rows as f32 / 2.0));
            frame.scale(scale);
            frame.translate(Vector::new(-center.x, -center.y));
            let rect_size = Size::new(word.width, layout.px + layout.pad_y * 2.0);
            let rect = iced::Rectangle::new(
                Point::new(center.x - word.width / 2.0, center.y - rect_size.height / 2.0),
                rect_size,
            );
            let radius = Radius::from((layout.px * 0.14).min(rect_size.height / 2.0));
            if sung {
                let halo = Path::rounded_rectangle(
                    Point::new(rect.x - 6.0, rect.y - 6.0),
                    Size::new(rect.width + 12.0, rect.height + 12.0),
                    Radius::from(radius.top_left + 6.0),
                );
                frame.fill(&halo, color(block, 0.17 * tuning.glow.max(0.2) * alpha));
            }
            let shadow = Path::rounded_rectangle(Point::new(rect.x + 4.0, rect.y + 5.0), rect.size(), radius);
            frame.fill(&shadow, color(block.mix(Rgb::hex(0x0d0715), 0.55), 0.75 * alpha * tuning.block_opacity));
            let block_path = Path::rounded_rectangle(rect.position(), rect.size(), radius);
            frame.fill(&block_path, color(block, alpha * tuning.block_opacity));
            if word_index % 3 == 0 {
                let stripe = Path::rounded_rectangle(
                    Point::new(rect.x + 4.0, rect.y + 4.0),
                    Size::new(rect.width - 8.0, rect.height * 0.26),
                    Radius::from(2.0),
                );
                frame.fill(&stripe, color(Rgb::hex(0xffffff), 0.16 * alpha * tuning.block_opacity));
            }
            frame.fill_text(Text {
                content: word.text.clone(),
                position: center,
                color: color(text_rgb, alpha),
                size: layout.px.into(),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
            if sung {
                let star = star_path(Point::new(rect.x + rect.width - 2.0, rect.y + 2.0), layout.px * 0.14);
                frame.fill(&star, color(palette.paper, 0.95 * alpha));
            }
        });
    }
    ornaments(scene, layout, palette, tuning, frame, size, index, seed, top, exit);
}

#[allow(clippy::too_many_arguments)]
fn ornaments(
    scene: &Scene<'_>,
    layout: &HanabiLayout,
    palette: &Palette,
    tuning: Tuning,
    frame: &mut Frame,
    size: Size,
    line_index: usize,
    seed: u32,
    top: f32,
    exit: f32,
) {
    if tuning.ornaments <= 0.05 {
        return;
    }
    let fade = (1.0 - exit).max(0.0);
    let progress = ((scene.time - (scene.lyrics.lines.get(line_index).map_or(0.0, |line| line.start))) / 3.0)
        .clamp(0.0, 1.0) as f32;
    let count = ((7.0 * tuning.ornaments).round() as usize).min(18);
    let center_x = size.width / 2.0;
    let box_top = top - layout.px * 0.5;
    let box_bottom = top + layout.total_height + layout.px * 0.4;
    for slot in 0..count {
        let u = hash01(seed, slot as u32, 0x44c1);
        let v = hash01(seed, slot as u32, 0x78a5);
        let left_side = v > 0.5;
        let x = if left_side {
            center_x - layout.max_width / 2.0 - layout.px * (0.25 + u * 0.55)
        } else {
            center_x + layout.max_width / 2.0 + layout.px * (0.25 + u * 0.55)
        };
        let x = x.clamp(16.0, size.width - 16.0);
        let y = box_top + (box_bottom - box_top) * u;
        let color_rgb = palette.sparks[(slot + line_index) % palette.sparks.len()];
        let appear = pop(((scene.time
            - (scene.lyrics.lines.get(line_index).map_or(0.0, |line| line.start) + 0.10 + slot as f64 * 0.025))
            / 0.3)
            .clamp(0.0, 1.0)) as f32;
        if appear <= 0.02 {
            continue;
        }
        match slot % 4 {
            0 => {
                let r = layout.px * (0.11 + u * 0.10) * appear;
                frame.fill(&star_path(Point::new(x, y), r), color(color_rgb, 0.9 * fade));
            }
            1 => {
                let r = layout.px * 0.06 * appear;
                frame.stroke(
                    &Path::circle(Point::new(x, y), r * 1.6),
                    Stroke::default().with_width(1.4).with_color(color(color_rgb, 0.62 * fade)),
                );
                frame.fill(&Path::circle(Point::new(x, y), r * 0.5), color(color_rgb, 0.9 * fade));
            }
            2 => {
                let arm = layout.px * 0.16 * appear;
                frame.stroke(
                    &Path::line(Point::new(x - arm, y - arm), Point::new(x + arm, y + arm)),
                    Stroke::default().with_width(2.0).with_color(color(color_rgb, 0.75 * fade)),
                );
            }
            _ => {
                let w = layout.px * 0.18 * appear;
                let rect = Path::rounded_rectangle(
                    Point::new(x - w / 2.0, y - w / 4.0),
                    Size::new(w, w / 2.0),
                    Radius::from(1.5),
                );
                frame.fill(&rect, color(color_rgb, 0.8 * fade));
            }
        }
    }
    if progress > 0.01 {
        let line = layout.px * 0.25 * progress;
        frame.stroke(
            &Path::line(
                Point::new(center_x - layout.max_width / 2.0, box_bottom + layout.px * 0.12),
                Point::new(center_x - layout.max_width / 2.0 + line, box_bottom + layout.px * 0.12),
            ),
            Stroke::default().with_width(2.0).with_color(color(palette.accent, 0.75 * fade * tuning.glow.min(1.0))),
        );
    }
}

fn star_path(center: Point, radius: f32) -> Path {
    Path::new(|builder| {
        for point in 0..8 {
            let angle = point as f32 * std::f32::consts::FRAC_PI_4;
            let r = if point % 2 == 0 { radius } else { radius * 0.28 };
            let x = center.x + angle.cos() * r;
            let y = center.y + angle.sin() * r;
            if point == 0 {
                builder.move_to(Point::new(x, y));
            } else {
                builder.line_to(Point::new(x, y));
            }
        }
        builder.close();
    })
}

fn title_card(scene: &Scene<'_>, palette: &Palette, tuning: Tuning, frame: &mut Frame, size: Size, kind: SegmentKind) {
    let title = if scene.title.trim().is_empty() { "♪" } else { scene.title.trim() };
    let artist = scene.artist.trim();
    let px = (size.height * 0.09).clamp(28.0, 132.0) * scene.font_scale.clamp(0.55, 2.2);
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let center = Point::new(size.width / 2.0, size.height * 0.43);
    let appear = pop(((scene.time % 8.0) / 0.6).clamp(0.0, 1.0)) as f32;
    let block = palette.blocks[(kind.id() as usize) % palette.blocks.len()];
    let text_width = crate::styles::support::text_width(title, font, px);
    let rect = iced::Rectangle::new(
        Point::new(center.x - text_width / 2.0 - px * 0.25, center.y - px * 0.65),
        Size::new(text_width + px * 0.5, px * 1.3),
    );
    frame.with_save(|frame| {
        frame.translate(Vector::new(center.x, center.y));
        frame.scale(appear.max(0.01));
        frame.translate(Vector::new(-center.x, -center.y));
        frame.fill(
            &Path::rounded_rectangle(Point::new(rect.x + 5.0, rect.y + 6.0), rect.size(), Radius::from(px * 0.16)),
            color(block.mix(Rgb::hex(0x100919), 0.55), 0.7 * tuning.block_opacity),
        );
        frame.fill(
            &Path::rounded_rectangle(rect.position(), rect.size(), Radius::from(px * 0.16)),
            color(block, tuning.block_opacity),
        );
        frame.fill_text(Text {
            content: title.to_owned(),
            position: center,
            color: color(contrast(block), 0.98),
            size: px.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    });
    if !artist.is_empty() {
        frame.fill_text(Text {
            content: artist.to_owned(),
            position: Point::new(center.x, rect.y + rect.height + px * 0.48),
            color: color(palette.paper, 0.78),
            size: (px * 0.24).into(),
            font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
}

fn collage(
    scene: &Scene<'_>,
    palette: &Palette,
    tuning: Tuning,
    frame: &mut Frame,
    size: Size,
    segment_index: usize,
    progress: f32,
) {
    let strength = tuning.collage.min(2.0);
    let corners = [(0.055, 0.15, 0x31a1), (0.945, 0.17, 0x57b3), (0.06, 0.84, 0x71c7), (0.94, 0.82, 0x9fd1)];
    for (slot, (ux, uy, salt)) in corners.into_iter().enumerate() {
        if (slot as f32) > 2.0 * strength {
            continue;
        }
        let x = size.width * ux;
        let y = size.height * uy;
        let seed = crate::seed::mix(crate::seed::hash(scene.seed), salt ^ segment_index as u32);
        let rgb = palette.sparks[(slot + (seed as usize % 3)) % palette.sparks.len()];
        let bob = ((scene.time * 0.7 + slot as f64 * 1.3).sin() * 6.0) as f32;
        let scale = 0.78 + 0.22 * pop(progress as f64) as f32;
        match slot {
            0 => {
                // A sticker badge with a star.
                let radius = size.height * 0.032 * scale;
                frame.fill(&Path::circle(Point::new(x, y + bob), radius), color(rgb, 0.92));
                frame.stroke(
                    &Path::circle(Point::new(x, y + bob), radius + 3.0),
                    Stroke::default().with_width(1.2).with_color(color(palette.paper, 0.65)),
                );
                frame.fill(&star_path(Point::new(x, y + bob), radius * 0.55), color(contrast(rgb), 0.95));
            }
            1 => {
                // Two tilted tape strips.
                for strip in 0..2 {
                    frame.with_save(|frame| {
                        frame.translate(Vector::new(x, y + bob));
                        frame.rotate(if strip == 0 { -0.18 } else { 0.14 });
                        let w = size.width * 0.11 * scale;
                        let h = size.height * 0.016 * scale;
                        frame.fill(
                            &Path::rectangle(Point::new(-w / 2.0, -h / 2.0 + strip as f32 * h * 1.4), Size::new(w, h)),
                            color(rgb, 0.7),
                        );
                        for stripe in 0..4 {
                            let sx = -w / 2.0 + w * (stripe as f32 + 0.5) / 4.0;
                            frame.fill(
                                &Path::rectangle(
                                    Point::new(sx - 1.5, -h / 2.0 + strip as f32 * h * 1.4),
                                    Size::new(3.0, h),
                                ),
                                color(palette.paper, 0.22),
                            );
                        }
                    });
                }
            }
            2 => {
                // A little ticket with a note glyph.
                let w = size.width * 0.085 * scale;
                let h = size.height * 0.035 * scale;
                let rect = Path::rounded_rectangle(
                    Point::new(x - w / 2.0, y - h / 2.0 + bob),
                    Size::new(w, h),
                    Radius::from(4.0),
                );
                frame.fill(&rect, color(rgb, 0.86));
                frame.fill_text(Text {
                    content: "♪".to_owned(),
                    position: Point::new(x, y + bob),
                    color: color(contrast(rgb), 0.95),
                    size: (h * 0.72).into(),
                    font: scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT }),
                    align_x: iced::widget::text::Alignment::Center,
                    align_y: Vertical::Center,
                    shaping: iced::widget::text::Shaping::Advanced,
                    ..Text::default()
                });
            }
            _ => {
                // A dotted row and a plus.
                for dot in 0..4 {
                    let px = x - size.width * 0.05 + dot as f32 * size.width * 0.022;
                    frame.fill(&Path::circle(Point::new(px, y + bob), 3.0 * scale), color(rgb, 0.75));
                }
                let r = size.height * 0.018 * scale;
                frame.stroke(
                    &Path::line(Point::new(x - r, y - r + bob), Point::new(x + r, y + r + bob)),
                    Stroke::default().with_width(2.0).with_color(color(rgb, 0.8)),
                );
                frame.stroke(
                    &Path::line(Point::new(x - r, y + r + bob), Point::new(x + r, y - r + bob)),
                    Stroke::default().with_width(2.0).with_color(color(rgb, 0.8)),
                );
            }
        }
    }
}

fn frame_marks(scene: &Scene<'_>, palette: &Palette, frame: &mut Frame, size: Size, segment_index: usize) {
    let ink = color(palette.paper, 0.45);
    let stroke = Stroke::default().with_width(1.2).with_color(ink);
    let inset = (size.width.min(size.height) * 0.032).clamp(12.0, 34.0);
    let arm = size.width.min(size.height) * 0.035;
    for (x, y, sx, sy) in [
        (inset, inset, 1.0, 1.0),
        (size.width - inset, inset, -1.0, 1.0),
        (inset, size.height - inset, 1.0, -1.0),
        (size.width - inset, size.height - inset, -1.0, -1.0),
    ] {
        let corner = Point::new(x, y);
        frame.stroke(&Path::line(corner, Point::new(x + arm * sx, y)), stroke);
        frame.stroke(&Path::line(corner, Point::new(x, y + arm * sy)), stroke);
    }
    frame.fill_text(Text {
        content: format!("花火 / HANABI {:02}", (segment_index % 100) + 1),
        position: Point::new(inset + 10.0, inset + 13.0),
        color: color(palette.paper, 0.48),
        size: (size.height * 0.012).clamp(10.0, 15.0).into(),
        font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Left,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::styles::program::SongProgram;
    use folia_core::Lyrics;

    fn theme() -> &'static Theme {
        static THEME: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
        THEME.get_or_init(|| Theme::MIDNIGHT)
    }

    fn scene<'a>(lyrics: &'a Lyrics, audio: &'a folia_core::AudioFrame) -> Scene<'a> {
        Scene {
            render_quality: folia_core::LyricRenderQuality::default(),
            static_mode: false,
            typography: crate::Typography::default(),
            style: crate::Style::Hanabi,
            lyrics,
            time: 2.2,
            theme: theme(),
            daylight: false,
            smart_beat: folia_core::SmartBeat::default(),
            paused: false,
            font_scale: 1.0,
            seed: "hanabi-test",
            stage: None,
            tuning: Values::default(),
            backdrop: true,
            title: "花火".to_owned(),
            artist: "singer".to_owned(),
            album: String::new(),
            portrait: None,
            preview: false,
            audio,
        }
    }

    #[test]
    fn block_text_contrast_stays_readable() {
        assert!(luminance(contrast(Rgb::hex(0xffd166))) < 0.3);
        assert!(luminance(contrast(Rgb::hex(0x1b1422))) > 0.7);
    }

    #[test]
    fn long_lines_shrink_to_at_most_three_rows() {
        let lyrics = Lyrics::default();
        let audio = folia_core::AudioFrame::default();
        let scene = scene(&lyrics, &audio);
        let line = Line {
            text: "one two three four five six seven eight nine ten eleven twelve thirteen fourteen".to_owned(),
            start: 1.0,
            end: 4.0,
            ..Line::default()
        };
        let layout = build_layout(&line, 0, &scene, Size::new(1280.0, 720.0), Tuning::read(&scene.tuning));
        assert!(layout.rows <= 3);
        assert!(!layout.words.is_empty());
        assert!(layout.px >= 14.0);
    }

    #[test]
    fn program_is_stable_for_the_same_song() {
        let lyrics = Lyrics {
            lines: vec![
                Line { text: "one".to_owned(), start: 1.0, end: 2.0, ..Line::default() },
                Line { text: "two".to_owned(), start: 3.0, end: 4.0, ..Line::default() },
            ],
            ..Lyrics::default()
        };
        let first = SongProgram::build(&lyrics, "seed", 6.0);
        let second = SongProgram::build(&lyrics, "seed", 6.0);
        assert_eq!(first.end, second.end);
        assert_eq!(first.segments.len(), second.segments.len());
    }
}
