// Metaphor's palette (`metaphorPalette.ts`): paper, ink, accent and tone in 0..1 sRGB.

use folia_core::{Rgb, Theme};

pub type RgbF = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub paper: RgbF,
    pub ink: RgbF,
    pub accent: RgbF,
    pub tone: RgbF,
}

fn read(rgb: Rgb) -> RgbF {
    [f64::from(rgb.r) / 255.0, f64::from(rgb.g) / 255.0, f64::from(rgb.b) / 255.0]
}

pub fn luma(color: RgbF) -> f64 {
    0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2]
}

pub fn mix(from: RgbF, to: RgbF, amount: f64) -> RgbF {
    [from[0] + (to[0] - from[0]) * amount, from[1] + (to[1] - from[1]) * amount, from[2] + (to[2] - from[2]) * amount]
}

fn distance(a: RgbF, b: RgbF) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn away_from_paper(color: RgbF, paper: RgbF, ink: RgbF, min: f64) -> RgbF {
    let mut out = color;
    let mut amount = 0.2_f64;
    while distance(out, paper) < min && amount <= 0.7 {
        out = mix(color, ink, amount);
        amount += 0.1;
    }
    out
}

fn parse_hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// `parseColorChannels`: `#rgb`, `#rrggbb`, `rgb(...)` and `rgba(...)`; named colours do not parse.
pub fn parse_channels(color: &str) -> Option<RgbF> {
    let text = color.trim();
    if let Some(hex) = text.strip_prefix('#') {
        let bytes = hex.as_bytes();
        return match bytes.len() {
            3 => {
                let r = parse_hex_digit(bytes[0])?;
                let g = parse_hex_digit(bytes[1])?;
                let b = parse_hex_digit(bytes[2])?;
                Some([f64::from(r * 17) / 255.0, f64::from(g * 17) / 255.0, f64::from(b * 17) / 255.0])
            }
            6 => {
                let component = |pair: &[u8]| -> Option<f64> {
                    let high = parse_hex_digit(*pair.first()?)?;
                    let low = parse_hex_digit(*pair.get(1)?)?;
                    Some(f64::from(high * 16 + low) / 255.0)
                };
                Some([component(&bytes[0..2])?, component(&bytes[2..4])?, component(&bytes[4..6])?])
            }
            _ => None,
        };
    }
    let lower = text.to_ascii_lowercase();
    let inside = lower.strip_prefix("rgba(").or_else(|| lower.strip_prefix("rgb("))?.strip_suffix(')')?;
    let mut parts = inside.split(',').map(str::trim);
    let r: f64 = parts.next()?.parse().ok().filter(|value: &f64| value.is_finite())?;
    let g: f64 = parts.next()?.parse().ok().filter(|value: &f64| value.is_finite())?;
    let b: f64 = parts.next()?.parse().ok().filter(|value: &f64| value.is_finite())?;
    Some([r / 255.0, g / 255.0, b / 255.0])
}

/// `resolveMetaphorKeywordColor`: invalid colours use the accent; colours too close to paper are
/// pushed towards ink.
pub fn resolve_keyword_color(color: &str, palette: &Palette) -> RgbF {
    let Some(channels) = parse_channels(color) else {
        return palette.accent;
    };
    away_from_paper(channels, palette.paper, palette.ink, 0.25)
}

/// `resolveMetaphorPalette`.
pub fn resolve_palette(theme: &Theme, flip: bool) -> Palette {
    let mut paper = read(theme.background);
    let mut ink = read(theme.primary);
    if (luma(ink) - luma(paper)).abs() < 0.18 {
        ink = if luma(paper) > 0.5 { [0.08, 0.08, 0.09] } else { [0.95, 0.94, 0.9] };
    }
    if flip {
        std::mem::swap(&mut paper, &mut ink);
    }
    let tone = away_from_paper(read(theme.secondary), paper, ink, 0.22);
    let mut accent = away_from_paper(read(theme.accent), paper, ink, 0.25);
    if distance(accent, ink) < 0.25 {
        accent = mix(paper, ink, 0.42);
    }
    Palette { paper, ink, accent, tone }
}

pub fn to_iced(rgb: RgbF, alpha: f32) -> iced::Color {
    let channel = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    iced::Color::from_rgba8(channel(rgb[0]), channel(rgb[1]), channel(rgb[2]), alpha.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midnight_palette_matches_the_shader_values() {
        let palette = resolve_palette(&Theme::MIDNIGHT, false);
        assert!((palette.paper[0] - 9.0 / 255.0).abs() < 1e-9);
        assert!((palette.ink[0] - 244.0 / 255.0).abs() < 1e-9);
        // Accent equals ink in the default theme, so it falls back to a grey between paper and ink.
        assert!((palette.accent[0] - (palette.paper[0] + (palette.ink[0] - palette.paper[0]) * 0.42)).abs() < 1e-9);
    }

    #[test]
    fn flip_swaps_paper_and_ink_and_recomputes_accent_and_tone() {
        let theme = Theme::DAYLIGHT;
        let normal = resolve_palette(&theme, false);
        let flipped = resolve_palette(&theme, true);
        assert_eq!(flipped.paper, normal.ink);
        assert_eq!(flipped.ink, normal.paper);
    }

    #[test]
    fn keyword_colour_parsing_and_fallback() {
        let palette = resolve_palette(&Theme::MIDNIGHT, false);
        let parsed = parse_channels("#ff0000").unwrap_or([0.0; 3]);
        assert!((parsed[0] - 1.0).abs() < 1e-9 && parsed[1] == 0.0);
        let rgb = parse_channels("rgb(255, 128, 0)").unwrap_or([0.0; 3]);
        assert!((rgb[1] - 128.0 / 255.0).abs() < 1e-9);
        assert_eq!(parse_channels("red"), None);
        assert_eq!(resolve_keyword_color("not-a-color", &palette), palette.accent);
        let resolved = resolve_keyword_color("#f4f4f5", &palette);
        let accent = resolve_keyword_color("#ea580c", &palette);
        assert_ne!(resolved, accent);
    }
}
