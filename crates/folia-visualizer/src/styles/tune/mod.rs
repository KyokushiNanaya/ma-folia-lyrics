// Tune (调谐): a faithful native port of upstream Folia's `tune` style.
// The 30 fps ASCII scene grid, pixel character sheet, mood/pet state machines, pixel-font
// lyric banners and their timings follow `src/components/visualizer/tune` at upstream commit
// 72aba91dc2cb727eead2769a7adc7b8bb4021517.

mod actor;
mod character;
mod decorations;
mod effects;
mod grid;
mod keywords;
mod landscape;
mod lyrics;
mod mood;
mod pet;
mod portraits;
mod props;
mod render;
mod runtime;
mod scenes;
mod stage;
mod tricks;

use iced::alignment::Vertical;
use iced::font::Weight;
use iced::widget::canvas::{Frame, Text};
use iced::{Font, Point, Size};

use crate::Scene;
use crate::tuning::{Choice, Group, Item, Manifest, Values};

pub use runtime::Runtime;
pub type TuneCache = Runtime;

use character::Character;

const CHARACTERS: [Choice; 8] = [
    Choice { value: "original", label_key: "options.tuneName_original", requires: None },
    Choice { value: "chatgpt", label_key: "options.tuneName_chatgpt", requires: None },
    Choice { value: "claude", label_key: "options.tuneName_claude", requires: None },
    Choice { value: "deepseek", label_key: "options.tuneName_deepseek", requires: None },
    Choice { value: "gemini", label_key: "options.tuneName_gemini", requires: None },
    Choice { value: "folia", label_key: "options.tuneName_folia", requires: None },
    Choice { value: "kimi", label_key: "options.tuneName_kimi", requires: None },
    Choice { value: "glm", label_key: "options.tuneName_glm", requires: None },
];
const SCENES: [Choice; 5] = [
    Choice { value: "auto", label_key: "options.tuneScene_auto", requires: None },
    Choice { value: "flight", label_key: "options.tuneScene_flight", requires: None },
    Choice { value: "hills", label_key: "options.tuneScene_hills", requires: None },
    Choice { value: "room", label_key: "options.tuneScene_room", requires: None },
    Choice { value: "snow", label_key: "options.tuneScene_snow", requires: None },
];
const ITEMS: [Item; 3] = [
    Item::Select {
        key: "character",
        label_key: "options.tuneCharacter",
        hint_key: None,
        options: &CHARACTERS,
        default: "original",
    },
    Item::Select { key: "scene", label_key: "options.tuneScene", hint_key: None, options: &SCENES, default: "auto" },
    Item::Switch { key: "keywordColors", label_key: "options.tuneKeywordColors", hint_key: None, default: true },
];
const GROUPS: [Group; 1] = [Group { id: "vis-tune", title_key: "options.tuneSettings", foot_key: None, items: &ITEMS }];

pub fn manifest() -> Manifest {
    Manifest::plain("tune_tuning", &[], &GROUPS)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneChoice {
    Auto,
    Flight,
    Hills,
    Room,
    Snow,
}

impl SceneChoice {
    fn index(self) -> usize {
        match self {
            Self::Flight => 0,
            Self::Hills => 1,
            Self::Room => 2,
            Self::Snow => 3,
            Self::Auto => 0,
        }
    }
}

pub fn scene_id(seed: &str, choice: SceneChoice) -> usize {
    match choice {
        SceneChoice::Auto => (crate::seed::hash(seed) % 4) as usize,
        fixed => fixed.index(),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TuneTuning {
    pub character: Character,
    pub scene: SceneChoice,
    pub keyword_colors: bool,
}

impl TuneTuning {
    pub fn read(values: &Values) -> Self {
        let manifest = manifest();
        let character = Character::from_id(values.choice(manifest, "character")).unwrap_or(Character::Original);
        let scene = match values.choice(manifest, "scene") {
            "flight" => SceneChoice::Flight,
            "hills" => SceneChoice::Hills,
            "room" => SceneChoice::Room,
            "snow" => SceneChoice::Snow,
            _ => SceneChoice::Auto,
        };
        Self { character, scene, keyword_colors: values.flag(manifest, "keywordColors") }
    }
}

pub fn draw(scene: &Scene<'_>, cache: &mut TuneCache, frame: &mut Frame, size: Size) {
    if !cache.render(scene, frame, size) {
        fallback(scene, frame, size);
    }
}

fn fallback(scene: &Scene<'_>, frame: &mut Frame, size: Size) {
    let now = scene.time.max(0.0);
    let index = scene.lyrics.line_at(now);
    let text = index
        .and_then(|index| scene.lyrics.lines.get(index))
        .map(|line| line.text.trim())
        .filter(|text| !text.is_empty())
        .or_else(|| Some(scene.title.trim()).filter(|text| !text.is_empty()));
    let Some(text) = text else { return };
    let color = crate::color(scene.theme.primary, 0.96);
    let px = (size.width * 0.054 * scene.font_scale.clamp(0.5, 2.0)).clamp(28.0, 96.0);
    frame.fill_text(Text {
        content: text.to_owned(),
        position: Point::new(size.width / 2.0, size.height * 0.5),
        max_width: size.width * 0.84,
        color,
        size: px.into(),
        font: scene.typography.font(Font { weight: Weight::ExtraBold, ..Font::DEFAULT }),
        align_x: iced::widget::text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: iced::widget::text::Shaping::Advanced,
        ..Text::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuning_defaults_match_the_original_tune_defaults() {
        let manifest = manifest();
        let values = Values::default();
        assert_eq!(manifest.storage_key, "tune_tuning");
        assert_eq!(values.choice(manifest, "character"), "original");
        assert_eq!(values.choice(manifest, "scene"), "auto");
        assert!(values.flag(manifest, "keywordColors"));
    }

    #[test]
    fn scene_auto_is_the_upstream_seed_hash() {
        assert_eq!(scene_id("tune-test", SceneChoice::Auto), (crate::seed::hash("tune-test") % 4) as usize);
        assert_eq!(scene_id("anything", SceneChoice::Room), 2);
        assert_eq!(scene_id("anything", SceneChoice::Snow), 3);
    }
}
