// Fume (浮名): an editorial lyric page where the main line overflows the frame,
// the camera tracks the word being sung, and the surrounding lines sit faded behind it.

use std::rc::Rc;

use folia_core::{Line, Rgb};
use iced::alignment::Vertical;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Path, Stroke, Text};
use iced::{Font, Point, Size, Vector};

use crate::tuning::{Choice, Group, Item, Manifest, Values};
use crate::{Ease, LayoutCache, Scene, color, measure, tween};

const TRACKING_MODES: [Choice; 2] = [
    Choice { value: "smooth", label_key: "options.fumeCameraTrackingSmooth", requires: None },
    Choice { value: "stepped", label_key: "options.fumeCameraTrackingStepped", requires: None },
];
const ITEMS: [Item; 8] = [
    Item::Switch { key: "hidePrintSymbols", label_key: "options.fumeHidePrintSymbols", hint_key: None, default: false },
    Item::Switch {
        key: "disableGeometricBackground",
        label_key: "options.fumeDisableGeometricBackground",
        hint_key: None,
        default: true,
    },
    Item::Slider {
        key: "backgroundObjectOpacity",
        label_key: "options.fumeBackgroundObjectOpacity",
        hint_key: None,
        min: 0.0,
        max: 1.0,
        step: 0.01,
        default: 0.5,
    },
    Item::Slider {
        key: "textHoldRatio",
        label_key: "options.fumeTextHoldRatio",
        hint_key: None,
        min: 0.4,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Select {
        key: "cameraTrackingMode",
        label_key: "options.fumeCameraTrackingMode",
        hint_key: None,
        options: &TRACKING_MODES,
        default: "smooth",
    },
    Item::Slider {
        key: "cameraSpeed",
        label_key: "options.fumeCameraSpeed",
        hint_key: None,
        min: 0.2,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "glowIntensity",
        label_key: "options.fumeGlowIntensity",
        hint_key: None,
        min: 0.0,
        max: 2.0,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "heroScale",
        label_key: "options.fumeHeroScale",
        hint_key: None,
        min: 0.7,
        max: 1.8,
        step: 0.05,
        default: 1.0,
    },
];
const GROUPS: [Group; 1] = [Group { id: "vis-fume", title_key: "options.fumeSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("fume_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy)]
struct Tuning {
    hide_print: bool,
    geometric: bool,
    shape_opacity: f64,
    hold: f64,
    smooth: bool,
    speed: f64,
    glow: f64,
    hero: f64,
}

impl Tuning {
    fn read(values: &Values) -> Self {
        let manifest = manifest();
        Self {
            hide_print: values.flag(manifest, "hidePrintSymbols"),
            geometric: !values.flag(manifest, "disableGeometricBackground"),
            shape_opacity: f64::from(values.number(manifest, "backgroundObjectOpacity")),
            hold: f64::from(values.number(manifest, "textHoldRatio")),
            smooth: values.choice(manifest, "cameraTrackingMode") != "stepped",
            speed: f64::from(values.number(manifest, "cameraSpeed")),
            glow: f64::from(values.number(manifest, "glowIntensity")),
            hero: f64::from(values.number(manifest, "heroScale")),
        }
    }
}

pub struct WordLayout {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub center: f32,
    pub width: f32,
    pub px: f32,
    pub paint_y: f32,
    pub rotation: f32,
    pub hero: bool,
}

pub struct FumeLayout {
    pub words: Vec<WordLayout>,
    pub total_width: f32,
    pub base_px: f32,
}

pub fn draw(scene: &Scene<'_>, cache: &mut LayoutCache<FumeLayout>, frame: &mut Frame, size: Size) {
    let tuning = Tuning::read(&scene.tuning);
    if tuning.geometric {
        geometric_background(scene, tuning, frame, size);
    }
    context_lines(scene, frame, size);

    let Some(active) = scene.lyrics.line_at(scene.time) else {
        print_symbols(scene, tuning, frame, size);
        return;
    };
    let line = &scene.lyrics.lines[active];
    let layout = cache
        .get_or_insert(line, size, scene.font_scale, scene.layout_key(), || Rc::new(build(line, scene, size, tuning)));
    let enter = tween(0.0, 1.0, scene.time - line.start + 0.08, 0.38, Ease::OUT) as f32;
    if enter <= 0.002 {
        print_symbols(scene, tuning, frame, size);
        return;
    }

    let camera = camera_target(&layout, scene.time, tuning);
    let drift = ((scene.time * 0.16).sin() * f64::from(size.width.min(size.height)) * 0.012) as f32;
    let origin_x = size.width * 0.5 - camera + drift;
    let origin_y = size.height * 0.52;
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });

    for word in &layout.words {
        let (rgb, alpha, pulse) = word_ink(scene, word, tuning);
        let x = origin_x + word.center;
        let y = origin_y + word.paint_y + (1.0 - enter) * layout.base_px * 0.25;
        if tuning.glow > 0.02 && scene.time >= word.start && scene.time < word.end + 0.2 {
            for ring in [1.045_f32, 1.02] {
                draw_word(
                    frame,
                    &word.text,
                    Point::new(x, y),
                    word.px * ring * pulse,
                    scene.theme.accent,
                    0.09 * alpha * tuning.glow as f32,
                    word.rotation,
                    font,
                );
            }
        }
        draw_word(frame, &word.text, Point::new(x, y), word.px * pulse, rgb, alpha * enter, word.rotation, font);
    }

    print_symbols(scene, tuning, frame, size);
}

fn build(line: &Line, scene: &Scene<'_>, size: Size, tuning: Tuning) -> FumeLayout {
    let words = crate::styles::support::timed_words(line);
    let base = (size.height * 0.185).clamp(26.0, 190.0) * scene.font_scale.clamp(0.5, 2.5);
    let font = scene.typography.font(Font { weight: Weight::Bold, ..Font::DEFAULT });
    if words.is_empty() {
        return FumeLayout { words: Vec::new(), total_width: 0.0, base_px: base };
    }
    let widest = words
        .iter()
        .enumerate()
        .max_by(|(a_index, a), (b_index, b)| {
            let a_w = crate::styles::support::text_width(a.text.trim(), font, base);
            let b_w = crate::styles::support::text_width(b.text.trim(), font, base);
            a_w.partial_cmp(&b_w).unwrap_or(std::cmp::Ordering::Equal).then_with(|| b_index.cmp(a_index))
        })
        .map(|(index, _)| index)
        .unwrap_or(0);
    let seed = crate::seed::hash(&format!("{:.2}-{}", line.start, line.text));
    let gap = base * 0.18;
    let mut x = 0.0_f32;
    let mut laid = Vec::with_capacity(words.len());
    let mut total_height = 0.0_f32;
    for (index, word) in words.iter().enumerate() {
        let text = word.text.trim();
        if text.is_empty() {
            continue;
        }
        let hero = index == widest && (seed % 3 != 0 || words.len() == 1);
        let px = if hero {
            base * 1.34 * tuning.hero as f32
        } else {
            base * (0.86 + 0.06 * ((seed >> (index % 8)) & 3) as f32)
        };
        let width = crate::styles::support::text_width(text, font, px);
        let rotation = if hero { 0.0 } else { (((seed >> (index % 16)) & 7) as f32 - 3.5) * 0.008 };
        let paint_y = if hero { -base * 0.11 } else { base * 0.10 + ((index % 2) as f32) * base * 0.04 };
        total_height = total_height.max(width);
        laid.push(WordLayout {
            text: text.to_owned(),
            start: word.start,
            end: word.end,
            center: x + width / 2.0,
            width,
            px,
            paint_y,
            rotation,
            hero,
        });
        x += width + gap;
    }
    FumeLayout { words: laid, total_width: x - gap, base_px: base }
}

fn camera_target(layout: &FumeLayout, time: f64, tuning: Tuning) -> f32 {
    let Some(first) = layout.words.first() else { return 0.0 };
    let current = layout.words.iter().rposition(|word| word.start <= time).unwrap_or(0);
    let word = &layout.words[current];
    let previous_center = current.checked_sub(1).map_or(word.center, |previous| layout.words[previous].center);
    let elapsed = (time - word.start).max(0.0) / tuning.speed.max(0.05);
    let _hold = tuning.hold.max(0.1);
    if word.start <= first.start && current == 0 {
        return word.center;
    }
    if tuning.smooth {
        if elapsed < 0.08 {
            tween(f64::from(previous_center), f64::from(word.center), elapsed, 0.08, Ease::LINEAR) as f32
        } else {
            let since = elapsed - 0.08;
            let overshoot = (-since * 7.0).exp() * (since * 16.0).sin() * 0.055;
            word.center + (word.center - previous_center) * overshoot as f32
        }
    } else if elapsed < 0.10 {
        previous_center
    } else {
        let t = ((elapsed - 0.10) * 18.0).min(1.0) as f32;
        let eased = 1.0 - (1.0 - t).powi(3);
        previous_center + (word.center - previous_center) * eased
    }
}

fn word_ink(scene: &Scene<'_>, word: &WordLayout, tuning: Tuning) -> (Rgb, f32, f32) {
    let theme = scene.theme;
    if scene.time >= word.end {
        ((if word.hero { theme.accent } else { theme.primary }), 0.72, 1.0)
    } else if scene.time >= word.start {
        let progress = ((scene.time - word.start) / (word.end - word.start).max(0.08)).clamp(0.0, 1.0);
        let pulse = 1.0 + ((1.0 - progress) * 0.035 * tuning.glow.max(0.4)) as f32;
        (if word.hero { theme.accent.mix(theme.primary, 0.25) } else { theme.primary }, 1.0, pulse)
    } else {
        (theme.secondary, 0.30, 1.0)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_word(frame: &mut Frame, text: &str, at: Point, px: f32, rgb: Rgb, alpha: f32, rotation: f32, font: Font) {
    if alpha <= 0.003 || px <= 0.5 {
        return;
    }
    frame.with_save(|frame| {
        frame.translate(Vector::new(at.x, at.y));
        frame.rotate(rotation);
        frame.fill_text(Text {
            content: text.to_owned(),
            position: Point::ORIGIN,
            color: color(rgb, alpha),
            size: px.into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    });
}

fn context_lines(scene: &Scene<'_>, frame: &mut Frame, size: Size) {
    let Some(active) = scene.lyrics.line_at(scene.time) else { return };
    let font = scene.typography.font(Font { weight: Weight::Light, ..Font::DEFAULT });
    let px = (size.height * 0.075).clamp(16.0, 80.0) * scene.font_scale.clamp(0.6, 2.0);
    if let Some(previous) = active.checked_sub(1).and_then(|index| scene.lyrics.lines.get(index)) {
        frame.fill_text(Text {
            content: previous.text.clone(),
            position: Point::new(size.width * 0.055, size.height * 0.17),
            color: color(scene.theme.secondary, 0.16),
            size: px.into(),
            font,
            align_x: iced::widget::text::Alignment::Left,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
    if let Some(next) = scene.lyrics.lines.get(active + 1) {
        let width = measure(&next.text, px, font, f32::INFINITY).width;
        frame.fill_text(Text {
            content: next.text.clone(),
            position: Point::new(size.width - size.width * 0.055 - width.min(size.width * 0.7), size.height * 0.83),
            color: color(scene.theme.secondary, 0.13),
            size: px.into(),
            font,
            align_x: iced::widget::text::Alignment::Left,
            align_y: Vertical::Center,
            shaping: iced::widget::text::Shaping::Advanced,
            ..Text::default()
        });
    }
    let _ = font;
}

fn geometric_background(scene: &Scene<'_>, tuning: Tuning, frame: &mut Frame, size: Size) {
    let alpha = (0.08 + tuning.shape_opacity * 0.16) as f32;
    let stroke = Stroke::default().with_width(1.5).with_color(color(scene.theme.secondary, alpha));
    let center = Point::new(size.width * 0.68, size.height * 0.45);
    let radius = size.height * 0.24;
    frame.stroke(&Path::circle(center, radius), stroke);
    frame.stroke(&Path::circle(center, radius * 0.66), stroke);
    let square = Path::rectangle(
        Point::new(center.x - radius * 0.82, center.y - radius * 0.82),
        Size::new(radius * 1.64, radius * 1.64),
    );
    frame.stroke(&square, stroke);
    let phase = (scene.time * 0.05).fract() as f32;
    let bar_y = size.height * (0.2 + phase * 0.6);
    frame.fill(
        &Path::rectangle(Point::new(size.width * 0.06, bar_y), Size::new(size.width * 0.88, 1.0)),
        color(scene.theme.secondary, alpha * 0.6),
    );
}

fn print_symbols(scene: &Scene<'_>, tuning: Tuning, frame: &mut Frame, size: Size) {
    if tuning.hide_print {
        return;
    }
    let ink = color(scene.theme.secondary, 0.4);
    let stroke = Stroke::default().with_width(1.0).with_color(ink);
    let mark = (size.width.min(size.height) * 0.022).clamp(10.0, 24.0);
    let inset = (size.width.min(size.height) * 0.028).clamp(12.0, 30.0);
    let corners = [
        Point::new(inset, inset),
        Point::new(size.width - inset, inset),
        Point::new(inset, size.height - inset),
        Point::new(size.width - inset, size.height - inset),
    ];
    for (idx, corner) in corners.into_iter().enumerate() {
        let sx = if idx % 2 == 0 { 1.0 } else { -1.0 };
        let sy = if idx < 2 { 1.0 } else { -1.0 };
        frame.stroke(&Path::line(corner, Point::new(corner.x + sx * mark, corner.y)), stroke);
        frame.stroke(&Path::line(corner, Point::new(corner.x, corner.y + sy * mark)), stroke);
    }
    let reg_center = Point::new(size.width - inset - mark * 1.5, size.height - inset - mark * 1.5);
    frame.stroke(&Path::circle(reg_center, mark * 0.55), stroke);
    frame.stroke(
        &Path::line(Point::new(reg_center.x - mark, reg_center.y), Point::new(reg_center.x + mark, reg_center.y)),
        stroke,
    );
    frame.stroke(
        &Path::line(Point::new(reg_center.x, reg_center.y - mark), Point::new(reg_center.x, reg_center.y + mark)),
        stroke,
    );
    frame.fill_text(Text {
        content: format!("FOLIA / {}", (scene.time.round() as i64).max(0)),
        position: Point::new(inset, size.height - inset * 0.75),
        color: ink,
        size: (size.height * 0.012).clamp(9.0, 13.0).into(),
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
    use crate::styles::support::timed_words;
    use folia_core::Lyrics;

    fn scene_with(line: Line) -> (Scene<'static>, Size) {
        let lyrics = Box::leak(Box::new(Lyrics { lines: vec![line], ..Lyrics::default() }));
        let audio = Box::leak(Box::new(folia_core::AudioFrame::default()));
        let scene = Scene {
            render_quality: folia_core::LyricRenderQuality::default(),
            static_mode: false,
            typography: crate::Typography::default(),
            style: crate::Style::Fume,
            lyrics,
            time: 1.0,
            theme: midnight(),
            daylight: false,
            smart_beat: folia_core::SmartBeat::default(),
            paused: false,
            font_scale: 1.0,
            seed: "fume-test",
            stage: None,
            tuning: Values::default(),
            backdrop: true,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            portrait: None,
            preview: false,
            audio,
        };
        (scene, Size::new(1280.0, 720.0))
    }

    fn midnight() -> &'static folia_core::Theme {
        static THEME: std::sync::OnceLock<folia_core::Theme> = std::sync::OnceLock::new();
        THEME.get_or_init(|| folia_core::Theme::MIDNIGHT)
    }

    #[test]
    fn camera_settles_on_the_sung_word() {
        let line = Line { text: "alpha beta gamma".to_owned(), start: 0.0, end: 3.0, ..Line::default() };
        let (scene, size) = scene_with(line.clone());
        let tuning = Tuning::read(&scene.tuning);
        let layout = build(&line, &scene, size, tuning);
        assert_eq!(layout.words.len(), 3);
        assert!(layout.words.iter().all(|word| word.start >= 0.0));
        let last = &layout.words[2];
        let camera = camera_target(&layout, last.start + 0.5, tuning);
        assert!((camera - last.center).abs() < 2.0);
        let _ = timed_words(&line);
    }

    #[test]
    fn empty_line_has_an_empty_layout() {
        let line = Line { text: String::new(), start: 0.0, end: 1.0, ..Line::default() };
        let (scene, size) = scene_with(line.clone());
        let layout = build(&line, &scene, size, Tuning::read(&scene.tuning));
        assert!(layout.words.is_empty());
        assert_eq!(camera_target(&layout, 0.5, Tuning::read(&scene.tuning)), 0.0);
    }
}
