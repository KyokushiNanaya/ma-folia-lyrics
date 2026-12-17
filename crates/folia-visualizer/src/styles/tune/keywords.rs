// Theme keyword colours on the pixel lyrics, ported from upstream `tune/keywords.ts`.
// Keyword ranges and matching follow the project's shared `word_color_ranges`.

use std::collections::HashMap;

use folia_core::{Line, Rgb, Theme};

use super::lyrics::Banner;

const MIN_CONTRAST: f64 = 3.0;

pub fn hex(rgb: Rgb) -> u32 {
    (u32::from(rgb.r) << 16) | (u32::from(rgb.g) << 8) | u32::from(rgb.b)
}

fn channels(rgb: Rgb) -> [f64; 3] {
    [f64::from(rgb.r) / 255.0, f64::from(rgb.g) / 255.0, f64::from(rgb.b) / 255.0]
}

fn linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn luminance(rgb: [f64; 3]) -> f64 {
    0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2])
}

pub fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (hi, lo) = {
        let (la, lb) = (luminance(a), luminance(b));
        if la >= lb { (la, lb) } else { (lb, la) }
    };
    (hi + 0.05) / (lo + 0.05)
}

fn relative_luminance(rgb: Rgb) -> f64 {
    let transform = |channel: u8| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * transform(rgb.r) + 0.7152 * transform(rgb.g) + 0.0722 * transform(rgb.b)
}

fn relative_contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[derive(Clone, Copy)]
struct Oklch {
    l: f64,
    c: f64,
    h: f64,
}

fn rgb_to_oklch(rgb: Rgb) -> Oklch {
    let red = linear(f64::from(rgb.r) / 255.0);
    let green = linear(f64::from(rgb.g) / 255.0);
    let blue = linear(f64::from(rgb.b) / 255.0);
    let l = (0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue).cbrt();
    let m = (0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue).cbrt();
    let s = (0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue).cbrt();
    let lab_l = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let b = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    let hue = b.atan2(a) * 180.0 / std::f64::consts::PI;
    Oklch { l: lab_l, c: a.hypot(b), h: if hue < 0.0 { hue + 360.0 } else { hue } }
}

fn oklch_linear(c: Oklch) -> [f64; 3] {
    let radians = c.h * std::f64::consts::PI / 180.0;
    let a = c.c * radians.cos();
    let b = c.c * radians.sin();
    let l = (c.l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (c.l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (c.l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}

fn in_gamut(c: Oklch) -> bool {
    const EPSILON: f64 = 1e-4;
    oklch_linear(c).iter().all(|value| (-EPSILON..=1.0 + EPSILON).contains(value))
}

fn fit_oklch(c: Oklch) -> Oklch {
    let target = Oklch { l: c.l.clamp(0.0, 1.0), c: c.c.max(0.0), h: c.h };
    if in_gamut(target) {
        return target;
    }
    let (mut low, mut high) = (0.0, target.c);
    for _ in 0..16 {
        let middle = (low + high) / 2.0;
        if in_gamut(Oklch { c: middle, ..target }) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Oklch { c: low, ..target }
}

fn oklch_to_rgb(c: Oklch) -> Rgb {
    let linear_rgb = oklch_linear(fit_oklch(c));
    let channel = |value: f64| {
        let value = value.clamp(0.0, 1.0);
        let encoded = 255.0 * if value <= 0.0031308 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 };
        encoded.round().clamp(0.0, 255.0) as u8
    };
    Rgb { r: channel(linear_rgb[0]), g: channel(linear_rgb[1]), b: channel(linear_rgb[2]) }
}

/// Walks perceptual OKLCH lightness away from the paper until the keyword reads (contrast 3).
fn readable(color: Rgb, paper: Rgb) -> Rgb {
    if contrast(channels(color), channels(paper)) >= MIN_CONTRAST {
        return color;
    }
    let oklch = rgb_to_oklch(color);
    let direction = if relative_luminance(paper) > 0.35 { -1.0 } else { 1.0 };
    let mut best = oklch_to_rgb(oklch);
    let mut best_ratio = relative_contrast(best, paper);
    for index in 0..=100 {
        let lightness = (oklch.l + direction * 0.01 * index as f64).clamp(0.0, 1.0);
        let candidate = oklch_to_rgb(Oklch { l: lightness, ..oklch });
        let ratio = relative_contrast(candidate, paper);
        if ratio > best_ratio {
            best_ratio = ratio;
            best = candidate;
        }
        if ratio >= MIN_CONTRAST {
            return candidate;
        }
        if index > 0 && (lightness == 0.0 || lightness == 1.0) {
            break;
        }
    }
    best
}

pub struct Tones {
    pub key: String,
    pub ink: u32,
    ranges: HashMap<usize, Vec<(usize, usize, u32)>>,
}

impl Tones {
    pub fn new(theme: &Theme, lines: &[Line], paper: Rgb, ink: Rgb, enabled: bool) -> Self {
        let ink_hex = hex(ink);
        let mut key = format!("{ink_hex:06x}|{:06x}", hex(paper));
        let mut ranges: HashMap<usize, Vec<(usize, usize, u32)>> = HashMap::new();
        if enabled && !theme.word_colors.is_empty() {
            for (index, line) in lines.iter().enumerate() {
                let found = folia_core::word_color_ranges(&line.text, &theme.word_colors);
                if found.is_empty() {
                    continue;
                }
                let mut list = Vec::with_capacity(found.len());
                for range in found {
                    let readable = readable(range.color, paper);
                    key.push('|');
                    key.push_str(&format!("{}:{}:{:06x}", range.range.start, range.range.end, hex(readable)));
                    list.push((range.range.start, range.range.end, hex(readable)));
                }
                ranges.insert(index, list);
            }
            for color in &theme.word_colors {
                key.push('|');
                key.push_str(&color.word);
                key.push('=');
                key.push_str(&color.color);
            }
        }
        Self { key, ink: ink_hex, ranges }
    }

    pub fn of(&self, banner: &Banner) -> Option<Vec<u32>> {
        let found = self.ranges.get(&banner.index)?;
        if found.is_empty() {
            return None;
        }
        Some(
            banner
                .letters
                .iter()
                .map(|letter| {
                    letter
                        .at
                        .and_then(|at| found.iter().find(|(start, end, _)| at >= *start && at < *end))
                        .map_or(self.ink, |(_, _, color)| *color)
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_contrast_keywords_walk_oklch_lightness_to_read() {
        let paper = Rgb { r: 245, g: 245, b: 244 };
        let pale = Rgb { r: 240, g: 224, b: 185 };
        assert!(contrast(channels(pale), channels(paper)) < MIN_CONTRAST);
        let fixed = readable(pale, paper);
        assert_ne!(fixed, pale);
        assert!(contrast(channels(fixed), channels(paper)) >= MIN_CONTRAST);
        let before = rgb_to_oklch(pale);
        let after = rgb_to_oklch(fixed);
        assert!((before.h - after.h).abs() < 2.0, "hue should stay, got {} -> {}", before.h, after.h);
    }

    #[test]
    fn readable_colours_are_left_alone() {
        let paper = Rgb { r: 9, g: 9, b: 11 };
        let ink = Rgb { r: 244, g: 244, b: 245 };
        assert_eq!(readable(ink, paper), ink);
    }
}
