// Fume (浮名): a faithful native port of upstream Folia's `fume` style.
// Upstream reference: `src/components/visualizer/fume` at commit
// 72aba91dc2cb727eead2769a7adc7b8bb4021517 (see `camera`, `layout`, `reveal`, `background`, `paint`).
//
// The original turns the whole lyric into a laid-out article, moves a spring-driven camera through
// it, and prints the current block glyph by glyph; this port keeps that pipeline and the upstream
// timings, colours and placement rules. It runs on the iced canvas with text shaped through the
// shared iced font system, has no audio-reactive input beyond the frame's (silent) levels, and
// approximates canvas text shadows (drop-shadow glows) with a small ring of low-alpha text copies.

mod background;
mod camera;
mod layout;
mod math;
mod paint;
mod reveal;
mod state;
mod text;

pub use state::FumeState;

use iced::Size;
use iced::widget::canvas::Frame;

use crate::Scene;
use crate::tuning::{Choice, Group, Item, Manifest, Values};
use math::clamp;

/// How the camera follows the printed glyphs (`cameraTrackingMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackingMode {
    Smooth,
    Stepped,
}

const TRACKING_MODES: [Choice; 2] = [
    Choice { value: "smooth", label_key: "options.fumeCameraTrackingSmooth", requires: None },
    Choice { value: "stepped", label_key: "options.fumeCameraTrackingStepped", requires: None },
];
// Ranges and steps follow the original settings panel (settingsPanels.tsx FumeSettingsPanel).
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
        step: 0.05,
        default: 0.5,
    },
    Item::Slider {
        key: "textHoldRatio",
        label_key: "options.fumeTextHoldRatio",
        hint_key: None,
        min: 0.0,
        max: 1.0,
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
        min: 0.55,
        max: 1.85,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "glowIntensity",
        label_key: "options.fumeGlowIntensity",
        hint_key: None,
        min: 0.0,
        max: 1.8,
        step: 0.05,
        default: 1.0,
    },
    Item::Slider {
        key: "heroScale",
        label_key: "options.fumeHeroScale",
        hint_key: None,
        min: 0.82,
        max: 1.32,
        step: 0.02,
        default: 1.0,
    },
];
const GROUPS: [Group; 1] = [Group { id: "vis-fume", title_key: "options.fumeSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("fume_tuning", &[], &GROUPS)
}

/// The resolved tuning. `disableGeometricBackground` is read by the manifest but has no field
/// here: the original passes it to its shared geometric background layer, which this application
/// does not draw. Fume's own `FumeBackground` shapes are governed by `backgroundObjectOpacity`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub hide_print: bool,
    pub shape_opacity: f64,
    pub hold: f64,
    pub tracking: TrackingMode,
    pub speed: f64,
    pub glow: f64,
    pub hero_scale: f64,
}

impl Tuning {
    pub fn read(values: &Values) -> Self {
        let manifest = manifest();
        let hide_print = values.flag(manifest, "hidePrintSymbols");
        let shape_opacity = clamp(f64::from(values.number(manifest, "backgroundObjectOpacity")), 0.0, 1.0);
        let hold = clamp(f64::from(values.number(manifest, "textHoldRatio")), 0.0, 1.0);
        let tracking = match values.choice(manifest, "cameraTrackingMode") {
            "stepped" => TrackingMode::Stepped,
            "smooth" => TrackingMode::Smooth,
            _ => TrackingMode::Smooth,
        };
        let speed = clamp(f64::from(values.number(manifest, "cameraSpeed")), 0.55, 1.85);
        let glow = clamp(f64::from(values.number(manifest, "glowIntensity")), 0.0, 1.8);
        let hero_scale = clamp(f64::from(values.number(manifest, "heroScale")), 0.82, 1.32);
        Self { hide_print, shape_opacity, hold, tracking, speed, glow, hero_scale }
    }
}

/// Storage migration of the original `tuning.ts`: before the hold was a ratio it was a style;
/// `textHoldStyle = "dimmed"` is the half hold. An explicit `textHoldRatio` wins.
pub fn normalize(table: Option<&toml::map::Map<String, toml::Value>>, values: &mut Values) {
    let Some(table) = table else { return };
    if table.contains_key("textHoldRatio") {
        return;
    }
    if let Some(toml::Value::String(style)) = table.get("textHoldStyle")
        && style == "dimmed"
    {
        values.set_number(manifest(), "textHoldRatio", 0.5);
    }
}

pub fn draw(scene: &Scene<'_>, state: &mut FumeState, frame: &mut Frame, size: Size) {
    state.render(scene, frame, size);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::styles::fume::camera::resolve_smooth_block_focus_point;
    use crate::styles::fume::layout::{LayoutInput, Viewport, build_article_layout};
    use crate::styles::fume::reveal::{Variant, resolve_printed_grapheme_progress};
    use crate::styles::fume::text::{TextEngine, resolve_fonts};
    use folia_core::{Line, Word};

    fn words(text: &str, start: f64, end: f64) -> Vec<Word> {
        let parts: Vec<&str> = text.split_whitespace().collect();
        let share = (end - start) / parts.len().max(1) as f64;
        parts
            .into_iter()
            .enumerate()
            .map(|(index, word)| Word {
                text: word.to_owned(),
                start: start + index as f64 * share,
                end: start + (index + 1) as f64 * share,
            })
            .collect()
    }

    #[test]
    fn manifest_defaults_match_the_original() {
        let manifest = manifest();
        let values = Values::default();
        assert_eq!(manifest.storage_key, "fume_tuning");
        assert!(!values.flag(manifest, "hidePrintSymbols"));
        assert!(values.flag(manifest, "disableGeometricBackground"));
        assert_eq!(values.number(manifest, "backgroundObjectOpacity"), 0.5);
        assert_eq!(values.number(manifest, "textHoldRatio"), 1.0);
        assert_eq!(values.choice(manifest, "cameraTrackingMode"), "smooth");
        assert_eq!(values.number(manifest, "cameraSpeed"), 1.0);
        assert_eq!(values.number(manifest, "glowIntensity"), 1.0);
        assert_eq!(values.number(manifest, "heroScale"), 1.0);
        let tuning = Tuning::read(&values);
        assert!(!tuning.hide_print);
        assert_eq!(tuning.shape_opacity, 0.5);
        assert_eq!(tuning.hold, 1.0);
        assert_eq!(tuning.tracking, TrackingMode::Smooth);
        assert_eq!(tuning.speed, 1.0);
        assert_eq!(tuning.glow, 1.0);
        assert_eq!(tuning.hero_scale, 1.0);
    }

    #[test]
    fn tuning_clamps_like_the_upstream_panel_and_reader() {
        let manifest = manifest();
        let mut values = Values::default();
        values.set_number(manifest, "backgroundObjectOpacity", 5.0);
        values.set_number(manifest, "textHoldRatio", -1.0);
        values.set_number(manifest, "cameraSpeed", 99.0);
        values.set_number(manifest, "glowIntensity", -5.0);
        values.set_number(manifest, "heroScale", 0.0);
        values.set_choice(manifest, "cameraTrackingMode", "stepped");
        let tuning = Tuning::read(&values);
        assert_eq!(tuning.shape_opacity, 1.0);
        assert_eq!(tuning.hold, 0.0);
        assert_eq!(tuning.speed, 1.85);
        assert_eq!(tuning.glow, 0.0);
        assert_eq!(tuning.hero_scale, 0.82);
        assert_eq!(tuning.tracking, TrackingMode::Stepped);
        let mut values = Values::default();
        values.set_number(manifest, "cameraSpeed", 0.0);
        values.set_number(manifest, "glowIntensity", 5.0);
        values.set_number(manifest, "heroScale", 9.0);
        let tuning = Tuning::read(&values);
        assert!((tuning.speed - 0.55).abs() < 1e-6);
        assert!((tuning.glow - 1.8).abs() < 1e-6);
        assert!((tuning.hero_scale - 1.32).abs() < 1e-6);
    }

    #[test]
    fn legacy_text_hold_style_reads_as_the_half_hold() {
        let manifest = manifest();
        let mut table = toml::map::Map::new();
        table.insert("textHoldStyle".to_owned(), toml::Value::String("dimmed".to_owned()));
        let mut values = Values::from_table(manifest, Some(&table));
        normalize(Some(&table), &mut values);
        assert_eq!(values.number(manifest, "textHoldRatio"), 0.5);

        let mut table = toml::map::Map::new();
        table.insert("textHoldStyle".to_owned(), toml::Value::String("standard".to_owned()));
        let mut values = Values::from_table(manifest, Some(&table));
        normalize(Some(&table), &mut values);
        assert_eq!(values.number(manifest, "textHoldRatio"), 1.0);

        let mut table = toml::map::Map::new();
        table.insert("textHoldStyle".to_owned(), toml::Value::String("dimmed".to_owned()));
        table.insert("textHoldRatio".to_owned(), toml::Value::Float(0.75));
        let mut values = Values::from_table(manifest, Some(&table));
        normalize(Some(&table), &mut values);
        assert_eq!(values.number(manifest, "textHoldRatio"), 0.75);

        let mut values = Values::default();
        normalize(None, &mut values);
        assert_eq!(values.number(manifest, "textHoldRatio"), 1.0);
    }

    #[test]
    fn stored_values_outside_the_upstream_ranges_are_clamped() {
        let manifest = manifest();
        let mut table = toml::map::Map::new();
        table.insert("backgroundObjectOpacity".to_owned(), toml::Value::Float(-1.0));
        table.insert("textHoldRatio".to_owned(), toml::Value::Float(2.0));
        table.insert("cameraSpeed".to_owned(), toml::Value::Float(2.0));
        table.insert("glowIntensity".to_owned(), toml::Value::Float(2.0));
        table.insert("heroScale".to_owned(), toml::Value::Float(0.7));
        let values = Values::from_table(manifest, Some(&table));
        assert_eq!(values.number(manifest, "backgroundObjectOpacity"), 0.0);
        assert_eq!(values.number(manifest, "textHoldRatio"), 1.0);
        assert_eq!(values.number(manifest, "cameraSpeed"), 1.85);
        assert_eq!(values.number(manifest, "glowIntensity"), 1.8);
        assert_eq!(values.number(manifest, "heroScale"), 0.82);
    }

    fn fonts() -> crate::styles::fume::text::FumeFonts {
        resolve_fonts(crate::Typography::default())
    }

    fn input(fonts: &crate::styles::fume::text::FumeFonts) -> LayoutInput<'static> {
        LayoutInput {
            theme_name: "Midnight Default",
            body_font: fonts.shape(Variant::Body),
            hero_font: fonts.shape(Variant::Hero),
            lyrics_font_scale: 1.0,
            hero_scale: 1.0,
        }
    }

    #[test]
    fn camera_settles_on_the_sung_word() {
        let text = "alpha beta gamma";
        let line =
            Line { text: text.to_owned(), start: 0.0, end: 3.0, words: words(text, 0.0, 3.0), ..Line::default() };
        let fonts = fonts();
        let mut engine = TextEngine::new();
        let viewport = Viewport { width: 1280.0, height: 720.0 };
        let article = build_article_layout(std::slice::from_ref(&line), viewport, &input(&fonts), &mut engine);
        assert!(article.is_some());
        let Some(article) = article else { return };
        assert_eq!(article.blocks.len(), 1);
        let block = &article.blocks[0];
        assert_eq!(block.word_ranges.len(), 3);
        let Some(last_word) = block.word_ranges.get(2) else { return };
        let time = last_word.word.start + 0.5;
        let progress = resolve_printed_grapheme_progress(&line, &block.word_ranges, block.graphemes.len(), time);
        let (x, y) = resolve_smooth_block_focus_point(block, progress);
        let Some(render_line) = block.render_lines.last() else { return };
        let min_x = block.x + render_line.left;
        let max_x = min_x + render_line.width;
        assert!((min_x - 1e-6..=max_x + 1e-6).contains(&x), "focus x {x} outside {min_x}..{max_x}");
        assert!(y >= block.y);
        assert!(block.render_lines.iter().all(|line| !line.text.is_empty()));
    }

    #[test]
    fn empty_line_has_an_empty_layout() {
        let line = Line { text: String::new(), start: 0.0, end: 1.0, ..Line::default() };
        let fonts = fonts();
        let mut engine = TextEngine::new();
        let viewport = Viewport { width: 1280.0, height: 720.0 };
        let article = build_article_layout(std::slice::from_ref(&line), viewport, &input(&fonts), &mut engine);
        assert!(article.is_some());
        let Some(article) = article else { return };
        assert!(article.blocks.is_empty());
        assert_eq!(article.block_by_source_line, vec![None]);
        assert!(crate::styles::fume::camera::resolve_focus_block(&article, -1, 0.5).is_none());
        let none = build_article_layout(&[], viewport, &input(&fonts), &mut engine);
        assert!(none.is_none());
    }
}
