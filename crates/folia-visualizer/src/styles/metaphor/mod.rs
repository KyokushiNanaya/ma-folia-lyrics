// Metaphor (隐喻): a faithful native port of upstream Folia's Three.js/WebGL Metaphor runtime.
// Upstream reference: `src/components/visualizer/metaphor` at commit
// 72aba91dc2cb727eead2769a7adc7b8bb4021517.
//
// The original compiles the song into a cue/shot list (hard cuts on sung word onsets), lays each
// cue out in em-sized world coordinates, plans ink-field shapes, collisions, line-art figures and
// marginal notes, then draws an additive glyph/shape ink field through a full-screen develop
// shader. This port keeps the same layout, camera, palette, timing and planning logic natively,
// rasterises glyphs through the shared iced font system into cached two-channel cells, accumulates
// the additive float field on the CPU, runs the ported develop formula and presents the resulting
// RGBA picture full-screen as an iced canvas image. The original's audio-reactive power/swell
// uses the silent frame (zero), and its smart-beat effect is inactive without beat data.

mod camera;
mod develop;
mod field;
mod figures;
mod layout;
mod math;
mod paint;
mod palette;
mod parallel;
mod program;
mod shapes;
mod state;
mod text;

pub use state::MetaphorState;

use iced::Size;
use iced::widget::canvas::Frame;

use crate::Scene;
use crate::tuning::{Group, Item, Manifest, Values};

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub cut_pace: f64,
    pub camera_motion: f64,
    pub flow: f64,
    pub blobs: f64,
    pub halftone: f64,
    pub grain: f64,
    pub negative: bool,
    pub flip: bool,
    pub keyword_colors: bool,
    pub transitions: bool,
}

impl Tuning {
    pub fn read(values: &Values) -> Self {
        let manifest = manifest();
        Self {
            cut_pace: f64::from(values.number(manifest, "cutPace")),
            camera_motion: f64::from(values.number(manifest, "cameraMotion")),
            flow: f64::from(values.number(manifest, "flow")),
            blobs: f64::from(values.number(manifest, "blobs")),
            halftone: f64::from(values.number(manifest, "halftone")),
            grain: f64::from(values.number(manifest, "grain")),
            negative: values.flag(manifest, "negative"),
            flip: values.flag(manifest, "flip"),
            keyword_colors: values.flag(manifest, "keywordColors"),
            transitions: values.flag(manifest, "transitions"),
        }
    }
}

pub fn draw(scene: &Scene<'_>, state: &mut MetaphorState, frame: &mut Frame, size: Size) {
    state.render(scene, frame, size);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn manifest_defaults_match_the_original_types_ts() {
        let manifest = manifest();
        let values = Values::default();
        assert_eq!(manifest.storage_key, "metaphor_tuning");
        let expected: [(&str, f32, f32, f32); 6] = [
            ("cutPace", 0.4, 2.0, 1.0),
            ("cameraMotion", 0.0, 2.0, 1.0),
            ("flow", 0.0, 2.0, 1.0),
            ("blobs", 0.0, 2.0, 1.0),
            ("halftone", 0.5, 2.5, 1.0),
            ("grain", 0.0, 2.0, 1.0),
        ];
        for (key, min, max, default) in expected {
            let item = manifest.items().find(|item| item.key() == key);
            assert!(item.is_some(), "missing slider {key}");
            if let Some(Item::Slider { min: got_min, max: got_max, step, default: got_default, .. }) = item {
                assert_eq!((got_min, got_max, step, got_default), (min, max, 0.05, default));
            }
            assert_eq!(values.number(manifest, key), default);
        }
        assert!(values.flag(manifest, "negative"));
        assert!(!values.flag(manifest, "flip"));
        assert!(!values.flag(manifest, "keywordColors"));
        assert!(values.flag(manifest, "transitions"));
    }

    #[test]
    fn tuning_clamps_numbers_and_reads_switches() {
        let manifest = manifest();
        let mut values = Values::default();
        values.set_number(manifest, "cutPace", 9.0);
        values.set_number(manifest, "cameraMotion", -3.0);
        values.set_number(manifest, "flow", 100.0);
        values.set_number(manifest, "blobs", -0.5);
        values.set_number(manifest, "halftone", 0.0);
        values.set_number(manifest, "grain", 5.0);
        values.set_flag(manifest, "negative", false);
        values.set_flag(manifest, "flip", true);
        values.set_flag(manifest, "keywordColors", true);
        values.set_flag(manifest, "transitions", false);
        let tuning = Tuning::read(&values);
        assert_eq!(tuning.cut_pace, 2.0);
        assert_eq!(tuning.camera_motion, 0.0);
        assert_eq!(tuning.flow, 2.0);
        assert_eq!(tuning.blobs, 0.0);
        assert_eq!(tuning.halftone, 0.5);
        assert_eq!(tuning.grain, 2.0);
        assert!(!tuning.negative);
        assert!(tuning.flip);
        assert!(tuning.keyword_colors);
        assert!(!tuning.transitions);
    }

    #[test]
    fn malformed_stored_tables_fall_back_to_defaults_and_clamp_like_normalize() {
        let mut table = toml::map::Map::new();
        table.insert("cutPace".to_owned(), toml::Value::String("fast".to_owned()));
        table.insert("cameraMotion".to_owned(), toml::Value::Integer(-4));
        table.insert("negative".to_owned(), toml::Value::String("yes".to_owned()));
        table.insert("tuning".to_owned(), toml::Value::String("ignored".to_owned()));
        let tables: BTreeMap<String, toml::Value> =
            [("metaphor_tuning".to_owned(), toml::Value::Table(table))].into_iter().collect();
        let values = crate::registry::Style::Metaphor.load(&tables);
        let tuning = Tuning::read(&values);
        assert_eq!(tuning.cut_pace, 1.0);
        assert_eq!(tuning.camera_motion, 0.0);
        assert!(tuning.negative);
        // Missing keys read their defaults.
        assert_eq!(tuning.flow, 1.0);
        assert_eq!(tuning.halftone, 1.0);
    }
}
