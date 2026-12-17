// Sonnet (商籁): a deterministic editorial lyric-PV. Giant print type, guides, grids, geometric
// marginalia and a restrained film treatment sit over a hard-cut shot list.

use std::rc::Rc;

use folia_core::{Line, Rgb, Theme};
use iced::alignment::Vertical;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Path, Stroke, Text};
use iced::{Font, Point, Size, Vector};

use crate::seed::{Rng, hash01};
use crate::styles::program::{CachedProgram, SegmentKind};
use crate::styles::support::{pop, text_width, timed_words};
use crate::tuning::{Choice, Group, Item, Manifest, Values};
use crate::{LayoutCache, Scene, color};

const FRAME_MODES: [Choice; 3] = [
    Choice { value: "none", label_key: "options.sonnetOuterFrameNone", requires: None },
    Choice { value: "frame", label_key: "options.sonnetOuterFrameFrame", requires: None },
    Choice { value: "full", label_key: "options.sonnetOuterFrameFull", requires: None },
];
const ITEMS: [Item; 19] = [
    Item::Select {
        key: "outerFrameMode",
        label_key: "options.sonnetOuterFrameMode",
        hint_key: None,
        options: &FRAME_MODES,
        default: "full",
    },
    Item::Slider {
        key: "cameraIntensity",
        label_key: "options.sonnetCameraIntensity",
        hint_key: None,
        min: 0.0,
        max: 3.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "typographyMotion",
        label_key: "options.sonnetTypographyMotion",
        hint_key: None,
        min: 0.0,
        max: 3.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "mgDensity",
        label_key: "options.sonnetMgDensity",
        hint_key: None,
        min: 0.0,
        max: 3.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Switch { key: "showOnlyText", label_key: "options.sonnetShowOnlyText", hint_key: None, default: false },
    Item::Switch { key: "showGuide", label_key: "options.sonnetShowGuide", hint_key: None, default: true },
    Item::Switch {
        key: "showBackgroundMg",
        label_key: "options.sonnetShowBackgroundMg",
        hint_key: None,
        default: true,
    },
    Item::Switch { key: "showFixedGeo", label_key: "options.sonnetShowFixedGeo", hint_key: None, default: true },
    Item::Switch {
        key: "showGiantDecorativeText",
        label_key: "options.sonnetShowGiantDecorativeText",
        hint_key: None,
        default: true,
    },
    Item::Switch {
        key: "showBackgroundDecor",
        label_key: "options.sonnetShowBackgroundDecor",
        hint_key: None,
        default: true,
    },
    Item::Switch {
        key: "enableTransitions",
        label_key: "options.sonnetEnableTransitions",
        hint_key: None,
        default: true,
    },
    Item::Switch {
        key: "postProcessEnabled",
        label_key: "options.sonnetPostProcessEnabled",
        hint_key: None,
        default: false,
    },
    Item::Slider {
        key: "postProcessGrain",
        label_key: "options.sonnetPostProcessGrain",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.2,
    },
    Item::Slider {
        key: "postProcessContrast",
        label_key: "options.sonnetPostProcessContrast",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.0,
    },
    Item::Slider {
        key: "postProcessRgbShift",
        label_key: "options.sonnetPostProcessRgbShift",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.0,
    },
    Item::Slider {
        key: "postProcessHalftone",
        label_key: "options.sonnetPostProcessHalftone",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.0,
    },
    Item::Slider {
        key: "postProcessVignette",
        label_key: "options.sonnetPostProcessVignette",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.01,
        default: 0.85,
    },
    Item::Slider {
        key: "postProcessLensDistortion",
        label_key: "options.sonnetPostProcessLensDistortion",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.01,
        default: 0.3,
    },
    Item::Slider {
        key: "postProcessLensDispersion",
        label_key: "options.sonnetPostProcessLensDispersion",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.6,
    },
];
const GROUPS: [Group; 1] =
    [Group { id: "vis-sonnet", title_key: "options.sonnetSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("sonnet_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    frame: &'static str,
    camera: f32,
    motion: f32,
    mg: f32,
    only_text: bool,
    guide: bool,
    bg_mg: bool,
    fixed_geo: bool,
    giant_text: bool,
    decor: bool,
    transitions: bool,
    post: bool,
    grain: f32,
    contrast: f32,
    rgb_shift: f32,
    halftone: f32,
    vignette: f32,
}

impl Tuning {
    fn read(values: &Values) -> Self {
        let manifest = manifest();
        Self {
            frame: match values.choice(manifest, "outerFrameMode") {
                "none" => "none",
                "frame" => "frame",
                _ => "full",
            },
            camera: values.number(manifest, "cameraIntensity"),
            motion: values.number(manifest, "typographyMotion"),
            mg: values.number(manifest, "mgDensity"),
            only_text: values.flag(manifest, "showOnlyText"),
            guide: values.flag(manifest, "showGuide"),
            bg_mg: values.flag(manifest, "showBackgroundMg"),
            fixed_geo: values.flag(manifest, "showFixedGeo"),
            giant_text: values.flag(manifest, "showGiantDecorativeText"),
            decor: values.flag(manifest, "showBackgroundDecor"),
            transitions: values.flag(manifest, "enableTransitions"),
            post: values.flag(manifest, "postProcessEnabled"),
            grain: values.number(manifest, "postProcessGrain"),
            contrast: values.number(manifest, "postProcessContrast"),
            rgb_shift: values.number(manifest, "postProcessRgbShift"),
            halftone: values.number(manifest, "postProcessHalftone"),
            vignette: values.number(manifest, "postProcessVignette"),
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    paper: Rgb,
    ink: Rgb,
    accent: Rgb,
    muted: Rgb,
    dark: bool,
}

fn palette(theme: &Theme) -> Palette {
    let dark = luminance(theme.background) < 0.45;
    Palette { paper: theme.background, ink: theme.primary, accent: theme.accent, muted: theme.secondary, dark }
}

fn luminance(rgb: Rgb) -> f32 {
    (0.2126 * f32::from(rgb.r) + 0.7152 * f32::from(rgb.g) + 0.0722 * f32::from(rgb.b)) / 255.0
}

pub struct EditorialWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub x: f32,
    pub width: f32,
    pub px: f32,
}

#[derive(Default)]
pub struct EditorialRow {
    pub words: Vec<EditorialWord>,
    pub width: f32,
    pub height: f32,
}

pub struct EditorialLayout {
    pub rows: Vec<EditorialRow>,
    pub width: f32,
    pub height: f32,
    pub align: u8,
    pub hero_row: usize,
    pub hero_index: usize,
}

pub fn draw(
    scene: &Scene<'_>,
    program: &mut CachedProgram,
    layouts: &mut LayoutCache<EditorialLayout>,
    frame: &mut Frame,
    size: Size,
) {
    let tuning = Tuning::read(&scene.tuning);
    let palette = palette(scene.theme);
    let program = program.get(scene.lyrics, scene.seed);
    let Some((segment_index, segment)) = program.segment_at(scene.time) else {
        paper_background(scene, &palette, &tuning, frame, size, 0, 0.0);
        return;
    };
    let segment = segment.clone();
    let progress = ((scene.time - segment.start) / (segment.end - segment.start).max(0.1)).clamp(0.0, 1.0) as f32;
    let shot_seed = program.scene_seed(segment_index, 0x5011);
    paper_background(scene, &palette, &tuning, frame, size, shot_seed, progress);

    let active = program.active_line(&segment, scene.time, scene.lyrics);
    let active_index = active.or_else(|| scene.lyrics.line_at(scene.time)).filter(|index| {
        scene.lyrics.lines.get(*index).is_some_and(|line| line.start <= scene.time && scene.time <= line.end + 0.55)
    });
    let mut drew_line = false;
    if let Some(index) = active_index
        && let Some(line) = scene.lyrics.lines.get(index)
        && (line.start <= scene.time || segment.is_lyric())
    {
        let layout = layouts.get_or_insert(line, size, scene.font_scale, scene.layout_key(), || {
            Rc::new(build_layout(line, index, scene, size))
        });
        draw_headline(scene, line, index, &layout, &palette, &tuning, frame, size, &shot_seed);
        drew_line = !layout.rows.is_empty();
    }
    if !drew_line {
        draw_title(scene, &palette, &tuning, frame, size, &shot_seed, segment.kind, progress);
    }
    if tuning.guide {
        draw_guides(scene, &palette, &tuning, frame, size, segment_index + 1, progress);
    }
    if tuning.frame != "none" {
        draw_frame(scene, &palette, &tuning, frame, size, segment_index + 1);
    }
    if tuning.post {
        post_process(scene, &palette, &tuning, frame, size, scene.time, active_index.unwrap_or(0));
    }
    if tuning.transitions && scene.time - segment.start < 0.28 && segment_index > 0 {
        let t = ((scene.time - segment.start) / 0.28).clamp(0.0, 1.0) as f32;
        let alpha = (1.0 - t).powf(2.0) * 0.72;
        frame.fill_rectangle(Point::ORIGIN, size, color(palette.paper, alpha));
        let bar_width = size.width * (0.16 + 0.5 * t);
        frame.fill_rectangle(
            Point::new(size.width - bar_width, 0.0),
            Size::new(bar_width, size.height),
            color(palette.accent, alpha * 0.5),
        );
    }
}

fn paper_background(
    scene: &Scene<'_>,
    palette: &Palette,
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot_seed: u32,
    progress: f32,
) {
    if tuning.only_text {
        return;
    }
    let mut rng = Rng::from_number(shot_seed);
    let variant = rng.index(4);
    if tuning.contrast > 0.01 || tuning.post {
        let amount = if tuning.post { 0.05 + tuning.contrast * 0.10 } else { 0.04 };
        frame.fill_rectangle(Point::ORIGIN, size, color(palette.paper, amount));
    }
    if tuning.fixed_geo {
        match variant {
            0 => {
                // Broad diagonal colour band.
                let band = Path::new(|builder| {
                    builder.move_to(Point::new(size.width * 0.55, 0.0));
                    builder.line_to(Point::new(size.width, 0.0));
                    builder.line_to(Point::new(size.width * 0.62, size.height));
                    builder.line_to(Point::new(size.width * 0.18, size.height));
                    builder.close();
                });
                frame.fill(&band, color(palette.accent, 0.16));
                frame.stroke(&band, Stroke::default().with_width(1.2).with_color(color(palette.accent, 0.55)));
            }
            1 => {
                // Large tinted disc with a thin ring.
                let center = Point::new(
                    size.width * (0.68 + (rng.next_f32() - 0.5) * 0.1)
                        + (progress - 0.5) * size.width * 0.025 * tuning.camera,
                    size.height * 0.46,
                );
                frame.fill(&Path::circle(center, size.height * 0.33), color(palette.accent, 0.13));
                frame.stroke(
                    &Path::circle(center, size.height * 0.33),
                    Stroke::default().with_width(1.5).with_color(color(palette.accent, 0.45)),
                );
                frame.stroke(
                    &Path::circle(center, size.height * 0.43),
                    Stroke::default().with_width(1.0).with_color(color(palette.muted, 0.3)),
                );
            }
            2 => {
                // Vertical strips.
                for strip in 0..5 {
                    let x = size.width * (0.08 + strip as f32 * 0.21);
                    let height = size.height * (0.35 + rng.next_f32() * 0.5);
                    frame.fill_rectangle(
                        Point::new(x, size.height - height),
                        Size::new(size.width * 0.045, height),
                        color(palette.accent, 0.10 + strip as f32 * 0.02),
                    );
                }
            }
            _ => {
                // Wide horizontal accent bars.
                frame.fill_rectangle(
                    Point::new(0.0, size.height * 0.18),
                    Size::new(size.width, size.height * 0.035),
                    color(palette.accent, 0.14),
                );
                frame.fill_rectangle(
                    Point::new(0.0, size.height * 0.74),
                    Size::new(size.width * 0.7, size.height * 0.015),
                    color(palette.ink, 0.16),
                );
            }
        }
    }
    if tuning.bg_mg {
        let dots = (16.0 * tuning.mg).round() as usize;
        let halftone_amount = if tuning.post { 0.07 + tuning.halftone * 0.16 } else { 0.09 };
        let block_x = size.width * (0.06 + rng.next_f32() * 0.12);
        let block_y = size.height * (0.12 + rng.next_f32() * 0.16);
        for row in 0..dots {
            for col in 0..dots {
                let px = block_x + col as f32 * (size.width * 0.011);
                let py = block_y + row as f32 * (size.width * 0.011);
                let radius = (size.width * 0.0035) * (1.0 - (row + col) as f32 / (dots * 2) as f32).max(0.25);
                if rng.next_f32() < 0.25 + progress * 0.2 {
                    frame.fill(&Path::circle(Point::new(px, py), radius), color(palette.accent, halftone_amount));
                }
            }
        }
    }
    if tuning.decor {
        // A fixed cross mark and a taped label.
        let cross = Point::new(size.width * 0.91, size.height * 0.14);
        let arm = size.height * 0.018;
        frame.stroke(
            &Path::line(Point::new(cross.x - arm, cross.y), Point::new(cross.x + arm, cross.y)),
            Stroke::default().with_width(1.6).with_color(color(palette.muted, 0.55)),
        );
        frame.stroke(
            &Path::line(Point::new(cross.x, cross.y - arm), Point::new(cross.x, cross.y + arm)),
            Stroke::default().with_width(1.6).with_color(color(palette.muted, 0.55)),
        );
        let tag = iced::Rectangle::new(
            Point::new(size.width * 0.08, size.height * 0.86),
            Size::new(size.width * 0.13, size.height * 0.032),
        );
        frame.fill(&Path::rectangle(tag.position(), tag.size()), color(palette.accent, 0.8));
        frame.fill_text(Text {
            content: "LYRIC / PV".to_owned(),
            position: Point::new(tag.x + tag.width / 2.0, tag.y + tag.height / 2.0),
            color: color(if luminance(palette.accent) > 0.5 { Rgb::hex(0x151018) } else { Rgb::hex(0xfff8ef) }, 0.95),
            size: (tag.height * 0.58).into(),
            font: scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT }),
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
}

fn build_layout(line: &Line, index: usize, scene: &Scene<'_>, size: Size) -> EditorialLayout {
    let words = timed_words(line);
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let base = (size.height * 0.092).clamp(26.0, 132.0) * scene.font_scale.clamp(0.55, 2.2);
    if words.is_empty() {
        return EditorialLayout { rows: Vec::new(), width: 0.0, height: 0.0, align: 0, hero_row: 0, hero_index: 0 };
    }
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
    let seed = crate::seed::mix(crate::seed::hash(scene.seed), index as u32 + 7);
    let align = (seed % 4) as u8;
    let max_width = size.width * 0.68;
    let gap = base * 0.16;
    let mut rows: Vec<EditorialRow> = Vec::new();
    let mut current = EditorialRow { words: Vec::new(), width: 0.0, height: 0.0 };
    let mut cursor = 0.0_f32;
    let mut hero_row = 0;
    for (word_index, word) in words.iter().enumerate() {
        let text = word.text.trim();
        if text.is_empty() {
            continue;
        }
        let hero = word_index == wide;
        let px =
            if hero { base * 1.36 } else { base * (0.88 + (crate::seed::hash01(seed, word_index as u32, 5) * 0.22)) };
        let width = text_width(text, font, px).max(1.0);
        if !current.words.is_empty() && cursor + width > max_width {
            current.width = cursor - gap;
            rows.push(std::mem::take(&mut current));
            cursor = 0.0;
        }
        if hero {
            hero_row = rows.len();
        }
        current.height = current.height.max(px * 1.12);
        current.words.push(EditorialWord {
            text: text.to_owned(),
            start: word.start,
            end: word.end,
            x: cursor,
            width,
            px,
        });
        cursor += width + gap;
    }
    if !current.words.is_empty() {
        current.width = cursor - gap;
        rows.push(current);
    }
    let width = rows.iter().map(|row| row.width).fold(0.0_f32, f32::max);
    let height: f32 = rows.iter().map(|row| row.height + base * 0.22).sum::<f32>() - base * 0.22;
    let row_count = rows.len();
    EditorialLayout {
        rows,
        width,
        height: height.max(0.0),
        align,
        hero_row: hero_row.min(row_count.saturating_sub(1)),
        hero_index: wide,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_headline(
    scene: &Scene<'_>,
    line: &Line,
    index: usize,
    layout: &EditorialLayout,
    palette: &Palette,
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot_seed: &u32,
) {
    if layout.rows.is_empty() {
        return;
    }
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let next_start = scene.lyrics.lines.get(index + 1).map(|next| next.start).unwrap_or(f64::INFINITY);
    let end = line.end.min(next_start).max(line.start + 0.35);
    let exit = ((scene.time - end) / 0.32).clamp(0.0, 1.0) as f32;
    let fade = (1.0 - exit).max(0.0);
    if fade <= 0.01 {
        return;
    }
    if tuning.giant_text && !tuning.only_text {
        let giant_text = layout
            .rows
            .iter()
            .flat_map(|row| row.words.iter())
            .max_by_key(|word| word.text.chars().count())
            .map(|word| word.text.as_str())
            .unwrap_or_else(|| line.text.as_str());
        let giant_px = size.height * (0.42 + 0.08 * ((*shot_seed % 3) as f32)) * (0.7 + tuning.mg.min(1.0) * 0.3);
        let angle = ((*shot_seed % 7) as f32 - 3.0) * 0.028;
        let center = Point::new(size.width * 0.5, size.height * 0.53);
        frame.with_save(|frame| {
            frame.translate(Vector::new(center.x, center.y));
            frame.rotate(angle);
            frame.fill_text(Text {
                content: giant_text.to_owned(),
                position: Point::ORIGIN,
                color: color(palette.accent, 0.085 * fade),
                size: giant_px.into(),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
            frame.fill_text(Text {
                content: giant_text.to_owned(),
                position: Point::new(5.0, 4.0),
                color: color(palette.ink, 0.035 * fade),
                size: giant_px.into(),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
        });
    }

    let margin = (size.width - layout.width) / 2.0;
    let top = size.height * 0.44 - layout.height / 2.0;
    let enter_base = line.start - 0.26;
    let mut y = top;
    let mut global_index = 0usize;
    let shift = tuning.rgb_shift.clamp(0.0, 1.0);
    let shadow_offset = (layout.rows.first().map_or(26.0, |row| row.words.first().map_or(26.0, |word| word.px))
        * 0.075)
        * (0.4 + shift * 0.9 + if tuning.post { 0.4 } else { 0.0 });
    for (row_index, row) in layout.rows.iter().enumerate() {
        let row_x = match layout.align {
            0 => size.width / 2.0 - row.width / 2.0,
            1 => margin,
            2 => margin + layout.width - row.width,
            _ => margin + if row_index % 2 == 0 { 0.0 } else { layout.width - row.width },
        };
        for word in &row.words {
            let word_global = global_index;
            global_index += 1;
            let local_enter = enter_base + word_global as f64 * 0.045 * f64::from(tuning.motion);
            let appear = pop(((scene.time - local_enter) / 0.30).clamp(0.0, 1.0)) as f32;
            if appear <= 0.01 {
                continue;
            }
            let center = Point::new(row_x + word.x + word.width / 2.0, y + row.height / 2.0);
            let current = scene.time >= word.start && scene.time < word.end;
            let sung = scene.time >= word.end;
            let rgb = if current {
                palette.accent
            } else if sung {
                palette.ink
            } else {
                palette.muted
            };
            let alpha = if current {
                1.0
            } else if sung {
                0.94
            } else {
                0.62
            };
            let scale = appear * (1.0 + if current { 0.03 * tuning.motion } else { 0.0 });
            let y_jitter = exit * word.px * 0.55;
            frame.with_save(|frame| {
                frame.translate(Vector::new(center.x, center.y - y_jitter));
                frame.rotate(
                    ((crate::seed::hash01(*shot_seed, word_global as u32, 17) - 0.5) * 0.05)
                        * if current { 1.0 } else { 0.3 }
                        * tuning.motion,
                );
                frame.scale(scale);
                if shadow_offset > 0.2 && !tuning.only_text {
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: Point::new(shadow_offset, shadow_offset),
                        color: color(palette.accent, 0.32 * fade * if tuning.post { 0.6 + shift * 0.4 } else { 0.7 }),
                        size: word.px.into(),
                        font,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: iced::widget::text::Shaping::Advanced,
                        ..Text::default()
                    });
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: Point::new(-shadow_offset * 0.35, 0.0),
                        color: color(palette.muted, 0.16 * fade),
                        size: word.px.into(),
                        font,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: iced::widget::text::Shaping::Advanced,
                        ..Text::default()
                    });
                } else {
                    // Keep a small hard shadow even with post-processing off.
                    let offset = (word.px * 0.035).max(2.0);
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: Point::new(offset, offset),
                        color: color(palette.accent, 0.30 * fade),
                        size: word.px.into(),
                        font,
                        align_x: iced::widget::text::Alignment::Center,
                        align_y: Vertical::Center,
                        shaping: iced::widget::text::Shaping::Advanced,
                        ..Text::default()
                    });
                }
                frame.fill_text(Text {
                    content: word.text.clone(),
                    position: Point::ORIGIN,
                    color: color(rgb, alpha * fade),
                    size: word.px.into(),
                    font,
                    align_x: iced::widget::text::Alignment::Center,
                    align_y: Vertical::Center,
                    shaping: iced::widget::text::Shaping::Advanced,
                    ..Text::default()
                });
                if current {
                    let underline_y = row.height / 2.0 + 3.0;
                    frame.fill_rectangle(
                        Point::new(-word.width / 2.0, underline_y),
                        Size::new(word.width, (word.px * 0.055).max(2.0)),
                        color(palette.accent, 0.9 * fade),
                    );
                }
            });
        }
        y += row.height + layout.rows.first().map_or(30.0, |row| row.height * 0.22);
    }
    let _ = index;
}

fn draw_title(
    scene: &Scene<'_>,
    palette: &Palette,
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot_seed: &u32,
    kind: SegmentKind,
    progress: f32,
) {
    let title = if scene.title.trim().is_empty() { "商籁" } else { scene.title.trim() };
    let artist = scene.artist.trim();
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let px = (size.height * 0.115).clamp(34.0, 170.0) * scene.font_scale.clamp(0.55, 2.2);
    let center = Point::new(size.width / 2.0, size.height * 0.43);
    let appear = pop(((scene.time.min(progress as f64 * 10.0)) / 0.6).clamp(0.0, 1.0)) as f32;
    if tuning.giant_text {
        let giant_px = size.height * 0.62;
        frame.fill_text(Text {
            content: if artist.is_empty() { "SONNET".to_owned() } else { artist.to_uppercase() },
            position: Point::new(size.width * 0.5, size.height * 0.56),
            color: color(palette.accent, 0.075),
            size: giant_px.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
    let offset = px * 0.08;
    let tilt = ((*shot_seed % 5) as f32 - 2.0) * 0.012;
    frame.with_save(|frame| {
        frame.translate(Vector::new(center.x, center.y));
        frame.rotate(tilt);
        frame.scale(appear.max(0.01));
        frame.fill_text(Text {
            content: title.to_owned(),
            position: Point::new(offset, offset),
            color: color(palette.accent, 0.65),
            size: px.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
        frame.fill_text(Text {
            content: title.to_owned(),
            position: Point::ORIGIN,
            color: color(palette.ink, 0.96),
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
                position: Point::new(0.0, px * 0.92),
                color: color(palette.muted, 0.92),
                size: (px * 0.21).into(),
                font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
                align_x: iced::widget::text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
        }
    });
    let label = match kind {
        SegmentKind::Intro => "INTRO",
        SegmentKind::Instrumental => "INTERLUDE",
        SegmentKind::Outro => "OUTRO",
        SegmentKind::Paragraph(_) => "SCENE",
    };
    frame.fill_text(Text {
        content: format!("— {label} —"),
        position: Point::new(size.width / 2.0, center.y - px * 0.72),
        color: color(palette.accent, 0.8),
        size: (px * 0.15).into(),
        font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
}

fn draw_guides(
    scene: &Scene<'_>,
    palette: &Palette,
    _tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot: usize,
    progress: f32,
) {
    let stroke = Stroke::default().with_width(1.0).with_color(color(palette.muted, 0.26));
    let inset = size.width.min(size.height) * 0.055;
    for column in 1..4 {
        let x = size.width * column as f32 / 4.0;
        frame.stroke(&Path::line(Point::new(x, inset), Point::new(x, size.height - inset)), stroke);
    }
    frame.stroke(
        &Path::line(Point::new(inset, size.height * 0.5), Point::new(size.width - inset, size.height * 0.5)),
        stroke,
    );
    // Registration tick near the left edge moves with playback.
    let lane = Point::new(inset * 0.5, size.height * (0.16 + progress * 0.68));
    frame.fill(&Path::circle(lane, 3.0), color(palette.accent, 0.8));
    frame.fill_text(Text {
        content: format!("SHOT {shot:02}"),
        position: Point::new(size.width - inset, inset * 0.8),
        color: color(palette.muted, 0.75),
        size: (size.height * 0.013).clamp(9.0, 15.0).into(),
        font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Right,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    frame.fill_text(Text {
        content: "商籁 / SONNET".to_owned(),
        position: Point::new(inset, inset * 0.8),
        color: color(palette.muted, 0.75),
        size: (size.height * 0.013).clamp(9.0, 15.0).into(),
        font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Left,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
}

fn draw_frame(scene: &Scene<'_>, palette: &Palette, tuning: &Tuning, frame: &mut Frame, size: Size, shot: usize) {
    let inset = size.width.min(size.height) * 0.034;
    let ink = color(palette.ink, if tuning.frame == "full" { 0.72 } else { 0.42 });
    let stroke = Stroke::default().with_width(if tuning.frame == "full" { 1.6 } else { 1.0 }).with_color(ink);
    let arm = size.width.min(size.height) * 0.055;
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
    if tuning.frame == "full" {
        frame.stroke(
            &Path::rectangle(
                Point::new(inset * 1.55, inset * 1.55),
                Size::new(size.width - inset * 3.1, size.height - inset * 3.1),
            ),
            Stroke::default().with_width(0.8).with_color(color(palette.muted, 0.24)),
        );
        let marker = iced::Rectangle::new(
            Point::new(size.width - inset - 78.0, size.height - inset - 25.0),
            Size::new(68.0, 17.0),
        );
        frame.fill(&Path::rectangle(marker.position(), marker.size()), color(palette.accent, 0.82));
        frame.fill_text(Text {
            content: format!("{shot:03} / PV"),
            position: Point::new(marker.x + marker.width / 2.0, marker.y + marker.height / 2.0),
            color: color(if luminance(palette.accent) > 0.5 { Rgb::hex(0x171219) } else { Rgb::hex(0xfff8f0) }, 0.96),
            size: 11.0.into(),
            font: scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT }),
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
}

fn post_process(
    scene: &Scene<'_>,
    palette: &Palette,
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    time: f64,
    line_index: usize,
) {
    if tuning.vignette > 0.01 {
        let bands = 14;
        for band in 0..bands {
            let t = band as f32 / bands as f32;
            let alpha = (t * t) * 0.34 * tuning.vignette.min(2.0) * 0.5;
            let depth = size.height * 0.22 * (1.0 - t);
            frame.fill_rectangle(
                Point::new(0.0, 0.0),
                Size::new(size.width, depth * 0.22),
                color(Rgb::hex(0x000000), alpha),
            );
            frame.fill_rectangle(
                Point::new(0.0, size.height - depth * 0.22),
                Size::new(size.width, depth * 0.22),
                color(Rgb::hex(0x000000), alpha),
            );
            frame.fill_rectangle(
                Point::new(0.0, 0.0),
                Size::new(size.width * 0.10 * (1.0 - t), size.height),
                color(Rgb::hex(0x000000), alpha * 0.65),
            );
            frame.fill_rectangle(
                Point::new(size.width - size.width * 0.10 * (1.0 - t), 0.0),
                Size::new(size.width * 0.10 * (1.0 - t), size.height),
                color(Rgb::hex(0x000000), alpha * 0.65),
            );
        }
    }
    if tuning.grain > 0.01 {
        let tick = (time * 6.0).floor() as u32;
        let count = (220.0 * tuning.grain).round() as usize;
        let mut rng = Rng::from_number(crate::seed::hash(&format!("{}-{tick}-{line_index}", scene.seed)));
        let tint = if palette.dark { Rgb::hex(0xffffff) } else { Rgb::hex(0x000000) };
        for _ in 0..count {
            let x = rng.next_f32() * size.width;
            let y = rng.next_f32() * size.height;
            let alpha = 0.035 + rng.next_f32() * 0.08 * tuning.grain;
            frame.fill_rectangle(Point::new(x, y), Size::new(1.4, 1.4), color(tint, alpha));
        }
    }
    if tuning.halftone > 0.01 {
        let spacing = size.width.min(size.height) * 0.024;
        let cols = (size.width * 0.18 / spacing).round().max(1.0) as usize;
        let rows = (size.height * 0.35 / spacing).round().max(1.0) as usize;
        for row in 0..rows {
            for col in 0..cols {
                let px = 12.0 + col as f32 * spacing;
                let py = size.height * 0.55 + row as f32 * spacing;
                let radius = spacing * 0.14 * (1.0 - row as f32 / rows as f32);
                frame.fill(&Path::circle(Point::new(px, py), radius), color(palette.accent, 0.22 * tuning.halftone));
            }
        }
    }
    let _ = hash01;
}

#[cfg(test)]
mod tests {
    use super::*;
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
            style: crate::Style::Sonnet,
            lyrics,
            time: 2.0,
            theme: theme(),
            daylight: false,
            smart_beat: folia_core::SmartBeat::default(),
            paused: false,
            font_scale: 1.0,
            seed: "sonnet-test",
            stage: None,
            tuning: Values::default(),
            backdrop: true,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            portrait: None,
            preview: false,
            audio,
        }
    }

    #[test]
    fn layout_wraps_with_a_hero_word_and_stays_in_bounds() {
        let lyrics = Lyrics::default();
        let audio = folia_core::AudioFrame::default();
        let scene = scene(&lyrics, &audio);
        let line = Line {
            text: "a very long editorial headline with a remarkably long word elsewhere".to_owned(),
            start: 0.5,
            end: 4.0,
            ..Line::default()
        };
        let layout = build_layout(&line, 0, &scene, Size::new(1280.0, 720.0));
        assert!(layout.rows.len() >= 2);
        assert!(layout.height > 0.0);
        assert!(layout.width <= 1280.0 * 0.68 + 0.5 || layout.rows.iter().any(|row| row.words.len() == 1));
    }

    #[test]
    fn empty_line_builds_no_rows() {
        let lyrics = Lyrics::default();
        let audio = folia_core::AudioFrame::default();
        let scene = scene(&lyrics, &audio);
        let layout = build_layout(&Line::default(), 0, &scene, Size::new(1280.0, 720.0));
        assert!(layout.rows.is_empty());
        assert_eq!(layout.height, 0.0);
    }
}
