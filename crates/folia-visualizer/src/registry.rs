// The lyric animation styles that exist, with their stored ids and display names.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Classic,
    Partita,
    Still,
    Tilt,
    Claddagh,
    Cadenza,
    Nebbia,
    Lumiere,
    Monet,
    Cappella,
    Fume,
    Pendolo,
    Tune,
    Diorama,
    Hanabi,
    Machi,
    Metaphor,
    Sonnet,
    Tempera,
}

impl Style {
    pub const ALL: [Style; 19] = [
        Style::Classic,
        Style::Partita,
        Style::Still,
        Style::Tilt,
        Style::Claddagh,
        Style::Cadenza,
        Style::Nebbia,
        Style::Lumiere,
        Style::Monet,
        Style::Cappella,
        Style::Fume,
        Style::Pendolo,
        Style::Tune,
        Style::Diorama,
        Style::Hanabi,
        Style::Machi,
        Style::Metaphor,
        Style::Sonnet,
        Style::Tempera,
    ];

    /// Id used in settings files, the same as the original app's mode id.
    pub fn id(self) -> &'static str {
        match self {
            Style::Classic => "classic",
            Style::Partita => "partita",
            Style::Still => "still",
            Style::Tilt => "tilt",
            Style::Claddagh => "claddagh",
            Style::Cadenza => "cadenza",
            Style::Nebbia => "nebbia",
            Style::Lumiere => "lumiere",
            Style::Monet => "monet",
            Style::Cappella => "cappella",
            Style::Fume => "fume",
            Style::Pendolo => "pendolo",
            Style::Tune => "tune",
            Style::Diorama => "diorama",
            Style::Hanabi => "hanabi",
            Style::Machi => "machi",
            Style::Metaphor => "metaphor",
            Style::Sonnet => "sonnet",
            Style::Tempera => "tempera",
        }
    }

    pub fn from_id(id: &str) -> Option<Style> {
        Style::ALL.into_iter().find(|style| style.id() == id)
    }

    /// Styles whose original entry sets `background: false` draw their own sheet/sky.
    pub fn shows_shared_background(self) -> bool {
        !matches!(self, Style::Still | Style::Nebbia | Style::Tune | Style::Machi | Style::Metaphor)
    }

    pub fn analysis_sources(
        self,
        tables: &std::collections::BTreeMap<String, toml::Value>,
    ) -> folia_core::AnalysisSources {
        match self {
            Self::Nebbia => crate::styles::nebbia::analysis_sources(&self.load(tables)),
            _ => folia_core::AnalysisSources::default(),
        }
    }

    /// The style a song draws when the random setting is on: stable for one song, spread over all styles.
    pub fn random_for(song_id: i64) -> Style {
        let mixed = (song_id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
        Style::ALL[(mixed % Style::ALL.len() as u64) as usize]
    }

    /// `resolveRandomLyricStyle`: one of `pool` for the song; the whole registry when the pool is empty.
    pub fn random_in(pool: &[Style], song_id: i64) -> Style {
        if pool.is_empty() {
            return Style::random_for(song_id);
        }
        let mixed = (song_id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
        pool[(mixed % pool.len() as u64) as usize]
    }

    /// i18n key of the style's display name.
    /// The style's 24×24 line glyph from its original `entry.tsx`, as SVG; `modeGlyphs.tsx` frames it
    /// with `stroke-width: 1.6` and round caps.
    pub fn glyph_svg(self) -> &'static str {
        match self {
            Style::Classic => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M3 12h18" opacity="0.35"/><path d="M3 12h8"/></svg>"#
            ),
            Style::Partita => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M4 7h7"/><path d="M8.5 12h7" opacity="0.7"/><path d="M13 17h7" opacity="0.45"/></svg>"#
            ),
            Style::Still => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M5 7.5h14" opacity="0.35"/><path d="M3 12h18"/><path d="M6 16.5h12" opacity="0.35"/></svg>"#
            ),
            Style::Tilt => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M4 9h16"/><path d="M5 16.5l14-3" opacity="0.55"/></svg>"#
            ),
            Style::Claddagh => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<ellipse cx="12" cy="12" rx="9" ry="4.5" transform="rotate(-18 12 12)"/><circle cx="18" cy="9" r="1.5" fill="black" stroke="none"/></svg>"#
            ),
            Style::Cadenza => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<circle cx="9.5" cy="12.5" r="3.5"/><path d="M4 6.5h3.5" opacity="0.45"/><path d="M16 8h4" opacity="0.45"/><path d="M15 17h4.5" opacity="0.45"/></svg>"#
            ),
            Style::Nebbia => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<rect x="3.5" y="4.5" width="17" height="15" rx="1.5"/><path d="M7 14c2-3.5 4-3.5 5 0s3 3 5-1" opacity="0.6"/><path d="M8 8v1.5M15.5 7.5v2" opacity="0.5"/></svg>"#
            ),
            Style::Lumiere => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M10 3.5 6 15M14 3.5 18 15" opacity="0.5"/><path d="M6 19h12"/></svg>"#
            ),
            Style::Monet => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M3 9.5h7"/><path d="M3 13.5h5" opacity="0.55"/><rect x="14" y="5" width="7" height="14" rx="1.5" opacity="0.55"/></svg>"#
            ),
            Style::Cappella => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<rect x="3" y="5" width="12" height="6" rx="3"/><rect x="9" y="13.5" width="12" height="6" rx="3" opacity="0.5"/></svg>"#
            ),
            Style::Fume => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M6 7.5h9" opacity="0.3"/><path d="M1 12h22"/><path d="M9 16.5h9" opacity="0.3"/></svg>"#
            ),
            Style::Pendolo => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<circle cx="8" cy="12" r="5"/><circle cx="8" cy="12" r="1.4" fill="currentColor" stroke="none"/><path d="M16 10h5" opacity="0.55"/><path d="M16 14h4" opacity="0.55"/></svg>"#
            ),
            Style::Tune => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M4 6h9"/><path d="M15.5 6h4.5" opacity="0.5"/><path d="M9.5 11.5h5v4h-5z"/><path d="M10.5 15.5v3M13.5 15.5v3"/><path d="M3 18.5h4M17 18.5h4" opacity="0.5"/></svg>"#
            ),
            Style::Diorama => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<rect x="3.5" y="12" width="5" height="5" rx="1" opacity="0.45"/><rect x="9.5" y="6" width="6.5" height="6.5" rx="1"/><rect x="17" y="13.5" width="4" height="4" rx="1" opacity="0.45"/></svg>"#
            ),
            Style::Hanabi => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M12 21v-8" opacity="0.5"/><path d="M12 9V4M12 9l3.5-3.5M12 9l-3.5-3.5M12 9h5M12 9H7M12 9l3.5 3.5M12 9l-3.5 3.5"/></svg>"#
            ),
            Style::Machi => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M4 20V11h11v9"/><path d="M6.5 11V8.5h6V11" opacity="0.6"/><path d="M9 20v-4.5h3V20" opacity="0.6"/><path d="M18 4l-1.2 3M21 6l-1.2 3M18.5 11l-1.2 3" opacity="0.5"/></svg>"#
            ),
            Style::Metaphor => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M4.5 10.5a4 4 0 0 1 7.2-2.4c.9 1.1 1.9 1.1 2.8.3a3 3 0 1 1 1.2 5c-1.6-.5-2.7.2-3.4 1.4A4 4 0 0 1 4.5 10.5z"/><circle cx="19.5" cy="6" r="1" opacity="0.6"/><path d="M5 20h.01M9 20h.01M13 20h.01M17 20h.01" opacity="0.5"/></svg>"#
            ),
            Style::Sonnet => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<path d="M4 7V4.5h2.5M17.5 4.5H20V7M20 17v2.5h-2.5M6.5 19.5H4V17"/><path d="M8.5 12h7" opacity="0.6"/></svg>"#
            ),
            Style::Tempera => concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
                r#"<rect x="4" y="4" width="16" height="6.5" rx="1"/><rect x="4" y="13.5" width="16" height="6.5" rx="1" opacity="0.45"/><path d="M4 12h16" opacity="0.7"/></svg>"#
            ),
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Style::Classic => "ui.visualizerClassic",
            Style::Partita => "ui.visualizerPartita",
            Style::Still => "ui.visualizerStill",
            Style::Tilt => "ui.visualizerTilt",
            Style::Claddagh => "ui.visualizerCladdagh",
            Style::Cadenza => "ui.visualizerCadenze",
            Style::Nebbia => "ui.visualizerNebbia",
            Style::Lumiere => "ui.visualizerLumiere",
            Style::Monet => "ui.visualizerMonet",
            Style::Cappella => "ui.visualizerCappella",
            Style::Fume => "ui.visualizerFume",
            Style::Pendolo => "ui.visualizerPendolo",
            Style::Tune => "ui.visualizerTune",
            Style::Diorama => "ui.visualizerDiorama",
            Style::Hanabi => "ui.visualizerHanabi",
            Style::Machi => "ui.visualizerMachi",
            Style::Metaphor => "ui.visualizerMetaphor",
            Style::Sonnet => "ui.visualizerSonnet",
            Style::Tempera => "ui.visualizerTempera",
        }
    }

    /// The settings this style draws, declared beside the style. Empty when it has none.
    pub fn manifest(self) -> crate::tuning::Manifest {
        match self {
            Style::Classic => crate::styles::classic::manifest(),
            Style::Partita => crate::styles::partita::manifest(),
            Style::Still => crate::styles::still::manifest(),
            Style::Tilt => crate::styles::tilt::manifest(),
            Style::Claddagh => crate::styles::claddagh::manifest(),
            Style::Cadenza => crate::styles::cadenza::manifest(),
            Style::Nebbia => crate::styles::nebbia::manifest(),
            Style::Lumiere => crate::styles::lumiere::manifest(),
            Style::Monet => crate::styles::monet::manifest(),
            Style::Cappella => crate::styles::cappella::manifest(),
            Style::Fume => crate::styles::fume::manifest(),
            Style::Pendolo => crate::styles::pendolo::manifest(),
            Style::Tune => crate::styles::tune::manifest(),
            Style::Diorama => crate::styles::diorama::manifest(),
            Style::Hanabi => crate::styles::hanabi::manifest(),
            Style::Machi => crate::styles::machi::manifest(),
            Style::Metaphor => crate::styles::metaphor::manifest(),
            Style::Sonnet => crate::styles::sonnet::manifest(),
            Style::Tempera => crate::styles::tempera::manifest(),
        }
    }

    /// Reads one style's table. `older_keys` fill in when the current key is absent.
    pub fn load(self, tables: &std::collections::BTreeMap<String, toml::Value>) -> crate::tuning::Values {
        let manifest = self.manifest();
        let table =
            tables.get(manifest.storage_key).or_else(|| manifest.older_keys.iter().find_map(|key| tables.get(*key)));
        let table = table.and_then(toml::Value::as_table);
        let mut values = crate::tuning::Values::from_table(manifest, table);
        if self == Style::Partita {
            crate::styles::partita::normalize(&mut values);
        }
        if self == Style::Nebbia {
            crate::styles::nebbia::normalize(table, &mut values);
        }
        if self == Style::Fume {
            crate::styles::fume::normalize(table, &mut values);
        }
        values
    }

    /// The most frames per second the style can use; static styles only need to notice line changes.
    pub fn max_fps(self) -> Option<u32> {
        match self {
            Style::Classic
            | Style::Partita
            | Style::Tilt
            | Style::Claddagh
            | Style::Cadenza
            | Style::Nebbia
            | Style::Lumiere
            | Style::Monet
            | Style::Cappella
            | Style::Fume
            | Style::Pendolo
            | Style::Tune
            | Style::Diorama
            | Style::Hanabi
            | Style::Machi
            | Style::Metaphor
            | Style::Sonnet
            | Style::Tempera => None,
            Style::Still => Some(10),
        }
    }

    /// Whether the shared bottom subtitle shows under this style. Still has none; Monet sets the translation
    /// inside its own rail (`VisualizerMonet.tsx:86`).
    pub fn shared_subtitle(self) -> bool {
        !matches!(
            self,
            Style::Still
                | Style::Monet
                | Style::Tune
                | Style::Diorama
                | Style::Hanabi
                | Style::Machi
                | Style::Metaphor
                | Style::Sonnet
                | Style::Tempera
        )
    }

    /// The original `ownFontSizeNoticeKey`: the style sizes its own lyrics, so the font size row is off.
    pub fn own_font_size_notice(self) -> Option<&'static str> {
        match self {
            Style::Lumiere => Some("options.lumiereFontSizeAutoNotice"),
            Style::Tune => Some("options.tuneFontSizeAutoNotice"),
            Style::Hanabi => Some("options.hanabiFontSizeAutoNotice"),
            Style::Machi => Some("options.machiFontSizeAutoNotice"),
            Style::Metaphor => Some("options.metaphorFontSizeAutoNotice"),
            Style::Sonnet => Some("options.sonnetFontSizeAutoNotice"),
            Style::Tempera => Some("options.temperaFontSizeAutoNotice"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn all_nineteen_upstream_style_ids_are_registered_once() {
        assert_eq!(Style::ALL.len(), 19);
        let mut seen = BTreeSet::new();
        for style in Style::ALL {
            assert!(seen.insert(style.id()), "duplicate style id {}", style.id());
            assert_eq!(Style::from_id(style.id()), Some(style));
            assert!(!style.glyph_svg().is_empty());
            assert!(!style.label_key().is_empty());
        }
        for id in [
            "classic", "partita", "still", "tilt", "claddagh", "cadenza", "nebbia", "lumiere", "monet", "tune",
            "sonnet", "tempera", "hanabi", "machi", "metaphor", "fume", "pendolo", "cappella", "diorama",
        ] {
            assert!(Style::from_id(id).is_some(), "missing style id {id}");
        }
        assert!(Style::from_id("machi-not-a-style").is_none());
    }

    #[test]
    fn every_style_declares_a_tuning_manifest_and_background_policy() {
        for style in Style::ALL {
            let manifest = style.manifest();
            assert!(!manifest.storage_key.is_empty(), "{} has no tuning key", style.id());
        }
        assert!(!Style::Tune.shows_shared_background());
        assert!(!Style::Metaphor.shows_shared_background());
        assert!(!Style::Machi.shows_shared_background());
        assert!(Style::Hanabi.shows_shared_background());
        assert!(Style::Sonnet.shows_shared_background());
        assert!(Style::Tempera.shows_shared_background());
        assert!(Style::Diorama.shows_shared_background());
    }
}
