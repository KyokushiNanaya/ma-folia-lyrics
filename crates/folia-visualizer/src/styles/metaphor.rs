// Metaphor (隐喻): a flat ink field of glyphs, metaball-like dark masses, halftone and paper grain.
// Shots cut hard on the sung words; diagrams and marginalia are drawn procedurally around the line.

use std::rc::Rc;

use folia_core::{Line, Rgb, Theme};
use iced::alignment::Vertical;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Path, Stroke, Text};
use iced::{Font, Point, Size, Vector};

use crate::seed::{Rng, hash01};
use crate::styles::program::{CachedProgram, SegmentKind};
use crate::styles::support::{pop, text_width, timed_words};
use crate::tuning::{Group, Item, Manifest, Values};
use crate::{LayoutCache, Scene, color};

const ITEMS: [Item; 10] = [
    Item::Slider {
        key: "cutPace",
        label_key: "options.metaphorCutPace",
        hint_key: None,
        min: 0.4,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "cameraMotion",
        label_key: "options.metaphorCameraMotion",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "flow",
        label_key: "options.metaphorFlow",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "blobs",
        label_key: "options.metaphorBlobs",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "halftone",
        label_key: "options.metaphorHalftone",
        hint_key: None,
        min: 0.5,
        max: 2.5,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "grain",
        label_key: "options.metaphorGrain",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Switch { key: "negative", label_key: "options.metaphorNegative", hint_key: None, default: true },
    Item::Switch { key: "flip", label_key: "options.metaphorFlip", hint_key: None, default: false },
    Item::Switch { key: "keywordColors", label_key: "options.metaphorKeywordColors", hint_key: None, default: false },
    Item::Switch { key: "transitions", label_key: "options.metaphorTransitions", hint_key: None, default: true },
];
const GROUPS: [Group; 1] =
    [Group { id: "vis-metaphor", title_key: "options.metaphorSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("metaphor_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    cut_pace: f32,
    camera: f32,
    flow: f32,
    blobs: f32,
    halftone: f32,
    grain: f32,
    negative: bool,
    flip: bool,
    keyword_colors: bool,
    transitions: bool,
}

impl Tuning {
    fn read(values: &Values) -> Self {
        let manifest = manifest();
        Self {
            cut_pace: values.number(manifest, "cutPace"),
            camera: values.number(manifest, "cameraMotion"),
            flow: values.number(manifest, "flow"),
            blobs: values.number(manifest, "blobs"),
            halftone: values.number(manifest, "halftone"),
            grain: values.number(manifest, "grain"),
            negative: values.flag(manifest, "negative"),
            flip: values.flag(manifest, "flip"),
            keyword_colors: values.flag(manifest, "keywordColors"),
            transitions: values.flag(manifest, "transitions"),
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    paper: Rgb,
    ink: Rgb,
    accent: Rgb,
    swap: bool,
}

fn luminance(rgb: Rgb) -> f32 {
    (0.2126 * f32::from(rgb.r) + 0.7152 * f32::from(rgb.g) + 0.0722 * f32::from(rgb.b)) / 255.0
}

fn palette(theme: &Theme, shot_id: u32, tuning: &Tuning) -> Palette {
    let swap = tuning.flip ^ (tuning.negative && shot_id % 3 == 0);
    let paper = if swap { theme.primary } else { theme.background };
    let ink = if swap { theme.background } else { theme.primary };
    let accent =
        if theme.accent == ink || theme.accent == paper { theme.secondary.mix(ink, 0.45) } else { theme.accent };
    Palette { paper, ink, accent, swap }
}

pub struct MorphWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub x: f32,
    pub width: f32,
    pub px: f32,
}

#[derive(Default)]
pub struct MorphRow {
    pub words: Vec<MorphWord>,
    pub width: f32,
    pub height: f32,
}

pub struct MorphLayout {
    pub rows: Vec<MorphRow>,
    pub width: f32,
    pub height: f32,
}

pub fn draw(
    scene: &Scene<'_>,
    program: &mut CachedProgram,
    layouts: &mut LayoutCache<MorphLayout>,
    frame: &mut Frame,
    size: Size,
) {
    let tuning = Tuning::read(&scene.tuning);
    let program = program.get(scene.lyrics, scene.seed);
    let Some((segment_index, segment)) = program.segment_at(scene.time) else {
        return;
    };
    let segment = segment.clone();
    let active = program.active_line(&segment, scene.time, scene.lyrics);
    let active_index =
        active.or_else(|| scene.lyrics.line_at(scene.time).filter(|_| !segment.is_lyric())).filter(|index| {
            scene.lyrics.lines.get(*index).is_some_and(|line| line.start <= scene.time && scene.time <= line.end + 0.6)
        });
    let line_for_shot = active_index.unwrap_or(segment_index);
    let line_start =
        active_index.and_then(|index| scene.lyrics.lines.get(index)).map_or(segment.start, |line| line.start);
    let cut_period = f64::from((2.1 / tuning.cut_pace.clamp(0.4, 2.0)).max(0.55));
    let shot_local = (((scene.time - line_start).max(0.0)) / cut_period).floor() as u32;
    let shot_id = (line_for_shot as u32).wrapping_mul(53).wrapping_add(shot_local).wrapping_add(program.seed & 0xffff);
    let palette = palette(scene.theme, shot_id, &tuning);
    let flow_time = scene.time as f32 * 0.35;

    // Paper first: this style owns its full sheet.
    frame.fill_rectangle(Point::ORIGIN, size, color(palette.paper, 1.0));
    let mut rng = Rng::from_number(crate::seed::mix(shot_id, 0x6d3a_91c7));
    let layout_region = rng.index(4);
    let camera_angle = ((rng.next_f32() - 0.5) * 0.045 * tuning.camera).clamp(-0.09, 0.09);
    let camera_zoom = 1.0 + (rng.next_f32() - 0.5) * 0.02 * tuning.camera;
    let camera_offset = Vector::new(
        (rng.next_f32() - 0.5) * size.width * 0.035 * tuning.camera,
        (rng.next_f32() - 0.5) * size.height * 0.035 * tuning.camera,
    );
    let center = Point::new(size.width / 2.0, size.height / 2.0);

    // Diagrams live in the margins and never move with the text block.
    frame.with_save(|frame| {
        frame.translate(Vector::new(center.x, center.y));
        frame.rotate(camera_angle);
        frame.scale(camera_zoom);
        frame.translate(Vector::new(-center.x + camera_offset.x, -center.y + camera_offset.y));
        draw_diagrams(frame, scene, &palette, size, shot_id, flow_time, &tuning);
        draw_blobs(frame, scene, &palette, size, shot_id, flow_time, &tuning);
        draw_halftone(frame, &palette, size, shot_id, &tuning);
    });

    let mut drew_line = false;
    if let Some(index) = active_index
        && let Some(line) = scene.lyrics.lines.get(index)
        && line.start <= scene.time
    {
        let layout = layouts.get_or_insert(line, size, scene.font_scale, scene.layout_key(), || {
            Rc::new(build_layout(line, index, scene, size))
        });
        if !layout.rows.is_empty() {
            draw_line(scene, line, index, &layout, &palette, &tuning, frame, size, shot_id, layout_region, flow_time);
            drew_line = true;
        }
    }
    if !drew_line {
        draw_title(frame, scene, &palette, &tuning, size, shot_id, segment.kind, &segment, flow_time);
    }

    // Film grain and a vignette-like ink pooling at the edges.
    draw_grain(scene, &palette, &tuning, frame, size);
    if tuning.transitions && scene.time - line_start < 0.30 && scene.time >= line_start && line_start > 0.2 && drew_line
    {
        let t = ((scene.time - line_start) / 0.30).clamp(0.0, 1.0) as f32;
        let mut wash_rng = Rng::from_number(crate::seed::mix(shot_id, 0x22b1));
        for blob in 0..3 {
            let point = Point::new(
                size.width * (0.2 + wash_rng.next_f32() * 0.6),
                size.height * (0.2 + wash_rng.next_f32() * 0.6),
            );
            let radius = size.width.min(size.height)
                * (0.16 + blob as f32 * 0.10 + wash_rng.next_f32() * 0.12)
                * (0.6 + t * 0.8);
            frame.fill(&Path::circle(point, radius), color(palette.ink, (1.0 - t).powf(2.0) * 0.22));
        }
    }
}

fn build_layout(line: &Line, index: usize, scene: &Scene<'_>, size: Size) -> MorphLayout {
    let words = timed_words(line);
    let font = scene.typography.font(Font { weight: Weight::Light, ..Font::DEFAULT });
    let base = (size.height * 0.078).clamp(24.0, 118.0) * scene.font_scale.clamp(0.55, 2.2);
    let seed = crate::seed::mix(crate::seed::hash(scene.seed), index as u32 + 0x31);
    let wide = words
        .iter()
        .enumerate()
        .max_by(|(a_i, a), (b_i, b)| {
            text_width(a.text.trim(), font, base)
                .partial_cmp(&text_width(b.text.trim(), font, base))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b_i.cmp(a_i))
        })
        .map(|(i, _)| i)
        .unwrap_or(0);
    let max_width = size.width * 0.66;
    let gap = base * 0.22;
    let mut rows: Vec<MorphRow> = Vec::new();
    let mut current = MorphRow { words: Vec::new(), width: 0.0, height: 0.0 };
    let mut cursor = 0.0_f32;
    for (word_index, word) in words.iter().enumerate() {
        let text = word.text.trim();
        if text.is_empty() {
            continue;
        }
        let hero = word_index == wide;
        let px = if hero { base * 1.32 } else { base * (0.88 + hash01(seed, word_index as u32, 13) * 0.24) };
        let width = text_width(text, font, px).max(1.0);
        if !current.words.is_empty() && cursor + width > max_width {
            current.width = cursor - gap;
            rows.push(std::mem::take(&mut current));
            cursor = 0.0;
        }
        current.height = current.height.max(px * 1.05);
        current.words.push(MorphWord { text: text.to_owned(), start: word.start, end: word.end, x: cursor, width, px });
        cursor += width + gap;
    }
    if !current.words.is_empty() {
        current.width = cursor - gap;
        rows.push(current);
    }
    let width = rows.iter().map(|row| row.width).fold(0.0_f32, f32::max);
    let height: f32 = rows.iter().map(|row| row.height + base * 0.26).sum::<f32>() - base * 0.26;
    MorphLayout { rows, width, height: height.max(0.0) }
}

#[allow(clippy::too_many_arguments)]
fn draw_line(
    scene: &Scene<'_>,
    line: &Line,
    index: usize,
    layout: &MorphLayout,
    palette: &Palette,
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot_id: u32,
    layout_region: usize,
    flow_time: f32,
) {
    let font = scene.typography.font(Font { weight: Weight::Light, ..Font::DEFAULT });
    let next_start = scene.lyrics.lines.get(index + 1).map(|next| next.start).unwrap_or(f64::INFINITY);
    let end = line.end.min(next_start).max(line.start + 0.35);
    let exit = ((scene.time - end) / 0.36).clamp(0.0, 1.0) as f32;
    let fade = (1.0 - exit).max(0.0);
    if fade <= 0.01 {
        return;
    }
    let center = Point::new(size.width / 2.0, size.height / 2.0);
    let region_offset = match layout_region {
        0 => Vector::new(0.0, 0.0),
        1 => Vector::new(-size.width * 0.045, size.height * 0.025),
        2 => Vector::new(size.width * 0.045, -size.height * 0.025),
        _ => Vector::new(-size.width * 0.02, -size.height * 0.05),
    };
    let base_x = size.width / 2.0 - layout.width / 2.0 + region_offset.x;
    let top = size.height * 0.47 - layout.height / 2.0 + region_offset.y;
    let tilt = ((hash01(shot_id, 9, 0x71) - 0.5) * 0.05 * tuning.camera).clamp(-0.07, 0.07);

    frame.with_save(|frame| {
        frame.translate(Vector::new(center.x, center.y));
        frame.rotate(tilt);
        frame.translate(Vector::new(-center.x, -center.y));
        let mut y = top;
        let mut word_global = 0usize;
        for row in &layout.rows {
            let row_x = match hash01(shot_id, 3, 0x12) {
                value if value < 0.34 => base_x,
                value if value < 0.67 => base_x + layout.width - row.width,
                _ => base_x + (layout.width - row.width) / 2.0,
            };
            for word in &row.words {
                let enter = line.start - 0.25 + word_global as f64 * 0.055;
                let appear = pop(((scene.time - enter) / 0.38).clamp(0.0, 1.0)) as f32;
                if appear <= 0.01 {
                    word_global += 1;
                    continue;
                }
                let current = scene.time >= word.start && scene.time < word.end;
                let sung = scene.time >= word.end;
                let mut rgb = palette.ink;
                if tuning.keyword_colors {
                    for found in folia_core::word_color_ranges(&word.text, &scene.theme.word_colors) {
                        if found.range.start == 0 && found.range.end == word.text.len() {
                            let candidate = found.color;
                            let contrast = (luminance(candidate) - luminance(palette.paper)).abs();
                            rgb = if contrast < 0.32 { candidate.mix(palette.ink, 0.55) } else { candidate };
                        }
                    }
                }
                let wobble =
                    ((scene.time as f32 * 1.1 + word_global as f32 * 0.9).sin() * word.px * 0.012 * tuning.flow)
                        + ((flow_time + word_global as f32) * 0.7).sin() * word.px * 0.010 * tuning.flow;
                let word_center = Point::new(
                    row_x + word.x + word.width / 2.0,
                    y + row.height / 2.0 + wobble + exit * word.px * 0.45,
                );
                let alpha = (if current {
                    1.0
                } else if sung {
                    0.96
                } else {
                    0.62
                }) * fade;
                let scale = appear * (1.0 + if current { 0.035 } else { 0.0 });
                frame.with_save(|frame| {
                    frame.translate(Vector::new(word_center.x, word_center.y));
                    frame.rotate((1.0 - appear) * 0.03 * if word_global % 2 == 0 { 1.0 } else { -1.0 });
                    frame.scale(scale);
                    let halo = (word.px * 0.045).max(2.0);
                    if tuning.blobs > 0.05 {
                        for (dx, dy) in [
                            (halo, 0.0),
                            (-halo, 0.0),
                            (0.0, halo),
                            (0.0, -halo),
                            (halo * 0.7, halo * 0.7),
                            (-halo * 0.7, halo * 0.7),
                            (halo * 0.7, -halo * 0.7),
                            (-halo * 0.7, -halo * 0.7),
                        ] {
                            frame.fill_text(Text {
                                content: word.text.clone(),
                                position: Point::new(dx, dy),
                                color: color(palette.paper, 0.92 * alpha),
                                size: word.px.into(),
                                font,
                                align_x: iced::widget::text::Alignment::Center,
                                align_y: Vertical::Center,
                                shaping: iced::widget::text::Shaping::Advanced,
                                ..Text::default()
                            });
                        }
                    }
                    // A faint ink bleed copy follows the flow field.
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: Point::new((wobble * 0.6).sin() * halo, -halo * 0.5),
                        color: color(rgb, 0.14 * alpha * tuning.flow),
                        size: (word.px * 1.015).into(),
                        font,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: iced::widget::text::Shaping::Advanced,
                        ..Text::default()
                    });
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: Point::ORIGIN,
                        color: color(rgb, alpha),
                        size: word.px.into(),
                        font,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: iced::widget::text::Shaping::Advanced,
                        ..Text::default()
                    });
                    if current {
                        let accent = if palette.accent == rgb { palette.ink } else { palette.accent };
                        let mark_y = word.px * 0.50;
                        frame.fill_rectangle(
                            Point::new(-word.width / 2.0, mark_y),
                            Size::new(word.width * 0.5, (word.px * 0.045).max(2.0)),
                            color(accent, 0.85 * alpha),
                        );
                        frame.fill(
                            &Path::circle(
                                Point::new(word.width / 2.0 + word.px * 0.18, -word.px * 0.34),
                                word.px * 0.075,
                            ),
                            color(accent, 0.85 * alpha),
                        );
                    }
                });
                word_global += 1;
            }
            y += row.height + layout.rows.first().map_or(24.0, |first| first.height * 0.26);
        }
    });
}

fn draw_blobs(
    frame: &mut Frame,
    scene: &Scene<'_>,
    palette: &Palette,
    size: Size,
    shot_id: u32,
    flow_time: f32,
    tuning: &Tuning,
) {
    if tuning.blobs <= 0.02 {
        return;
    }
    let mut rng = Rng::from_number(crate::seed::mix(shot_id, 0x5ba1));
    let count = ((3.2 * tuning.blobs).round() as usize).clamp(1, 10);
    for blob in 0..count {
        let edge = rng.index(4);
        let (cx, cy) = match edge {
            0 => (size.width * (0.04 + rng.next_f32() * 0.18), size.height * (0.08 + rng.next_f32() * 0.84)),
            1 => (size.width * (0.78 + rng.next_f32() * 0.18), size.height * (0.08 + rng.next_f32() * 0.84)),
            2 => (size.width * (0.12 + rng.next_f32() * 0.76), size.height * (0.02 + rng.next_f32() * 0.16)),
            _ => (size.width * (0.12 + rng.next_f32() * 0.76), size.height * (0.82 + rng.next_f32() * 0.16)),
        };
        let radius =
            size.width.min(size.height) * (0.035 + rng.next_f32() * 0.08) * (0.75 + tuning.blobs.min(2.0) * 0.25);
        let drift = Vector::new(
            (scene.time as f32 * 0.22 + blob as f32 * 1.7 + flow_time * 0.25).sin() * radius * 0.18 * tuning.flow,
            (scene.time as f32 * 0.17 + blob as f32 * 1.1).cos() * radius * 0.12 * tuning.flow,
        );
        let center = Point::new(cx + drift.x, cy + drift.y);
        frame.fill(&Path::circle(center, radius), color(palette.ink, 0.94));
        // Satellites give the dark mass its melting outline.
        for satellite in 0..4 {
            let angle = rng.next_f32() * std::f32::consts::TAU;
            let distance = radius * (0.35 + rng.next_f32() * 0.55);
            let sub_radius = radius * (0.18 + rng.next_f32() * 0.26);
            let point = Point::new(center.x + angle.cos() * distance, center.y + angle.sin() * distance);
            frame.fill(&Path::circle(point, sub_radius), color(palette.ink, 0.94));
            if satellite == 3 {
                for dot in 0..5 {
                    let dot_angle = angle + dot as f32 * 0.34;
                    let dot_distance = distance + sub_radius * (0.15 + dot as f32 * 0.22);
                    frame.fill(
                        &Path::circle(
                            Point::new(
                                center.x + dot_angle.cos() * dot_distance,
                                center.y + dot_angle.sin() * dot_distance,
                            ),
                            (sub_radius * 0.14).max(1.2),
                        ),
                        color(palette.ink, 0.72),
                    );
                }
            }
        }
    }
}

fn draw_halftone(frame: &mut Frame, palette: &Palette, size: Size, shot_id: u32, tuning: &Tuning) {
    let mut rng = Rng::from_number(crate::seed::mix(shot_id, 0x4a17));
    let spacing = (size.height * 0.0125 / tuning.halftone.clamp(0.5, 2.5)).max(3.5);
    let patches = 2;
    for patch in 0..patches {
        let origin =
            Point::new(size.width * (0.06 + rng.next_f32() * 0.72), size.height * (0.08 + rng.next_f32() * 0.72));
        let cols = (size.width * (0.07 + rng.next_f32() * 0.09) / spacing).round().max(2.0) as usize;
        let rows = (size.height * (0.12 + rng.next_f32() * 0.18) / spacing).round().max(2.0) as usize;
        let density = 0.55 + rng.next_f32() * 0.3;
        for row in 0..rows {
            for col in 0..cols {
                let fade = 1.0 - (row as f32 / rows as f32).powf(1.4);
                if hash01(shot_id ^ (patch as u32 * 0x1337), (row * cols + col) as u32, 7) > density {
                    continue;
                }
                let px = origin.x + col as f32 * spacing;
                let py = origin.y + row as f32 * spacing;
                if px > size.width || py > size.height {
                    continue;
                }
                let radius = spacing * 0.24 * fade;
                frame.fill(&Path::circle(Point::new(px, py), radius.max(0.6)), color(palette.ink, 0.58));
            }
        }
    }
}

fn draw_diagrams(
    frame: &mut Frame,
    scene: &Scene<'_>,
    palette: &Palette,
    size: Size,
    shot_id: u32,
    flow_time: f32,
    tuning: &Tuning,
) {
    let mut rng = Rng::from_number(crate::seed::mix(shot_id, 0x1d1a));
    let stroke_rgb = palette.ink;
    let accent = palette.accent;
    let figures = 2 + (tuning.blobs > 1.2) as usize;
    for figure in 0..figures {
        let corner = rng.index(4);
        let (cx, cy) = match corner {
            0 => (size.width * (0.10 + rng.next_f32() * 0.12), size.height * (0.14 + rng.next_f32() * 0.16)),
            1 => (size.width * (0.78 + rng.next_f32() * 0.12), size.height * (0.14 + rng.next_f32() * 0.18)),
            2 => (size.width * (0.10 + rng.next_f32() * 0.14), size.height * (0.72 + rng.next_f32() * 0.14)),
            _ => (size.width * (0.76 + rng.next_f32() * 0.12), size.height * (0.70 + rng.next_f32() * 0.16)),
        };
        let scale = size.width.min(size.height) * (0.06 + rng.next_f32() * 0.035);
        let variant = (shot_id as usize + figure * 3) % 6;
        let alpha = 0.34 + rng.next_f32() * 0.2;
        let stroke = Stroke::default().with_width(1.25).with_color(color(stroke_rgb, alpha));
        let accent_stroke = Stroke::default().with_width(1.4).with_color(color(accent, alpha + 0.12));
        let anchor = Point::new(cx, cy);
        match variant {
            0 => {
                // Orbital diagram.
                for ring in 0..3 {
                    let radius = scale * (0.55 + ring as f32 * 0.42);
                    frame.stroke(
                        &ellipse_path(anchor, radius, radius * (0.35 + ring as f32 * 0.08), 0.35 + ring as f32 * 0.7),
                        stroke,
                    );
                }
                frame.fill(&Path::circle(anchor, scale * 0.12), color(stroke_rgb, alpha + 0.2));
                let angle = flow_time * 0.4;
                frame.fill(
                    &Path::circle(
                        Point::new(anchor.x + angle.cos() * scale * 1.15, anchor.y + angle.sin() * scale * 0.4),
                        scale * 0.085,
                    ),
                    color(accent, alpha + 0.2),
                );
            }
            1 => {
                // Crystal lattice.
                let dx = scale * 0.34;
                let dy = scale * 0.30;
                for row in 0..4 {
                    for col in 0..4 {
                        let point = Point::new(
                            anchor.x - dx * 1.5 + col as f32 * dx + if row % 2 == 0 { 0.0 } else { dx * 0.5 },
                            anchor.y - dy * 1.5 + row as f32 * dy,
                        );
                        frame.fill(&Path::circle(point, scale * 0.06), color(stroke_rgb, alpha + 0.15));
                        if col < 3 {
                            frame.stroke(&Path::line(point, Point::new(point.x + dx, point.y)), stroke);
                        }
                        if row < 3 {
                            frame.stroke(
                                &Path::line(
                                    point,
                                    Point::new(point.x + if row % 2 == 0 { dx * 0.5 } else { -dx * 0.5 }, point.y + dy),
                                ),
                                stroke,
                            );
                        }
                    }
                }
            }
            2 => {
                // Feynman-like vertex with wavy legs.
                let left = Point::new(anchor.x - scale, anchor.y);
                let right = Point::new(anchor.x + scale, anchor.y);
                frame.stroke(&Path::line(left, Point::new(anchor.x - scale * 0.25, anchor.y)), stroke);
                frame.stroke(&Path::line(Point::new(anchor.x + scale * 0.25, anchor.y), right), stroke);
                frame.stroke(
                    &wavy_path(
                        Point::new(anchor.x - scale * 0.25, anchor.y),
                        Point::new(anchor.x - scale * 0.9, anchor.y + scale * 0.8),
                        scale * 0.10,
                        4.0,
                    ),
                    accent_stroke,
                );
                frame.stroke(
                    &wavy_path(
                        Point::new(anchor.x + scale * 0.25, anchor.y),
                        Point::new(anchor.x + scale * 0.9, anchor.y + scale * 0.8),
                        scale * 0.10,
                        4.0,
                    ),
                    accent_stroke,
                );
                frame.fill(
                    &Path::circle(Point::new(anchor.x - scale * 0.25, anchor.y), scale * 0.07),
                    color(stroke_rgb, alpha + 0.2),
                );
                frame.fill(
                    &Path::circle(Point::new(anchor.x + scale * 0.25, anchor.y), scale * 0.07),
                    color(stroke_rgb, alpha + 0.2),
                );
            }
            3 => {
                // Decay chain with arrows.
                for link in 0..4 {
                    let point = Point::new(
                        anchor.x - scale * 1.1 + link as f32 * scale * 0.72,
                        anchor.y + (link as f32 * 0.8).sin() * scale * 0.3,
                    );
                    frame
                        .stroke(&Path::circle(point, scale * 0.16), if link % 2 == 0 { stroke } else { accent_stroke });
                    frame.fill(&Path::circle(point, scale * 0.05), color(stroke_rgb, alpha + 0.15));
                    if link < 3 {
                        let next = Point::new(point.x + scale * 0.56, point.y - scale * 0.1);
                        frame.stroke(&Path::line(point, next), stroke);
                        frame.stroke(
                            &Path::line(next, Point::new(next.x - scale * 0.12, next.y - scale * 0.10)),
                            stroke,
                        );
                        frame.stroke(
                            &Path::line(next, Point::new(next.x - scale * 0.11, next.y + scale * 0.11)),
                            stroke,
                        );
                    }
                }
            }
            4 => {
                // Bubble chamber spirals.
                for spiral in 0..3 {
                    let points = 46;
                    let path = Path::new(|builder| {
                        for step in 0..=points {
                            let t = step as f32 / points as f32;
                            let angle = t * std::f32::consts::TAU * (1.6 + spiral as f32 * 0.4) + spiral as f32;
                            let radius = scale * (0.05 + t * 0.95);
                            let point =
                                Point::new(anchor.x + angle.cos() * radius, anchor.y + angle.sin() * radius * 0.72);
                            if step == 0 {
                                builder.move_to(point);
                            } else {
                                builder.line_to(point);
                            }
                        }
                    });
                    frame.stroke(&path, if spiral == 0 { accent_stroke } else { stroke });
                }
            }
            _ => {
                // Potential curve on axes.
                let origin = Point::new(anchor.x - scale, anchor.y + scale * 0.55);
                frame.stroke(&Path::line(origin, Point::new(origin.x, origin.y - scale * 1.4)), stroke);
                frame.stroke(&Path::line(origin, Point::new(origin.x + scale * 2.0, origin.y)), stroke);
                let curve = Path::new(|builder| {
                    let points = 50;
                    for step in 0..=points {
                        let t = step as f32 / points as f32;
                        let x = origin.x + t * scale * 1.85;
                        let y = origin.y
                            - scale * 0.25
                            - (t * std::f32::consts::TAU * 1.5).cos() * scale * 0.28
                            - t * scale * 0.4;
                        if step == 0 {
                            builder.move_to(Point::new(x, y));
                        } else {
                            builder.line_to(Point::new(x, y));
                        }
                    }
                });
                frame.stroke(&curve, accent_stroke);
                for tick in 1..5 {
                    let x = origin.x + tick as f32 * scale * 0.36;
                    frame.stroke(
                        &Path::line(Point::new(x, origin.y), Point::new(x + 1.0, origin.y + scale * 0.10)),
                        stroke,
                    );
                }
            }
        }
    }
    let _ = scene;
}

fn ellipse_path(center: Point, rx: f32, ry: f32, rotation: f32) -> Path {
    Path::new(|builder| {
        let points = 48;
        for step in 0..=points {
            let angle = step as f32 / points as f32 * std::f32::consts::TAU;
            let x = angle.cos() * rx;
            let y = angle.sin() * ry;
            let point = Point::new(
                center.x + x * rotation.cos() - y * rotation.sin(),
                center.y + x * rotation.sin() + y * rotation.cos(),
            );
            if step == 0 {
                builder.move_to(point);
            } else {
                builder.line_to(point);
            }
        }
    })
}

fn wavy_path(from: Point, to: Point, amplitude: f32, cycles: f32) -> Path {
    Path::new(|builder| {
        let dx = to.x - from.x;
        let dy = to.y - from.y;
        let length = (dx * dx + dy * dy).sqrt().max(1.0);
        let nx = -dy / length;
        let ny = dx / length;
        let points = 40;
        for step in 0..=points {
            let t = step as f32 / points as f32;
            let wave = (t * cycles * std::f32::consts::TAU).sin() * amplitude;
            let point = Point::new(from.x + dx * t + nx * wave, from.y + dy * t + ny * wave);
            if step == 0 {
                builder.move_to(point);
            } else {
                builder.line_to(point);
            }
        }
    })
}

fn draw_title(
    frame: &mut Frame,
    scene: &Scene<'_>,
    palette: &Palette,
    tuning: &Tuning,
    size: Size,
    shot_id: u32,
    kind: SegmentKind,
    segment: &crate::styles::program::Segment,
    flow_time: f32,
) {
    let title = if scene.title.trim().is_empty() { "隐喻".to_owned() } else { scene.title.trim().to_owned() };
    let artist = scene.artist.trim();
    let font = scene.typography.font(Font { weight: Weight::Light, ..Font::DEFAULT });
    let mut px = (size.height * 0.10).clamp(30.0, 150.0) * scene.font_scale.clamp(0.55, 2.2);
    while text_width(&title, font, px) > size.width * 0.72 && px > 16.0 {
        px *= 0.92;
    }
    let progress = ((scene.time - segment.start) / (segment.end - segment.start).max(0.1)).clamp(0.0, 1.0) as f32;
    let appear = pop((progress as f64 * 4.0).clamp(0.0, 1.0)) as f32;
    let center = Point::new(size.width / 2.0, size.height * 0.45);
    // A large orbital device behind the card.
    let mut rng = Rng::from_number(crate::seed::mix(shot_id, 0x713));
    let radius = size.height * (0.20 + rng.next_f32() * 0.10);
    frame.stroke(
        &Path::circle(center, radius * 1.5),
        Stroke::default().with_width(1.2).with_color(color(palette.ink, 0.25)),
    );
    frame.stroke(
        &ellipse_path(center, radius * 1.75, radius * 0.5, 0.3 + flow_time * 0.1),
        Stroke::default().with_width(1.2).with_color(color(palette.accent, 0.45)),
    );
    frame.fill(&Path::circle(center, radius * (0.25 + tuning.blobs.min(1.0) * 0.35)), color(palette.ink, 0.9));
    frame.fill(
        &Path::circle(Point::new(center.x + radius * 1.1, center.y - radius * 0.3), radius * 0.15),
        color(palette.ink, 0.85),
    );
    frame.fill(
        &Path::circle(Point::new(center.x - radius * 0.9, center.y + radius * 0.55), radius * 0.10),
        color(palette.ink, 0.75),
    );
    frame.with_save(|frame| {
        frame.translate(Vector::new(center.x, center.y));
        frame.scale(appear.max(0.01));
        let halo = (px * 0.045).max(2.0);
        for (dx, dy) in [
            (halo, 0.0),
            (-halo, 0.0),
            (0.0, halo),
            (0.0, -halo),
            (halo * 0.7, halo * 0.7),
            (-halo * 0.7, halo * 0.7),
            (halo * 0.7, -halo * 0.7),
            (-halo * 0.7, -halo * 0.7),
        ] {
            frame.fill_text(Text {
                content: title.clone(),
                position: Point::new(dx, dy),
                color: color(palette.paper, 0.9),
                size: px.into(),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
        }
        frame.fill_text(Text {
            content: title.clone(),
            position: Point::ORIGIN,
            color: color(palette.paper, 0.98),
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
            content: artist.to_uppercase(),
            position: Point::new(size.width / 2.0, center.y + radius * 1.45),
            color: color(palette.ink, 0.75),
            size: (px * 0.20).into(),
            font: scene.typography.font(Font { weight: Weight::Normal, ..Font::DEFAULT }),
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
    let label = match kind {
        SegmentKind::Intro => "Ⅰ / OVERTURE",
        SegmentKind::Instrumental => "Ⅱ / INTERLUDE",
        SegmentKind::Outro => "Ⅲ / FIN",
        SegmentKind::Paragraph(_) => "隐喻 / METAPHOR",
    };
    frame.fill_text(Text {
        content: label.to_owned(),
        position: Point::new(size.width / 2.0, size.height * 0.16),
        color: color(palette.ink, 0.62),
        size: (px * 0.16).into(),
        font: scene.typography.font(Font { weight: Weight::Normal, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
}

fn draw_grain(scene: &Scene<'_>, palette: &Palette, tuning: &Tuning, frame: &mut Frame, size: Size) {
    if tuning.grain <= 0.01 {
        return;
    }
    let tick = (scene.time * 5.0).floor() as u32;
    let mut rng = Rng::from_number(crate::seed::hash(&format!("{}-{tick}", scene.seed)));
    let count = (140.0 * tuning.grain).round() as usize;
    let tint = if palette.swap || luminance(palette.paper) > 0.5 { Rgb::hex(0x000000) } else { Rgb::hex(0xffffff) };
    for _ in 0..count {
        let x = rng.next_f32() * size.width;
        let y = rng.next_f32() * size.height;
        frame.fill_rectangle(
            Point::new(x, y),
            Size::new(1.5, 1.5),
            color(tint, 0.04 + rng.next_f32() * 0.10 * tuning.grain),
        );
    }
    // Thin registration marks at the margins.
    let inset = size.width.min(size.height) * 0.045;
    let stroke = Stroke::default().with_width(1.0).with_color(color(palette.ink, 0.45));
    let arm = size.width.min(size.height) * 0.025;
    for (x, y, sx, sy) in [
        (inset, inset, 1.0, 1.0),
        (size.width - inset, inset, -1.0, 1.0),
        (inset, size.height - inset, 1.0, -1.0),
        (size.width - inset, size.height - inset, -1.0, -1.0),
    ] {
        frame.stroke(&Path::line(Point::new(x, y), Point::new(x + arm * sx, y)), stroke);
        frame.stroke(&Path::line(Point::new(x, y), Point::new(x, y + arm * sy)), stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use folia_core::Lyrics;

    #[test]
    fn layout_wraps_and_keeps_timing_order() {
        let theme = Theme::MIDNIGHT;
        let lyrics = Lyrics::default();
        let audio = folia_core::AudioFrame::default();
        let scene = Scene {
            render_quality: folia_core::LyricRenderQuality::default(),
            static_mode: false,
            typography: crate::Typography::default(),
            style: crate::Style::Metaphor,
            lyrics: &lyrics,
            time: 1.0,
            theme: &theme,
            daylight: false,
            smart_beat: folia_core::SmartBeat::default(),
            paused: false,
            font_scale: 1.0,
            seed: "metaphor-test",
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
        let line = Line {
            text: "a wide line of words that will need several rows to fit the page".to_owned(),
            start: 0.0,
            end: 3.0,
            ..Line::default()
        };
        let layout = build_layout(&line, 0, &scene, Size::new(1280.0, 720.0));
        assert!(layout.rows.len() >= 2);
        let mut last = 0.0;
        for row in &layout.rows {
            for word in &row.words {
                assert!(word.start >= last - 0.001);
                last = word.start;
            }
        }
    }

    #[test]
    fn flip_exchanges_paper_and_ink() {
        let theme = Theme::MIDNIGHT;
        let normal = palette(&theme, 1, &Tuning::read(&Values::default()));
        assert_eq!(normal.paper, theme.background);
        assert_eq!(normal.ink, theme.primary);
        let mut values = Values::default();
        values.set_flag(manifest(), "flip", true);
        let flipped = palette(&theme, 1, &Tuning::read(&values));
        assert_eq!(flipped.paper, theme.primary);
        assert_eq!(flipped.ink, theme.background);
    }
}
