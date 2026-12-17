// Tempera (凝彩): deterministic block-composition lyric PV. Colour slabs, cut paper fields,
// outlined type and editorial marks cut between shots without dissolves.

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

const COLOR_MODES: [Choice; 3] = [
    Choice { value: "duo", label_key: "options.temperaColorModeDuo", requires: None },
    Choice { value: "mono", label_key: "options.temperaColorModeMono", requires: None },
    Choice { value: "gradient", label_key: "options.temperaColorModeGradient", requires: None },
];
const ITEMS: [Item; 16] = [
    Item::Select {
        key: "colorMode",
        label_key: "options.temperaColorMode",
        hint_key: None,
        options: &COLOR_MODES,
        default: "duo",
    },
    Item::Slider {
        key: "cameraIntensity",
        label_key: "options.temperaCameraIntensity",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "glyphMotion",
        label_key: "options.temperaGlyphMotion",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "glyphSettleStretch",
        label_key: "options.temperaGlyphSettleStretch",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.5,
    },
    Item::Switch {
        key: "wholeLineLyrics",
        label_key: "options.temperaWholeLineLyrics",
        hint_key: None,
        default: false,
    },
    Item::Slider {
        key: "depthOfField",
        label_key: "options.temperaDepthOfField",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "depthPan",
        label_key: "options.temperaDepthPan",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "glyphDepth",
        label_key: "options.temperaGlyphDepth",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Switch { key: "textInversion", label_key: "options.temperaTextInversion", hint_key: None, default: true },
    Item::Switch { key: "showBlocks", label_key: "options.temperaShowBlocks", hint_key: None, default: true },
    Item::Switch { key: "showDecor", label_key: "options.temperaShowDecor", hint_key: None, default: true },
    Item::Switch { key: "showCornerMarks", label_key: "options.temperaShowCornerMarks", hint_key: None, default: true },
    Item::Switch {
        key: "enableTransitions",
        label_key: "options.temperaEnableTransitions",
        hint_key: None,
        default: true,
    },
    Item::Switch {
        key: "postProcessEnabled",
        label_key: "options.temperaPostProcessEnabled",
        hint_key: None,
        default: true,
    },
    Item::Slider {
        key: "postProcessGrain",
        label_key: "options.temperaPostProcessGrain",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.2,
    },
    Item::Slider {
        key: "postProcessVignette",
        label_key: "options.temperaPostProcessVignette",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.01,
        default: 0.7,
    },
];
const GROUPS: [Group; 1] =
    [Group { id: "vis-tempera", title_key: "options.temperaSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("tempera_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    color_mode: &'static str,
    motion: f32,
    settle: f32,
    whole_line: bool,
    depth_pan: f32,
    glyph_depth: f32,
    inversion: bool,
    blocks: bool,
    decor: bool,
    corners: bool,
    transitions: bool,
    post: bool,
    grain: f32,
    vignette: f32,
}

impl Tuning {
    fn read(values: &Values) -> Self {
        let manifest = manifest();
        Self {
            color_mode: match values.choice(manifest, "colorMode") {
                "mono" => "mono",
                "gradient" => "gradient",
                _ => "duo",
            },
            motion: values.number(manifest, "glyphMotion"),
            settle: values.number(manifest, "glyphSettleStretch"),
            whole_line: values.flag(manifest, "wholeLineLyrics"),
            depth_pan: values.number(manifest, "depthPan"),
            glyph_depth: values.number(manifest, "glyphDepth"),
            inversion: values.flag(manifest, "textInversion"),
            blocks: values.flag(manifest, "showBlocks"),
            decor: values.flag(manifest, "showDecor"),
            corners: values.flag(manifest, "showCornerMarks"),
            transitions: values.flag(manifest, "enableTransitions"),
            post: values.flag(manifest, "postProcessEnabled"),
            grain: values.number(manifest, "postProcessGrain"),
            vignette: values.number(manifest, "postProcessVignette"),
        }
    }
}

fn luminance(rgb: Rgb) -> f32 {
    (0.2126 * f32::from(rgb.r) + 0.7152 * f32::from(rgb.g) + 0.0722 * f32::from(rgb.b)) / 255.0
}

fn contrast(block: Rgb) -> Rgb {
    if luminance(block) > 0.5 { Rgb::hex(0x17121b) } else { Rgb::hex(0xfffaf2) }
}

fn palette(theme: &Theme, mode: &str) -> Vec<Rgb> {
    let accent = theme.accent;
    let secondary = theme.secondary;
    let primary = theme.primary;
    let paper = theme.background;
    match mode {
        "mono" => vec![primary, primary.mix(paper, 0.32), accent, secondary, secondary.mix(paper, 0.4)],
        "gradient" => {
            let anchors =
                [Rgb::hex(0xff5d8f), Rgb::hex(0xffc857), Rgb::hex(0x5ad1e6), Rgb::hex(0xb388ff), Rgb::hex(0x7ce0b0)];
            let mut out = Vec::new();
            for index in 0..10 {
                let t = index as f32 / 9.0;
                let pos = t * (anchors.len() - 1) as f32;
                let base = anchors[pos.floor() as usize]
                    .mix(anchors[(pos.ceil() as usize).min(anchors.len() - 1)], pos.fract());
                out.push(base.mix(accent, 0.38));
            }
            out
        }
        _ => vec![
            accent.mix(Rgb::hex(0xff6b8b), 0.52),
            accent.mix(Rgb::hex(0xffd166), 0.45),
            secondary.mix(Rgb::hex(0x67d5e8), 0.5),
            accent.mix(Rgb::hex(0xb99bff), 0.48),
            secondary.mix(Rgb::hex(0xff8a5c), 0.5),
        ],
    }
}

pub struct TemperaWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub x: f32,
    pub width: f32,
    pub row: usize,
    pub index: usize,
}

pub struct TemperaLayout {
    pub words: Vec<TemperaWord>,
    pub rows: Vec<f32>,
    pub px: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub gap: f32,
    pub row_height: f32,
    pub align: u8,
    pub total_height: f32,
    pub widest: f32,
}

pub fn draw(
    scene: &Scene<'_>,
    program: &mut CachedProgram,
    layouts: &mut LayoutCache<TemperaLayout>,
    frame: &mut Frame,
    size: Size,
) {
    let tuning = Tuning::read(&scene.tuning);
    let colors = palette(scene.theme, tuning.color_mode);
    let program = program.get(scene.lyrics, scene.seed);
    let Some((segment_index, segment)) = program.segment_at(scene.time) else {
        return;
    };
    let segment = segment.clone();
    let progress = ((scene.time - segment.start) / (segment.end - segment.start).max(0.1)).clamp(0.0, 1.0) as f32;
    let shot_seed = program.scene_seed(segment_index, 0x7e3a);
    composition(scene, &colors, &tuning, frame, size, shot_seed, segment.kind, progress);
    let active = program.active_line(&segment, scene.time, scene.lyrics);
    let active_index = active.or_else(|| scene.lyrics.line_at(scene.time)).filter(|index| {
        scene.lyrics.lines.get(*index).is_some_and(|line| line.start <= scene.time && scene.time <= line.end + 0.6)
    });
    let mut drew = false;
    if let Some(index) = active_index
        && let Some(line) = scene.lyrics.lines.get(index)
        && (line.start <= scene.time || segment.is_lyric())
    {
        let layout = layouts.get_or_insert(line, size, scene.font_scale, scene.layout_key(), || {
            Rc::new(build_layout(line, index, scene, size, tuning))
        });
        draw_line(scene, line, index, &layout, &colors, &tuning, frame, size, shot_seed);
        drew = !layout.words.is_empty();
    }
    if !drew {
        poster_card(scene, &colors, &tuning, frame, size, shot_seed, segment.kind, progress);
    }
    if tuning.decor {
        marginalia(scene, &colors, &tuning, frame, size, shot_seed, segment_index, progress);
    }
    if tuning.corners {
        corner_marks(scene, frame, size, colors.first().copied().unwrap_or(scene.theme.accent), segment_index + 1);
    }
    if tuning.post {
        post(scene, &colors, &tuning, frame, size);
    }
    if tuning.transitions && scene.time - segment.start < 0.3 && segment_index > 0 {
        let t = ((scene.time - segment.start) / 0.3).clamp(0.0, 1.0) as f32;
        let index = (shot_seed as usize) % colors.len().max(1);
        let rgb = colors.get(index).copied().unwrap_or(scene.theme.accent);
        let width = size.width * (1.0 - t).powf(1.7);
        let from_left = shot_seed % 2 == 0;
        let x = if from_left { 0.0 } else { size.width - width };
        frame.fill_rectangle(Point::new(x, 0.0), Size::new(width, size.height), color(rgb, 0.9));
    }
}

fn composition(
    scene: &Scene<'_>,
    colors: &[Rgb],
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot_seed: u32,
    kind: SegmentKind,
    progress: f32,
) {
    if colors.is_empty() {
        return;
    }
    let mut rng = Rng::from_number(shot_seed);
    let motif = rng.index(8);
    let strength = if kind.is_chorus() {
        0.30
    } else if matches!(kind, SegmentKind::Intro | SegmentKind::Outro) {
        0.16
    } else {
        0.22
    };
    let pick = |rng: &mut Rng| colors[rng.index(colors.len())];
    match motif {
        0 => {
            let first = pick(&mut rng);
            let second = pick(&mut rng);
            frame.fill_rectangle(Point::ORIGIN, Size::new(size.width, size.height * 0.52), color(first, strength));
            frame.fill_rectangle(
                Point::new(0.0, size.height * 0.52),
                Size::new(size.width, size.height * 0.48),
                color(second, strength * 0.8),
            );
            frame.stroke(
                &Path::line(Point::new(0.0, size.height * 0.52), Point::new(size.width, size.height * 0.52)),
                Stroke::default().with_width(2.0).with_color(color(contrast(first), 0.4)),
            );
        }
        1 => {
            let a = pick(&mut rng);
            let b = pick(&mut rng);
            let half = Size::new(size.width / 2.0, size.height / 2.0);
            frame.fill_rectangle(Point::ORIGIN, half, color(a, strength));
            frame.fill_rectangle(Point::new(size.width / 2.0, size.height / 2.0), half, color(b, strength));
            frame.fill_rectangle(
                Point::new(size.width / 2.0, 0.0),
                Size::new(2.0, size.height),
                color(scene.theme.primary, 0.22),
            );
            frame.fill_rectangle(
                Point::new(0.0, size.height / 2.0),
                Size::new(size.width, 2.0),
                color(scene.theme.primary, 0.22),
            );
        }
        2 => {
            let bands = 5;
            let mut y = 0.0;
            for band in 0..bands {
                let h = size.height * (0.10 + rng.next_f32() * 0.18);
                if y + h > size.height {
                    break;
                }
                let rgb = pick(&mut rng);
                let drift =
                    ((progress * 0.3 + band as f32 * 0.1).sin() * size.width * 0.04) * tuning.depth_pan.min(2.0);
                frame.fill_rectangle(Point::new(drift, y), Size::new(size.width, h), color(rgb, strength * 0.82));
                y += h;
            }
        }
        3 => {
            let rgb = pick(&mut rng);
            let center =
                Point::new(size.width * (0.3 + rng.next_f32() * 0.45), size.height * (0.28 + rng.next_f32() * 0.4));
            let radius = size.height * (0.22 + rng.next_f32() * 0.16);
            frame.fill(&Path::circle(center, radius), color(rgb, strength));
            frame.stroke(&Path::circle(center, radius), Stroke::default().with_width(2.0).with_color(color(rgb, 0.65)));
            frame.stroke(
                &Path::circle(center, radius * 1.45),
                Stroke::default().with_width(1.0).with_color(color(scene.theme.primary, 0.24)),
            );
        }
        4 => {
            let a = pick(&mut rng);
            let b = pick(&mut rng);
            let first = Path::new(|builder| {
                builder.move_to(Point::ORIGIN);
                builder.line_to(Point::new(size.width * 0.46, 0.0));
                builder.line_to(Point::new(0.0, size.height * 0.55));
                builder.close();
            });
            let second = Path::new(|builder| {
                builder.move_to(Point::new(size.width, size.height));
                builder.line_to(Point::new(size.width * 0.55, size.height));
                builder.line_to(Point::new(size.width, size.height * 0.42));
                builder.close();
            });
            let offset = (progress * 0.08).sin() * size.height * 0.025 * tuning.depth_pan.max(0.2);
            frame.with_save(|frame| {
                frame.translate(Vector::new(0.0, offset));
                frame.fill(&first, color(a, strength * 1.05));
            });
            frame.with_save(|frame| {
                frame.translate(Vector::new(0.0, -offset * 0.6));
                frame.fill(&second, color(b, strength * 0.95));
            });
        }
        5 => {
            let rgb = pick(&mut rng);
            let rect_size = Size::new(size.width * 0.66, size.height * 0.58);
            let center = Point::new(size.width * (0.38 + progress * 0.12), size.height * 0.5);
            frame.with_save(|frame| {
                frame.translate(Vector::new(center.x, center.y));
                frame.rotate(-0.11 + progress * 0.05);
                let rect = iced::Rectangle::new(Point::new(-rect_size.width / 2.0, -rect_size.height / 2.0), rect_size);
                frame.fill(&Path::rectangle(rect.position(), rect.size()), color(rgb, strength * 0.75));
                frame.stroke(
                    &Path::rectangle(rect.position(), rect.size()),
                    Stroke::default().with_width(2.2).with_color(color(rgb, 0.95)),
                );
                let inner = iced::Rectangle::new(
                    Point::new(rect.x + 14.0, rect.y + 14.0),
                    Size::new(rect.width - 28.0, rect.height - 28.0),
                );
                frame.stroke(
                    &Path::rectangle(inner.position(), inner.size()),
                    Stroke::default().with_width(1.0).with_color(color(scene.theme.primary, 0.35)),
                );
            });
        }
        6 => {
            let rgb = pick(&mut rng);
            let spacing = size.width.min(size.height) * 0.028;
            let start_x = size.width * (0.06 + rng.next_f32() * 0.45);
            let start_y = size.height * (0.10 + rng.next_f32() * 0.4);
            let cols = (size.width * 0.34 / spacing).round() as usize;
            let rows = (size.height * 0.36 / spacing).round() as usize;
            for row in 0..rows {
                for col in 0..cols {
                    let fade = 1.0 - (row as f32 / rows as f32) * 0.8;
                    let radius = spacing * 0.26 * fade * (0.7 + progress * 0.3);
                    let px = start_x + col as f32 * spacing;
                    let py = start_y + row as f32 * spacing;
                    if px < size.width && py < size.height {
                        frame.fill(&Path::circle(Point::new(px, py), radius.max(0.8)), color(rgb, strength * 0.9));
                    }
                }
            }
        }
        _ => {
            let rgb = pick(&mut rng);
            let second = pick(&mut rng);
            let slab = Size::new(size.width * 0.7, size.height * 1.2);
            let center = Point::new(size.width * (0.58 - progress * 0.06), size.height * 0.44);
            frame.with_save(|frame| {
                frame.translate(Vector::new(center.x, center.y));
                frame.rotate(0.17);
                frame.fill(
                    &Path::rectangle(Point::new(-slab.width / 2.0, -slab.height / 2.0), slab),
                    color(rgb, strength * 0.9),
                );
            });
            frame.fill_rectangle(
                Point::new(0.0, size.height * 0.78),
                Size::new(size.width, size.height * 0.22),
                color(second, strength * 0.55),
            );
        }
    }
    // Giant watermark word or glyph behind the composition.
    let watermark =
        if scene.title.trim().is_empty() { "彩".to_owned() } else { scene.title.chars().take(2).collect() };
    let angle = ((shot_seed % 7) as f32 - 3.0) * 0.05;
    let px = size.height * 0.40;
    frame.with_save(|frame| {
        frame.translate(Vector::new(size.width * 0.5, size.height * 0.5));
        frame.rotate(angle);
        frame.fill_text(Text {
            content: watermark,
            position: Point::ORIGIN,
            color: color(contrast(pick(&mut rng)), 0.05),
            size: px.into(),
            font: scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT }),
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    });
}

fn build_layout(line: &Line, index: usize, scene: &Scene<'_>, size: Size, tuning: Tuning) -> TemperaLayout {
    let words = timed_words(line);
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let mut px = (size.height * 0.088).clamp(26.0, 130.0) * scene.font_scale.clamp(0.55, 2.2);
    if tuning.whole_line {
        px *= 0.82;
    }
    let seed = crate::seed::mix(crate::seed::hash(scene.seed), index as u32 + 19);
    let align = (seed % 5) as u8;
    let max_width = size.width * 0.70;
    for _ in 0..8 {
        let pad_x = px * 0.17;
        let pad_y = px * 0.075;
        let gap = px * 0.10;
        let row_height = px + pad_y * 2.0 + px * 0.20;
        let mut words_out = Vec::new();
        let mut rows: Vec<f32> = Vec::new();
        let mut current = 0.0_f32;
        let mut row = 0usize;
        let mut widest = 0.0_f32;
        let mut block_index = 0usize;
        for word in &words {
            let text = word.text.trim();
            if text.is_empty() {
                continue;
            }
            let block_width = text_width(text, font, px) + pad_x * 2.0;
            if !words_out.is_empty() && current + block_width > max_width && row < 4 {
                rows.push(current - gap);
                widest = widest.max(current - gap);
                row += 1;
                current = 0.0;
            }
            words_out.push(TemperaWord {
                text: text.to_owned(),
                start: word.start,
                end: word.end,
                x: current,
                width: block_width,
                row,
                index: block_index,
            });
            block_index += 1;
            current += block_width + gap;
            widest = widest.max(current - gap);
        }
        if !words_out.is_empty() {
            rows.push(current - gap);
        }
        if rows.len() <= 4 || px <= 14.0 {
            let total_height = rows.len() as f32 * row_height - row_height + (px + pad_y * 2.0);
            return TemperaLayout {
                words: words_out,
                rows,
                px,
                pad_x,
                pad_y,
                gap,
                row_height,
                align,
                total_height,
                widest,
            };
        }
        px *= 0.86;
    }
    TemperaLayout {
        words: Vec::new(),
        rows: Vec::new(),
        px,
        pad_x: 0.0,
        pad_y: 0.0,
        gap: 0.0,
        row_height: 0.0,
        align,
        total_height: 0.0,
        widest: 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_line(
    scene: &Scene<'_>,
    line: &Line,
    index: usize,
    layout: &TemperaLayout,
    colors: &[Rgb],
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot_seed: u32,
) {
    if layout.words.is_empty() || colors.is_empty() {
        return;
    }
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let next_start = scene.lyrics.lines.get(index + 1).map(|next| next.start).unwrap_or(f64::INFINITY);
    let end = line.end.min(next_start).max(line.start + 0.35);
    let exit = ((scene.time - end) / 0.30).clamp(0.0, 1.0) as f32;
    let fade = (1.0 - exit).max(0.0);
    if fade <= 0.01 {
        return;
    }
    let top = size.height * 0.44 - layout.total_height / 2.0;
    let left = (size.width - layout.widest) / 2.0;
    let flow = ((shot_seed % 9) as f32 - 4.0) * 0.42;
    let flow_offset = Vector::new(flow.cos(), flow.sin());
    let mut y = top;
    for (row_index, row_width) in layout.rows.iter().enumerate() {
        let row_left = match layout.align {
            0 => size.width / 2.0 - row_width / 2.0,
            1 => left,
            2 => left + layout.widest - row_width,
            3 => left + if row_index % 2 == 0 { 0.0 } else { layout.widest - row_width },
            _ => left + row_index as f32 * layout.px * 0.18,
        };
        let row_words: Vec<&TemperaWord> = layout.words.iter().filter(|word| word.row == row_index).collect();
        for word in row_words {
            let local_enter = line.start - 0.24 + word.index as f64 * 0.045 * f64::from(tuning.motion);
            let appear = pop(((scene.time - local_enter) / 0.34).clamp(0.0, 1.0)) as f32;
            if appear <= 0.01 {
                continue;
            }
            let current = scene.time >= word.start && scene.time < word.end;
            let sung = scene.time >= word.end;
            let sway =
                ((word.index % 2) as f32 * 2.0 - 1.0) * layout.px * 0.09 * if layout.align == 3 { 1.0 } else { 0.0 };
            let slide = (1.0 - appear) * size.height * 0.28;
            let exit_slide = exit * size.height * 0.34;
            let center = Point::new(
                row_left + word.x + word.width / 2.0 - flow_offset.x * (slide + exit_slide),
                y + layout.row_height / 2.0 + sway - flow_offset.y * (slide + exit_slide),
            );
            let block_rgb = colors[(word.index + index * 3 + (shot_seed as usize % 3)) % colors.len()];
            let invert = tuning.inversion && word.index % 3 == 2;
            let outlined = word.index % 6 == 5 && !invert;
            let fill = if invert { contrast(block_rgb) } else { block_rgb };
            let text_rgb = if invert {
                block_rgb
            } else if outlined {
                contrast(block_rgb).mix(scene.theme.primary, 0.45)
            } else {
                contrast(block_rgb)
            };
            let pulse = if current {
                let progress = ((scene.time - word.start) / (word.end - word.start).max(0.08)).clamp(0.0, 1.0) as f32;
                1.0 + 0.035 * (progress * std::f32::consts::PI).sin() * tuning.motion
            } else {
                1.0
            };
            let rotation =
                (hash01(shot_seed, word.index as u32, 23) - 0.5) * 0.08 * tuning.motion + (1.0 - appear) * flow * 0.25;
            let alpha = (if current || sung { 1.0 } else { 0.9 }) * fade;
            frame.with_save(|frame| {
                frame.translate(Vector::new(center.x, center.y));
                frame.rotate(rotation);
                frame.scale_nonuniform(Vector::new(
                    appear * pulse * (1.0 + (1.0 - appear).max(0.0) * tuning.settle * 0.5),
                    appear * pulse,
                ));
                let rect = iced::Rectangle::new(
                    Point::new(-word.width / 2.0, -(layout.px / 2.0 + layout.pad_y)),
                    Size::new(word.width, layout.px + layout.pad_y * 2.0),
                );
                if tuning.blocks {
                    if tuning.post {
                        let shadow = if contrasted_shift(shot_seed, word.index) { -1.0 } else { 1.0 };
                        let offset = (layout.px * 0.045).max(2.0);
                        frame.fill(
                            &Path::rectangle(Point::new(rect.x + offset * shadow, rect.y + offset), rect.size()),
                            color(colors[(word.index + 2) % colors.len()], 0.55 * alpha),
                        );
                    }
                    if outlined {
                        frame.fill(
                            &Path::rectangle(rect.position(), rect.size()),
                            color(scene.theme.background, 0.18 * alpha),
                        );
                        frame.stroke(
                            &Path::rectangle(rect.position(), rect.size()),
                            Stroke::default().with_width((layout.px * 0.035).max(1.5)).with_color(color(fill, alpha)),
                        );
                    } else {
                        frame.fill(&Path::rectangle(rect.position(), rect.size()), color(fill, alpha));
                        // A thin inner rule gives the cut-panel feel on every block.
                        frame.stroke(
                            &Path::rectangle(
                                Point::new(rect.x + 4.0, rect.y + 4.0),
                                Size::new((rect.width - 8.0).max(1.0), (rect.height - 8.0).max(1.0)),
                            ),
                            Stroke::default().with_width(1.0).with_color(color(contrast(fill), 0.22 * alpha)),
                        );
                    }
                } else {
                    let shadow = (layout.px * 0.04).max(2.0);
                    frame.fill_text(Text {
                        content: word.text.clone(),
                        position: Point::new(shadow, shadow),
                        color: color(scene.theme.accent, 0.55 * alpha),
                        size: layout.px.into(),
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
                    color: color(
                        if tuning.blocks {
                            text_rgb
                        } else if current {
                            scene.theme.accent
                        } else {
                            scene.theme.primary
                        },
                        alpha,
                    ),
                    size: layout.px.into(),
                    font,
                    align_x: iced::widget::text::Alignment::Center,
                    align_y: Vertical::Center,
                    shaping: iced::widget::text::Shaping::Advanced,
                    ..Text::default()
                });
                if current && tuning.blocks {
                    let marker = layout.px * 0.11;
                    let corner =
                        Point::new(-word.width / 2.0 - marker, -(layout.px / 2.0 + layout.pad_y) - marker * 0.3);
                    frame.fill(&Path::circle(corner, marker * 0.45), color(scene.theme.accent, 0.95 * alpha));
                }
            });
            let _ = sung;
        }
        y += layout.row_height;
    }
}

fn contrasted_shift(seed: u32, index: usize) -> bool {
    (seed.wrapping_add(index as u32) & 1) == 0
}

fn poster_card(
    scene: &Scene<'_>,
    colors: &[Rgb],
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot_seed: u32,
    kind: SegmentKind,
    progress: f32,
) {
    let title = if scene.title.trim().is_empty() { "凝彩" } else { scene.title.trim() };
    let artist = scene.artist.trim();
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let first = colors.get((shot_seed as usize) % colors.len().max(1)).copied().unwrap_or(scene.theme.accent);
    let second = colors.get(((shot_seed as usize) + 2) % colors.len().max(1)).copied().unwrap_or(scene.theme.secondary);
    let panel = iced::Rectangle::new(
        Point::new(size.width * 0.14, size.height * 0.27),
        Size::new(size.width * 0.72, size.height * 0.42),
    );
    frame.fill_rectangle(Point::new(panel.x + 14.0, panel.y + 14.0), panel.size(), color(second, 0.85));
    frame.fill_rectangle(panel.position(), panel.size(), color(first, tuning.glyph_depth.min(1.0) * 0.6 + 0.35));
    frame.stroke(
        &Path::rectangle(panel.position(), panel.size()),
        Stroke::default().with_width(2.0).with_color(color(contrast(first), 0.6)),
    );
    let px = (size.height * 0.115).clamp(34.0, 165.0) * scene.font_scale.clamp(0.55, 2.2);
    let appear = pop((progress as f64 * 4.0).clamp(0.0, 1.0)) as f32;
    let title = if text_width(title, font, px) > panel.width * 0.86 {
        let mut fitted = px;
        while text_width(title, font, fitted) > panel.width * 0.86 && fitted > 18.0 {
            fitted *= 0.92;
        }
        title
    } else {
        title
    };
    let layout_px = {
        let mut fitted = px;
        while text_width(title, font, fitted) > panel.width * 0.86 && fitted > 18.0 {
            fitted *= 0.92;
        }
        fitted
    };
    frame.with_save(|frame| {
        let center = Point::new(panel.x + panel.width / 2.0, panel.y + panel.height * 0.44);
        frame.translate(Vector::new(center.x, center.y));
        frame.scale(appear.max(0.01));
        frame.fill_text(Text {
            content: title.to_owned(),
            position: Point::ORIGIN,
            color: color(contrast(first), 0.97),
            size: layout_px.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    });
    frame.fill_text(Text {
        content: if artist.is_empty() { "TEMPERA".to_owned() } else { artist.to_uppercase() },
        position: Point::new(panel.x + panel.width / 2.0, panel.y + panel.height * 0.75),
        color: color(contrast(first), 0.9),
        size: (px * 0.22).into(),
        font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    if matches!(kind, SegmentKind::Outro) || progress > 0.74 {
        let badge =
            iced::Rectangle::new(Point::new(panel.x + panel.width - 126.0, panel.y - 20.0), Size::new(118.0, 38.0));
        frame.fill_rectangle(badge.position(), badge.size(), color(second, 0.95));
        frame.fill_text(Text {
            content: if matches!(kind, SegmentKind::Outro) { "FIN" } else { "TEMP" }.to_owned(),
            position: Point::new(badge.x + badge.width / 2.0, badge.y + badge.height / 2.0),
            color: color(contrast(second), 0.98),
            size: 20.0.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
    let _ = (colors, tuning, shot_seed);
}

fn marginalia(
    scene: &Scene<'_>,
    colors: &[Rgb],
    tuning: &Tuning,
    frame: &mut Frame,
    size: Size,
    shot_seed: u32,
    segment_index: usize,
    progress: f32,
) {
    if colors.is_empty() {
        return;
    }
    let mut rng = Rng::from_number(shot_seed ^ 0x91e7);
    let accent = colors[rng.index(colors.len())];
    let dark = colors.get(rng.index(colors.len())).copied().unwrap_or(accent);
    let ink = color(scene.theme.primary, 0.42);
    // Hatch field in a free corner.
    let hatch_x = size.width * (0.72 + rng.next_f32() * 0.14);
    let hatch_y = size.height * (0.12 + rng.next_f32() * 0.16);
    let hatch_w = size.width * 0.16;
    let hatch_h = size.height * 0.18;
    let stroke = Stroke::default().with_width(1.0).with_color(color(accent, 0.55));
    let lines = (8.0 * tuning.depth_pan.max(0.4)) as usize;
    for line in 0..lines {
        let offset = line as f32 / lines.max(1) as f32 * (hatch_w + hatch_h);
        let start = Point::new(hatch_x + offset.min(hatch_w), hatch_y + (offset - hatch_w).max(0.0));
        let end_x = (offset - hatch_h).max(0.0);
        let end = Point::new(hatch_x + end_x, hatch_y + hatch_h.min(offset));
        if start.x <= hatch_x + hatch_w && end.x >= hatch_x {
            frame.stroke(&Path::line(start, end), stroke);
        }
    }
    // Dotted measure line.
    let line_y = size.height * (0.16 + 0.68 * progress);
    for dot in 0..24 {
        let x = size.width * 0.055 + dot as f32 * (size.width * 0.018);
        let radius = if dot % 4 == 0 { 2.2 } else { 1.1 };
        frame.fill(&Path::circle(Point::new(x, line_y), radius), color(scene.theme.primary, 0.28));
    }
    // Index label.
    let label = format!("TEMPERA / {:02}", (segment_index % 99) + 1);
    frame.fill_text(Text {
        content: label,
        position: Point::new(size.width * 0.935, size.height * 0.90),
        color: ink,
        size: (size.height * 0.013).clamp(9.0, 14.0).into(),
        font: scene.typography.font(Font { weight: Weight::Medium, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Right,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    // Bold slash glyph in the margin.
    let slash_center = Point::new(size.width * 0.065, size.height * 0.64);
    frame.with_save(|frame| {
        frame.translate(Vector::new(slash_center.x, slash_center.y));
        frame.rotate(0.24);
        frame.fill_rectangle(
            Point::new(-3.0, -size.height * 0.06),
            Size::new(6.0, size.height * 0.12),
            color(accent, 0.85),
        );
        frame.fill_rectangle(
            Point::new(-17.0, -size.height * 0.06),
            Size::new(8.0, size.height * 0.12),
            color(dark, 0.5),
        );
    });
    let _ = colors;
}

fn corner_marks(scene: &Scene<'_>, frame: &mut Frame, size: Size, rgb: Rgb, shot: usize) {
    let inset = (size.width.min(size.height) * 0.032).clamp(12.0, 32.0);
    let arm = size.width.min(size.height) * 0.042;
    let stroke = Stroke::default().with_width(1.6).with_color(color(rgb, 0.85));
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
        content: format!("{shot:02}"),
        position: Point::new(inset + 8.0, inset + 12.0),
        color: color(scene.theme.primary, 0.55),
        size: (size.height * 0.013).clamp(9.0, 15.0).into(),
        font: scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Left,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
    frame.stroke(
        &Path::circle(Point::new(size.width - inset - 18.0, size.height - inset - 18.0), 8.0),
        Stroke::default().with_width(1.2).with_color(color(rgb, 0.7)),
    );
    frame.stroke(
        &Path::line(
            Point::new(size.width - inset - 30.0, size.height - inset - 18.0),
            Point::new(size.width - inset - 6.0, size.height - inset - 18.0),
        ),
        Stroke::default().with_width(1.0).with_color(color(rgb, 0.7)),
    );
}

fn post(scene: &Scene<'_>, colors: &[Rgb], tuning: &Tuning, frame: &mut Frame, size: Size) {
    if tuning.vignette > 0.01 {
        let bands = 12;
        for band in 0..bands {
            let t = band as f32 / bands as f32;
            let alpha = t * t * tuning.vignette.min(2.0) * 0.16;
            let edge = size.height * 0.18 * (1.0 - t);
            frame.fill_rectangle(
                Point::new(0.0, 0.0),
                Size::new(size.width, edge * 0.20),
                color(Rgb::hex(0x000000), alpha),
            );
            frame.fill_rectangle(
                Point::new(0.0, size.height - edge * 0.20),
                Size::new(size.width, edge * 0.20),
                color(Rgb::hex(0x000000), alpha),
            );
            frame.fill_rectangle(
                Point::new(0.0, 0.0),
                Size::new(edge * 0.14, size.height),
                color(Rgb::hex(0x000000), alpha * 0.8),
            );
            frame.fill_rectangle(
                Point::new(size.width - edge * 0.14, 0.0),
                Size::new(edge * 0.14, size.height),
                color(Rgb::hex(0x000000), alpha * 0.8),
            );
        }
    }
    if tuning.grain > 0.01 {
        let tick = (scene.time * 6.0).floor() as u32;
        let count = (180.0 * tuning.grain).round() as usize;
        let mut rng = Rng::new(&format!("{}-{tick}", scene.seed));
        let tint = if scene.theme.background == Rgb::hex(0xffffff) { Rgb::hex(0x000000) } else { Rgb::hex(0xffffff) };
        for _ in 0..count {
            let x = rng.next_f32() * size.width;
            let y = rng.next_f32() * size.height;
            frame.fill_rectangle(
                Point::new(x, y),
                Size::new(1.4, 1.4),
                color(tint, 0.035 + rng.next_f32() * 0.07 * tuning.grain),
            );
        }
    }
    let _ = colors;
}

#[cfg(test)]
mod tests {
    use super::*;
    use folia_core::Lyrics;

    fn scene<'a>(lyrics: &'a Lyrics, audio: &'a folia_core::AudioFrame) -> Scene<'a> {
        static THEME: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
        Scene {
            render_quality: folia_core::LyricRenderQuality::default(),
            static_mode: false,
            typography: crate::Typography::default(),
            style: crate::Style::Tempera,
            lyrics,
            time: 2.0,
            theme: THEME.get_or_init(|| Theme::MIDNIGHT),
            daylight: false,
            smart_beat: folia_core::SmartBeat::default(),
            paused: false,
            font_scale: 1.0,
            seed: "tempera-test",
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
    fn layout_keeps_four_rows_at_most_and_preserves_word_order() {
        let lyrics = Lyrics::default();
        let audio = folia_core::AudioFrame::default();
        let scene = scene(&lyrics, &audio);
        let line = Line {
            text: "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen"
                .to_owned(),
            start: 1.0,
            end: 5.0,
            ..Line::default()
        };
        let layout = build_layout(&line, 0, &scene, Size::new(1280.0, 720.0), Tuning::read(&scene.tuning));
        assert!(layout.rows.len() <= 4);
        assert!(layout.words.windows(2).all(|pair| pair[0].row <= pair[1].row));
    }

    #[test]
    fn palette_modes_always_have_colours() {
        let theme = Theme::MIDNIGHT;
        assert!(palette(&theme, "duo").len() >= 4);
        assert!(palette(&theme, "mono").len() >= 4);
        assert_eq!(palette(&theme, "gradient").len(), 10);
    }
}
