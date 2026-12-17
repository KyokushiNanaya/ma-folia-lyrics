// Pendolo (时计): lyrics ride a curved rail around a mechanical watch face.
// Gears, ticks and the needle follow playback time and the line being sung.

use std::f32::consts::{PI, TAU};

use folia_core::Line;
use iced::alignment::Vertical;
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Image, Path, Stroke, Text};
use iced::{Font, Point, Size, Vector};

use crate::styles::support::pop;
use crate::tuning::{Choice, Group, Item, Manifest, Values};
use crate::{Scene, color, measure};

const DECOR: [Choice; 3] = [
    Choice { value: "none", label_key: "options.decorNone", requires: None },
    Choice { value: "subtle", label_key: "options.decorSubtle", requires: None },
    Choice { value: "full", label_key: "options.decorFull", requires: None },
];
const ITEMS: [Item; 11] = [
    Item::Slider {
        key: "arcRadius",
        label_key: "options.pendoloArcRadius",
        hint_key: None,
        min: 0.25,
        max: 0.8,
        step: 0.01,
        default: 0.42,
    },
    Item::Slider {
        key: "arcAngleDeg",
        label_key: "options.pendoloArcAngle",
        hint_key: None,
        min: 40.0,
        max: 160.0,
        step: 1.0,
        default: 100.0,
    },
    Item::Slider {
        key: "wheelCenterX",
        label_key: "options.pendoloWheelCenterX",
        hint_key: None,
        min: -0.3,
        max: 0.5,
        step: 0.01,
        default: 0.0,
    },
    Item::Slider {
        key: "wheelCenterY",
        label_key: "options.pendoloWheelCenterY",
        hint_key: None,
        min: 0.2,
        max: 0.8,
        step: 0.01,
        default: 0.5,
    },
    Item::Slider {
        key: "tickSnappiness",
        label_key: "options.pendoloTickSnappiness",
        hint_key: None,
        min: 0.5,
        max: 2.0,
        step: 0.05,
        default: 2.0,
    },
    Item::Slider {
        key: "activeScale",
        label_key: "options.pendoloActiveScale",
        hint_key: None,
        min: 1.0,
        max: 1.6,
        step: 0.01,
        default: 1.25,
    },
    Item::Select {
        key: "showGearDecor",
        label_key: "options.pendoloShowGearDecor",
        hint_key: None,
        options: &DECOR,
        default: "subtle",
    },
    Item::Switch {
        key: "showCenterGradient",
        label_key: "options.pendoloShowCenterGradient",
        hint_key: None,
        default: true,
    },
    Item::Switch {
        key: "showCoverOnWatchFace",
        label_key: "options.pendoloShowCoverOnWatchFace",
        hint_key: None,
        default: false,
    },
    Item::Switch { key: "enableLineGlow", label_key: "options.pendoloEnableLineGlow", hint_key: None, default: false },
    Item::Switch { key: "mirrorLayout", label_key: "options.pendoloMirrorLayout", hint_key: None, default: false },
];
const GROUPS: [Group; 1] =
    [Group { id: "vis-pendolo", title_key: "options.pendoloSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("pendolo_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    radius: f32,
    angle: f32,
    center_x: f32,
    center_y: f32,
    snap: f64,
    active_scale: f32,
    decor: &'static str,
    gradient: bool,
    cover: bool,
    glow: bool,
    mirror: bool,
}

impl Tuning {
    fn read(values: &Values) -> Self {
        let manifest = manifest();
        Self {
            radius: values.number(manifest, "arcRadius"),
            angle: values.number(manifest, "arcAngleDeg"),
            center_x: values.number(manifest, "wheelCenterX"),
            center_y: values.number(manifest, "wheelCenterY"),
            snap: f64::from(values.number(manifest, "tickSnappiness")),
            active_scale: values.number(manifest, "activeScale"),
            decor: match values.choice(manifest, "showGearDecor") {
                "none" => "none",
                "full" => "full",
                _ => "subtle",
            },
            gradient: values.flag(manifest, "showCenterGradient"),
            cover: values.flag(manifest, "showCoverOnWatchFace"),
            glow: values.flag(manifest, "enableLineGlow"),
            mirror: values.flag(manifest, "mirrorLayout"),
        }
    }
}

pub fn draw(scene: &Scene<'_>, frame: &mut Frame, size: Size) {
    let tuning = Tuning::read(&scene.tuning);
    let short = size.width.min(size.height);
    let center = Point::new(
        size.width * (0.5 + tuning.center_x * if tuning.mirror { -1.0 } else { 1.0 }),
        size.height * tuning.center_y,
    );
    let lyric_radius = short * tuning.radius;
    let half = (tuning.angle.to_radians() * 0.5).clamp(0.35, 1.45);
    let dial_radius = lyric_radius * 0.69;
    let active = scene.lyrics.line_at(scene.time);

    dial_gradient(scene, tuning, frame, center, dial_radius);
    draw_gears(scene, tuning, frame, center, dial_radius, active);
    draw_dial(scene, frame, center, dial_radius, half, active, tuning);
    draw_needle(scene, frame, center, dial_radius, lyric_radius, half, active, tuning);
    draw_cover(scene, tuning, frame, center, dial_radius);

    if let Some(index) = active {
        if let Some(previous) = index.checked_sub(1).and_then(|i| scene.lyrics.lines.get(i)) {
            draw_arc_line(
                scene,
                frame,
                center,
                lyric_radius * 0.86,
                half,
                previous,
                0.68,
                0.17,
                false,
                size.height,
                tuning.active_scale,
            );
        }
        let line = &scene.lyrics.lines[index];
        draw_arc_line(scene, frame, center, lyric_radius, half, line, 1.0, 1.0, true, size.height, tuning.active_scale);
        if let Some(next) = scene.lyrics.lines.get(index + 1) {
            draw_arc_line(
                scene,
                frame,
                center,
                lyric_radius * 1.10,
                half,
                next,
                0.62,
                0.20,
                false,
                size.height,
                tuning.active_scale,
            );
        }
    }
}

fn dial_gradient(scene: &Scene<'_>, tuning: Tuning, frame: &mut Frame, center: Point, radius: f32) {
    if !tuning.gradient {
        return;
    }
    for step in (0..7).rev() {
        let fraction = step as f32 / 6.0;
        let alpha = 0.016 + (1.0 - fraction) * 0.032;
        frame.fill(&Path::circle(center, radius * (0.25 + fraction * 0.78)), color(scene.theme.accent, alpha));
    }
}

fn draw_gears(scene: &Scene<'_>, tuning: Tuning, frame: &mut Frame, center: Point, dial: f32, active: Option<usize>) {
    if tuning.decor == "none" {
        return;
    }
    let line_index = active.unwrap_or(0) as f64;
    let mut gears: Vec<(f32, f32, usize, f32)> = vec![(-2.25, 0.94, 9, 0.30), (2.20, 0.90, 12, 0.24)];
    if tuning.decor == "full" {
        gears.push((-0.55, 0.98, 14, 0.20));
        gears.push((0.72, 0.96, 8, 0.17));
        gears.push((PI, 0.60, 10, 0.15));
    }
    for (position, orbit, teeth, scale) in gears {
        let gear_center = Point::new(
            center.x + (position + if tuning.mirror { PI } else { 0.0 }).sin() * dial * orbit,
            center.y - (position + 0.28).cos() * dial * orbit,
        );
        let radius = dial * scale;
        let turns = line_index * 0.35 + scene.time * 0.12 * tuning.snap;
        let phase = if teeth % 2 == 0 { turns } else { -turns } as f32;
        let path = gear_path(gear_center, radius, radius * 0.82, teeth, phase + position);
        frame.fill(&path, color(scene.theme.primary, 0.05));
        frame.stroke(&path, Stroke::default().with_width(1.4).with_color(color(scene.theme.secondary, 0.45)));
        frame.fill(&Path::circle(gear_center, radius * 0.3), color(scene.theme.background, 0.9));
        frame.stroke(
            &Path::circle(gear_center, radius * 0.3),
            Stroke::default().with_width(1.2).with_color(color(scene.theme.accent, 0.55)),
        );
        frame.stroke(
            &Path::circle(gear_center, radius * 0.09),
            Stroke::default().with_width(1.0).with_color(color(scene.theme.secondary, 0.5)),
        );
    }
}

fn gear_path(center: Point, outer: f32, inner: f32, teeth: usize, phase: f32) -> Path {
    Path::new(|builder| {
        let count = teeth * 4;
        for step in 0..=count {
            let tooth = step % 4;
            let radius = if tooth == 1 || tooth == 2 { outer } else { inner };
            let angle = phase + step as f32 / count as f32 * TAU;
            let point = Point::new(center.x + angle.cos() * radius, center.y + angle.sin() * radius);
            if step == 0 {
                builder.move_to(point);
            } else {
                builder.line_to(point);
            }
        }
        builder.close();
    })
}

fn draw_dial(
    scene: &Scene<'_>,
    frame: &mut Frame,
    center: Point,
    dial: f32,
    half: f32,
    active: Option<usize>,
    tuning: Tuning,
) {
    let theme = scene.theme;
    frame.stroke(&Path::circle(center, dial), Stroke::default().with_width(2.0).with_color(color(theme.primary, 0.28)));
    frame.stroke(
        &Path::circle(center, dial * 0.82),
        Stroke::default().with_width(1.0).with_color(color(theme.secondary, 0.25)),
    );
    frame.stroke(
        &Path::circle(center, dial * 1.1),
        Stroke::default().with_width(1.0).with_color(color(theme.secondary, 0.16)),
    );
    let needle_angle = active.and_then(|index| {
        let line = scene.lyrics.lines.get(index)?;
        let progress = ((scene.time - line.start) / (line.end - line.start).max(0.05)).clamp(0.0, 1.0) as f32;
        Some(-half + progress * half * 2.0)
    });
    for tick in 0..60 {
        let angle = tick as f32 / 60.0 * TAU - PI / 2.0;
        let major = tick % 5 == 0;
        let outer = dial * 0.98;
        let inner = dial * if major { 0.88 } else { 0.93 };
        let near = needle_angle.is_some_and(|needle| {
            let diff = (angle - (needle - PI / 2.0)).abs().rem_euclid(TAU);
            diff.min(TAU - diff) < 0.08
        });
        let rgb = if near { theme.accent } else { theme.primary };
        let alpha = if near {
            0.95
        } else if major {
            0.52
        } else {
            0.22
        };
        frame.stroke(
            &Path::line(
                Point::new(center.x + angle.cos() * inner, center.y + angle.sin() * inner),
                Point::new(center.x + angle.cos() * outer, center.y + angle.sin() * outer),
            ),
            Stroke::default()
                .with_width(if near {
                    2.4
                } else if major {
                    1.6
                } else {
                    1.0
                })
                .with_color(color(rgb, alpha)),
        );
    }
    // The small anchor jewel at six o'clock echoes the original watch-maker decorations.
    let anchor = Point::new(center.x, center.y + dial * 0.72);
    frame.fill(&Path::circle(anchor, dial * 0.04), color(theme.accent, 0.36));
    frame.stroke(
        &Path::circle(anchor, dial * 0.04),
        Stroke::default().with_width(1.0).with_color(color(theme.accent, 0.55)),
    );
    let _ = tuning;
}

fn draw_needle(
    scene: &Scene<'_>,
    frame: &mut Frame,
    center: Point,
    dial: f32,
    lyric_radius: f32,
    half: f32,
    active: Option<usize>,
    tuning: Tuning,
) {
    let angle = active
        .and_then(|index| {
            let line = scene.lyrics.lines.get(index)?;
            let progress = ((scene.time - line.start) / (line.end - line.start).max(0.05)).clamp(0.0, 1.0) as f32;
            Some(-half + progress * half * 2.0)
        })
        .unwrap_or(-half);
    let tip_radius = lyric_radius * 0.74;
    let tip = Point::new(center.x + angle.sin() * tip_radius, center.y - angle.cos() * tip_radius);
    if tuning.glow {
        frame.stroke(
            &Path::line(center, tip),
            Stroke::default().with_width(8.0).with_color(color(scene.theme.accent, 0.12)),
        );
    }
    frame.stroke(
        &Path::line(center, tip),
        Stroke::default().with_width(2.2).with_color(color(scene.theme.accent, 0.88)),
    );
    frame.fill(&Path::circle(tip, dial * 0.022), color(scene.theme.accent, 0.95));
    frame.fill(&Path::circle(center, dial * 0.055), color(scene.theme.background, 1.0));
    frame.stroke(
        &Path::circle(center, dial * 0.055),
        Stroke::default().with_width(2.0).with_color(color(scene.theme.accent, 0.85)),
    );
}

fn draw_cover(scene: &Scene<'_>, tuning: Tuning, frame: &mut Frame, center: Point, dial: f32) {
    let radius = dial * 0.36;
    if tuning.cover
        && let Some(handle) = &scene.portrait
    {
        let rect = iced::Rectangle::new(
            Point::new(center.x - radius, center.y - radius),
            Size::new(radius * 2.0, radius * 2.0),
        );
        let mut image = Image::new(handle.clone());
        image.border_radius = Radius::from(radius);
        frame.draw_image(rect, image);
        frame.stroke(
            &Path::circle(center, radius),
            Stroke::default().with_width(2.0).with_color(color(scene.theme.accent, 0.7)),
        );
        return;
    }
    frame.fill(&Path::circle(center, radius * 0.92), color(scene.theme.background, 0.45));
    frame.stroke(
        &Path::circle(center, radius * 0.92),
        Stroke::default().with_width(1.2).with_color(color(scene.theme.secondary, 0.35)),
    );
    frame.stroke(
        &Path::circle(center, radius * 0.62),
        Stroke::default().with_width(1.0).with_color(color(scene.theme.secondary, 0.24)),
    );
    frame.fill_text(Text {
        content: scene.title.chars().next().unwrap_or('♪').to_string(),
        position: center,
        color: color(scene.theme.accent, 0.72),
        size: (radius * 0.62).into(),
        font: scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_arc_line(
    scene: &Scene<'_>,
    frame: &mut Frame,
    center: Point,
    radius: f32,
    half: f32,
    line: &Line,
    scale: f32,
    alpha: f32,
    active: bool,
    stage_height: f32,
    active_scale: f32,
) {
    let text = line.text.as_str();
    if text.trim().is_empty() {
        return;
    }
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let base_px = (stage_height * 0.060).clamp(22.0, 120.0) * scene.font_scale.clamp(0.55, 2.2) * scale;
    let ranges = folia_lyrics::graphemes(text);
    if ranges.is_empty() {
        return;
    }
    let timings = folia_lyrics::grapheme_timeline(line);
    let arc_length = radius * half * 2.0;
    let sample: Vec<(&str, f32)> = ranges
        .iter()
        .map(|range| {
            let glyph = &text[range.clone()];
            let width = measure(glyph, base_px, font, f32::INFINITY).width.max(0.1);
            (glyph, width)
        })
        .collect();
    let spaced =
        |gap: f32| sample.iter().map(|(_, width)| width).sum::<f32>() + gap * sample.len().saturating_sub(1) as f32;
    let gap = base_px * 0.035;
    let fit = (arc_length * 0.92 / spaced(gap).max(0.1)).min(1.0);
    let px = base_px * fit;
    let gap = gap * fit;
    let total: f32 =
        sample.iter().map(|(_, width)| width * fit).sum::<f32>() + gap * sample.len().saturating_sub(1) as f32;
    let mut cursor = -total / 2.0;
    let theme = scene.theme;
    for (index, (glyph, width)) in sample.iter().enumerate() {
        let width = width * fit;
        let timing =
            timings.get(index).copied().unwrap_or(folia_lyrics::GraphemeTiming { start: line.start, end: line.end });
        let middle = cursor + width / 2.0;
        let theta = middle / radius;
        if theta.abs() > half + 0.02 {
            cursor += width + gap;
            continue;
        }
        let position = Point::new(center.x + theta.sin() * radius, center.y - theta.cos() * radius);
        let (rgb, glyph_alpha, glyph_scale) = if active {
            if scene.time >= timing.end {
                (theme.primary, 0.90, 1.0)
            } else if scene.time >= timing.start {
                let progress =
                    ((scene.time - timing.start) / (timing.end - timing.start).max(0.06)).clamp(0.0, 1.0) as f32;
                let rising = pop(((progress * 1.8).min(1.0)) as f64) as f32;
                let falling = 1.0 - ((progress - 0.55).max(0.0) / 0.45).powi(2) * 0.25;
                let scale = 1.0 + (active_scale - 1.0) * rising * falling;
                (theme.primary.mix(theme.accent, 0.6), 0.86 + 0.14 * (progress * PI).sin(), scale)
            } else {
                (theme.secondary, 0.36, 1.0)
            }
        } else {
            (theme.secondary, 0.85, 1.0)
        };
        if !glyph.trim().is_empty() && glyph_alpha * alpha > 0.004 {
            frame.with_save(|frame| {
                frame.translate(Vector::new(position.x, position.y));
                frame.rotate(theta);
                frame.scale(glyph_scale);
                if active && glyph_alpha > 0.6 {
                    for glow in [1.10_f32, 1.04] {
                        frame.fill_text(Text {
                            content: (*glyph).to_owned(),
                            position: Point::ORIGIN,
                            color: color(theme.accent, glyph_alpha * alpha * 0.07),
                            size: (px * glow).into(),
                            font,
                            align_x: iced::widget::text::Alignment::Center,
                            align_y: Vertical::Center,
                            shaping: iced::widget::text::Shaping::Advanced,
                            ..Text::default()
                        });
                    }
                }
                frame.fill_text(Text {
                    content: (*glyph).to_owned(),
                    position: Point::ORIGIN,
                    color: color(rgb, glyph_alpha * alpha),
                    size: px.into(),
                    font,
                    align_x: iced::widget::text::Alignment::Center,
                    align_y: Vertical::Center,
                    shaping: iced::widget::text::Shaping::Advanced,
                    ..Text::default()
                });
            });
        }
        cursor += width + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_defaults_match_the_original_watch() {
        let manifest = manifest();
        let values = Values::default();
        assert_eq!(manifest.storage_key, "pendolo_tuning");
        assert!((values.number(manifest, "arcRadius") - 0.42).abs() < 0.001);
        assert_eq!(values.choice(manifest, "showGearDecor"), "subtle");
        assert!(!values.flag(manifest, "mirrorLayout"));
    }
}
