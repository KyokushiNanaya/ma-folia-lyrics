// Cappella (群唱): alternating chat bubbles carry the lines, with an avatar and emoji reactions.
// The cover stands in for the original user-selectable avatar packs; colour avatars are the fallback.

use std::rc::Rc;

use folia_core::Line;
use iced::alignment::Vertical;
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Image, Path, Stroke, Text};
use iced::{Font, Point, Rectangle, Size, Vector};

use crate::styles::support::{PlacedWord, WordRow, pop, timed_words, wrap_words};
use crate::tuning::{Choice, Group, Item, Manifest, Values};
use crate::{Ease, LayoutCache, Scene, color, tween};

const MARGIN: f32 = 48.0;
const AVATAR_GAP: f32 = 14.0;
const EMOJI: [&str; 5] = ["✦", "♪", "♡", "✧", "★"];

const AVATAR_SOURCES: [Choice; 4] = [
    Choice { value: "cover", label_key: "options.cappellaAvatarSourceCover", requires: None },
    Choice { value: "builtin", label_key: "options.cappellaAvatarSourceBuiltin", requires: None },
    Choice { value: "color", label_key: "options.cappellaAvatarSourceColor", requires: None },
    Choice { value: "custom", label_key: "options.cappellaAvatarSourceCustom", requires: None },
];
const EMOJI_SOURCES: [Choice; 2] = [
    Choice { value: "builtin", label_key: "options.cappellaEmojiPackBuiltin", requires: None },
    Choice { value: "custom", label_key: "options.cappellaEmojiPackCustom", requires: None },
];
const ITEMS: [Item; 3] = [
    Item::Switch {
        key: "showEmoMessages",
        label_key: "options.cappellaShowEmoMessages",
        hint_key: None,
        default: true,
    },
    Item::Select {
        key: "avatarSource",
        label_key: "options.cappellaAvatarSource",
        hint_key: None,
        options: &AVATAR_SOURCES,
        default: "cover",
    },
    Item::Select {
        key: "emojiPackSource",
        label_key: "options.cappellaEmojiPackSource",
        hint_key: None,
        options: &EMOJI_SOURCES,
        default: "builtin",
    },
];
const GROUPS: [Group; 1] =
    [Group { id: "vis-cappella", title_key: "options.cappellaSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("cappella_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    show_emoji: bool,
    avatar_source: &'static str,
}

impl Tuning {
    fn read(values: &Values) -> Self {
        let manifest = manifest();
        let source = match values.choice(manifest, "avatarSource") {
            "builtin" => "builtin",
            "color" => "color",
            "custom" => "custom",
            _ => "cover",
        };
        Self { show_emoji: values.flag(manifest, "showEmoMessages"), avatar_source: source }
    }
}

pub struct BubbleLayout {
    rows: Vec<WordRow>,
    font_px: f32,
    pad_x: f32,
    pad_y: f32,
    width: f32,
    height: f32,
}

impl BubbleLayout {
    fn row_height(&self) -> f32 {
        self.font_px * 1.28
    }
}

pub fn draw(scene: &Scene<'_>, cache: &mut LayoutCache<BubbleLayout>, frame: &mut Frame, size: Size) {
    if scene.lyrics.lines.is_empty() {
        return;
    }
    let Some(active) = scene.lyrics.line_at(scene.time) else { return };
    let tuning = Tuning::read(&scene.tuning);
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let margin = (size.width * 0.055).clamp(16.0, MARGIN);
    let avatar = (size.height * 0.085).clamp(40.0, 72.0);
    let max_bubble = (size.width * 0.60).clamp(160.0, 920.0);

    let first = active.saturating_sub(2);
    let mut visible = Vec::new();
    for index in first..=active {
        let line = &scene.lyrics.lines[index];
        let next_start = scene.lyrics.lines.get(index + 1).map(|next| next.start);
        let exit_at = next_start.unwrap_or_else(|| line.end.max(line.start) + 2.4);
        if scene.time < line.start - 0.12 || scene.time > exit_at + 0.45 {
            continue;
        }
        let layout = cache.get_or_insert(line, size, scene.font_scale, scene.layout_key(), || {
            Rc::new(build_layout(line, scene, size, font, max_bubble))
        });
        visible.push((index, layout));
    }
    if visible.is_empty() {
        return;
    }

    let heights: Vec<f32> = visible.iter().map(|(_, layout)| layout.height).collect();
    let gap = (size.height * 0.018).clamp(8.0, 18.0);
    let total = heights.iter().sum::<f32>() + gap * visible.len().saturating_sub(1) as f32;
    let mut y = (size.height - total) * 0.5 + size.height * 0.035;

    for ((index, layout), height) in visible.iter().zip(heights) {
        let line = &scene.lyrics.lines[*index];
        let next_start = scene.lyrics.lines.get(index + 1).map(|next| next.start);
        let exit_at = next_start.unwrap_or_else(|| line.end.max(line.start) + 2.4);
        let leaving =
            if scene.time > exit_at { 1.0 - tween(0.0, 1.0, scene.time - exit_at, 0.4, Ease::OUT) } else { 1.0 };
        let enter = (scene.time - (line.start - 0.12)).max(0.0);
        let scale = pop(enter / 0.42) as f32;
        let alpha = leaving as f32 * if *index == active { 1.0 } else { 0.52 };
        if alpha <= 0.004 {
            y += height + gap;
            continue;
        }
        let on_left = index % 2 == 0;
        let bubble_x = if on_left {
            margin + avatar + AVATAR_GAP
        } else {
            size.width - margin - avatar - AVATAR_GAP - layout.width
        };
        let bubble_y = y;
        let avatar_x = if on_left { margin } else { size.width - margin - avatar };
        let avatar_y = bubble_y + (layout.pad_y * 0.35).min(avatar * 0.2);

        draw_avatar(scene, frame, tuning, Point::new(avatar_x, avatar_y), avatar, alpha);

        let center = Point::new(bubble_x + layout.width / 2.0, bubble_y + height / 2.0);
        frame.with_save(|frame| {
            frame.translate(Vector::new(center.x, center.y + (1.0 - scale) * 14.0));
            frame.scale(scale);
            frame.translate(Vector::new(-center.x, -center.y));
            draw_bubble(frame, scene, layout, bubble_x, bubble_y, alpha, on_left, avatar);
        });

        if tuning.show_emoji {
            draw_emoji(frame, scene, *index, layout, bubble_x, bubble_y, alpha, on_left);
        }
        y += height + gap;
    }
}

fn build_layout(line: &Line, scene: &Scene<'_>, size: Size, font: Font, max_bubble: f32) -> BubbleLayout {
    let words = timed_words(line);
    let base = (size.width / 52.0).clamp(16.0, 34.0) * scene.font_scale.clamp(0.5, 2.5);
    let mut font_px = base;
    loop {
        let pad_x = (font_px * 0.78).max(12.0);
        let pad_y = (font_px * 0.62).max(10.0);
        let inner = (max_bubble - pad_x * 2.0).max(80.0);
        let rows = wrap_words(&words, font, font_px, inner, font_px * 0.28);
        let widest = rows.iter().map(|row| row.width).fold(0.0_f32, f32::max);
        if widest <= inner || font_px <= 12.0 {
            let row_height = font_px * 1.28;
            let width = (widest + pad_x * 2.0).max(pad_x * 2.0 + font_px);
            let height = rows.len().max(1) as f32 * row_height + pad_y * 2.0;
            return BubbleLayout { rows, font_px, pad_x, pad_y, width, height };
        }
        font_px *= 0.92;
    }
}

fn draw_bubble(
    frame: &mut Frame,
    scene: &Scene<'_>,
    layout: &BubbleLayout,
    x: f32,
    y: f32,
    alpha: f32,
    on_left: bool,
    avatar: f32,
) {
    let theme = scene.theme;
    let radius = Radius::from((layout.font_px * 1.15).min(layout.height / 2.0).max(10.0));
    let rect = Rectangle::new(Point::new(x, y), Size::new(layout.width, layout.height));
    let body = Path::rounded_rectangle(rect.position(), rect.size(), radius);
    frame.fill(&body, color(theme.primary, 0.075 * alpha));
    frame.stroke(&body, Stroke::default().with_width(1.4).with_color(color(theme.primary, 0.22 * alpha)));

    // A small tail points towards the avatar.
    let tail_y = y + layout.pad_y + avatar * 0.28;
    let tail = if on_left {
        Path::new(|p| {
            p.move_to(Point::new(x + 0.5, tail_y));
            p.line_to(Point::new(x - 10.0, tail_y + 8.0));
            p.line_to(Point::new(x + 0.5, tail_y + 17.0));
            p.close();
        })
    } else {
        Path::new(|p| {
            let edge = x + layout.width - 0.5;
            p.move_to(Point::new(edge, tail_y));
            p.line_to(Point::new(edge + 10.0, tail_y + 8.0));
            p.line_to(Point::new(edge, tail_y + 17.0));
            p.close();
        })
    };
    frame.fill(&tail, color(theme.primary, 0.075 * alpha));

    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    let row_height = layout.row_height();
    for (row_index, row) in layout.rows.iter().enumerate() {
        let row_y = y + layout.pad_y + row_index as f32 * row_height;
        for word in &row.words {
            let (rgb, word_alpha) = word_ink(scene, word, row_y + layout.font_px * 0.5, layout.font_px);
            frame.fill_text(Text {
                content: word.text.clone(),
                position: Point::new(x + layout.pad_x + word.x, row_y),
                color: color(rgb, word_alpha * alpha),
                size: layout.font_px.into(),
                font,
                align_x: iced::widget::text::Alignment::Left,
                align_y: Vertical::Top,
                shaping: iced::widget::text::Shaping::Advanced,
                ..Text::default()
            });
        }
    }
}

fn word_ink(scene: &Scene<'_>, word: &PlacedWord, center_y: f32, font_px: f32) -> (folia_core::Rgb, f32) {
    let theme = scene.theme;
    let _ = center_y;
    if scene.time >= word.end {
        (theme.primary, 0.94)
    } else if scene.time >= word.start {
        let pulse = 0.82 + 0.18 * ((scene.time - word.start) / (word.end - word.start).max(0.08)).cos().abs();
        (theme.primary.mix(theme.accent, 0.55), pulse as f32)
    } else {
        let _ = font_px;
        (theme.secondary, 0.42)
    }
}

fn draw_avatar(scene: &Scene<'_>, frame: &mut Frame, tuning: Tuning, at: Point, size: f32, alpha: f32) {
    let theme = scene.theme;
    let bounds = Rectangle::new(at, Size::new(size, size));
    let uses_cover =
        tuning.avatar_source == "cover" || tuning.avatar_source == "builtin" || tuning.avatar_source == "custom";
    if uses_cover && let Some(handle) = &scene.portrait {
        let mut image = Image::new(handle.clone());
        image.border_radius = Radius::from(size / 2.0);
        image.opacity = alpha;
        frame.draw_image(bounds, image);
    } else {
        let center = Point::new(at.x + size / 2.0, at.y + size / 2.0);
        let circle = Path::circle(center, size / 2.0);
        let rgb = theme.accent.mix(theme.secondary, 0.3);
        frame.fill(&circle, color(rgb, 0.82 * alpha));
        let initial = scene
            .artist
            .chars()
            .find(|character| !character.is_whitespace())
            .or_else(|| scene.title.chars().next())
            .unwrap_or('♪');
        frame.fill_text(Text {
            content: initial.to_string(),
            position: center,
            color: color(theme.background, alpha),
            size: (size * 0.42).into(),
            font: scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT }),
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
    let ring = Path::circle(Point::new(at.x + size / 2.0, at.y + size / 2.0), size / 2.0 - 1.0);
    frame.stroke(&ring, Stroke::default().with_width(2.0).with_color(color(theme.accent, 0.55 * alpha)));
}

fn draw_emoji(
    frame: &mut Frame,
    scene: &Scene<'_>,
    index: usize,
    layout: &BubbleLayout,
    x: f32,
    y: f32,
    alpha: f32,
    on_left: bool,
) {
    let seed = crate::seed::hash(&format!("{}-{index}", scene.seed));
    let count = 1 + (seed % 2) as usize;
    for slot in 0..count {
        let glyph = EMOJI[(seed as usize + slot * 3) % EMOJI.len()];
        let dx = if on_left { layout.width - 8.0 } else { 8.0 } + (slot as f32 * 18.0);
        let side = if on_left { 1.0 } else { -1.0 };
        let bob = ((scene.time * 2.0 + slot as f64 * 1.7).sin() * 4.0) as f32;
        let py = y - 10.0 - slot as f32 * 18.0 + bob;
        let px = x + dx + side * (10.0 - slot as f32 * 4.0);
        let fade = if scene.time >= scene.lyrics.lines[index].start {
            (1.0 - ((scene.time * 0.4 + slot as f64) % 1.0).powi(3)) as f32
        } else {
            0.0
        };
        frame.fill_text(Text {
            content: glyph.to_owned(),
            position: Point::new(px, py),
            color: color(if slot % 2 == 0 { scene.theme.accent } else { scene.theme.primary }, alpha * 0.8 * fade),
            size: (layout.font_px * 1.15).into(),
            font: scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT }),
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_original_cappella_defaults() {
        let manifest = manifest();
        assert_eq!(manifest.storage_key, "cappella_tuning");
        let values = Values::default();
        assert!(values.flag(manifest, "showEmoMessages"));
        assert_eq!(values.choice(manifest, "avatarSource"), "cover");
    }

    #[test]
    fn layout_shrinks_a_long_single_word_to_the_bubble() {
        let scene = test_scene();
        let line =
            Line { text: "Supercalifragilisticexpialidocious".to_owned(), start: 0.0, end: 2.0, ..Line::default() };
        let layout = build_layout(&line, &scene, Size::new(1280.0, 720.0), crate::BOLD, 600.0);
        assert!(layout.width <= 601.0 || layout.font_px <= 12.0);
        assert!(layout.height > 0.0);
    }

    fn test_scene() -> Scene<'static> {
        static LYRICS: std::sync::OnceLock<folia_core::Lyrics> = std::sync::OnceLock::new();
        static AUDIO: std::sync::OnceLock<folia_core::AudioFrame> = std::sync::OnceLock::new();
        let lyrics = LYRICS.get_or_init(folia_core::Lyrics::default);
        let audio = AUDIO.get_or_init(folia_core::AudioFrame::default);
        Scene {
            render_quality: folia_core::LyricRenderQuality::default(),
            static_mode: false,
            typography: crate::Typography::default(),
            style: crate::Style::Cappella,
            lyrics,
            time: 0.0,
            theme: midnight(),
            daylight: false,
            smart_beat: folia_core::SmartBeat::default(),
            paused: false,
            font_scale: 1.0,
            seed: "test",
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

    fn midnight() -> &'static folia_core::Theme {
        static THEME: std::sync::OnceLock<folia_core::Theme> = std::sync::OnceLock::new();
        THEME.get_or_init(|| folia_core::Theme::MIDNIGHT)
    }
}
