// Cappella (群唱): a faithful native port of upstream Folia's chat-bubble visualizer.
// Upstream reference: `src/components/visualizer/cappella` at commit
// 72aba91dc2cb727eead2769a7adc7b8bb4021517.

mod message;
mod reveal;
mod runtime;
mod text;

pub use runtime::CappellaState;

use iced::Size;
use iced::widget::canvas::Frame;

use crate::Scene;
use crate::tuning::{Choice, Group, Item, Manifest, Values};

const AVATAR_SOURCES: [Choice; 4] = [
    Choice { value: "cover", label_key: "options.cappellaAvatarSourceCover", requires: None },
    Choice { value: "builtin", label_key: "options.cappellaAvatarSourceBuiltin", requires: None },
    Choice { value: "color", label_key: "options.cappellaAvatarSourceColor", requires: None },
    Choice { value: "custom", label_key: "options.cappellaAvatarSourceCustom", requires: None },
];
const EMOJI_SOURCES: [Choice; 2] = [
    Choice { value: "builtin", label_key: "options.cappellaEmojiPackSourceBuiltin", requires: None },
    Choice { value: "custom", label_key: "options.cappellaEmojiPackSourceCustom", requires: None },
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

pub struct Tuning {
    pub show_emo_messages: bool,
    pub avatar_source: &'static str,
}

impl Tuning {
    pub fn read(values: &Values) -> Self {
        let manifest = manifest();
        // No custom upload packs exist in this application: the original falls back to its
        // defaults when a custom pack is empty.
        let avatar_source = match values.choice(manifest, "avatarSource") {
            "builtin" => "builtin",
            "color" => "color",
            "cover" => "cover",
            "custom" => "cover",
            _ => "cover",
        };
        Self { show_emo_messages: values.flag(manifest, "showEmoMessages"), avatar_source }
    }
}

pub fn draw(scene: &Scene<'_>, state: &mut CappellaState, frame: &mut Frame, size: Size) {
    state.render(scene, frame, size);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_defaults_match_the_original() {
        let manifest = manifest();
        let values = Values::default();
        assert_eq!(manifest.storage_key, "cappella_tuning");
        assert!(values.flag(manifest, "showEmoMessages"));
        assert_eq!(values.choice(manifest, "avatarSource"), "cover");
        assert_eq!(values.choice(manifest, "emojiPackSource"), "builtin");
    }

    #[test]
    fn bundled_avatar_and_emoji_assets_are_present() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/cappella");
        for name in message::AVATAR_NAMES {
            assert!(root.join("avatar").join(format!("{name}.png")).is_file(), "missing avatar {name}");
        }
        for name in message::EMO_NAMES {
            assert!(root.join("emo").join(format!("{name}.png")).is_file(), "missing emoji {name}");
        }
    }
}
