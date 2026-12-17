// Numeric, easing, grapheme and seeding helpers of upstream Fume (`fumeMath.ts`).

use folia_core::Rgb;

/// `Math.max(min, Math.min(max, value))`: NaN stays NaN like the original.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.clamp(min, max)
}

pub fn mix(from: f64, to: f64, amount: f64) -> f64 {
    from + (to - from) * amount
}

pub fn quadratic_bezier(from: f64, control: f64, to: f64, amount: f64) -> f64 {
    let normalized = clamp(amount, 0.0, 1.0);
    let inverse = 1.0 - normalized;
    inverse * inverse * from + 2.0 * inverse * normalized * control + normalized * normalized * to
}

pub fn ease_out_cubic(value: f64) -> f64 {
    1.0 - (1.0 - clamp(value, 0.0, 1.0)).powi(3)
}

pub fn ease_in_cubic(value: f64) -> f64 {
    clamp(value, 0.0, 1.0).powi(3)
}

pub fn ease_in_out_cubic(value: f64) -> f64 {
    let normalized = clamp(value, 0.0, 1.0);
    if normalized < 0.5 {
        4.0 * normalized * normalized * normalized
    } else {
        1.0 - (-2.0 * normalized + 2.0).powi(3) / 2.0
    }
}

pub fn resolve_delayed_glow_envelope(progress: f64, peak_progress: f64) -> f64 {
    let normalized = clamp(progress, 0.0, 1.0);
    let clamped_peak = clamp(peak_progress, 0.05, 0.95);
    if normalized <= clamped_peak {
        ease_out_cubic(normalized / clamped_peak)
    } else {
        1.0 - ease_in_cubic((normalized - clamped_peak) / (1.0 - clamped_peak))
    }
}

/// `/[\u4e00-\u9fff\u3040-\u30ff\uac00-\ud7af]/`: the glyph ranges the original treats as CJK.
pub fn is_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        ('\u{4e00}'..='\u{9fff}').contains(&c)
            || ('\u{3040}'..='\u{30ff}').contains(&c)
            || ('\u{ac00}'..='\u{d7af}').contains(&c)
    })
}

/// `hashString`: FNV-1a over UTF-16 code units.
pub fn hash_string(input: &str) -> u32 {
    crate::seed::hash(input)
}

/// `seeded`: a deterministic 0..1 fraction from a string.
pub fn seeded(seed: &str) -> f64 {
    f64::from(hash_string(seed) % 10_000) / 10_000.0
}

/// `Math.round` for finite numbers.
pub fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// A value as JavaScript's `String(number)` prints it for the sizes this style hashes.
pub fn js_number(value: f64) -> String {
    format!("{value}")
}

/// Splits text into user-perceived characters (`splitGraphemes`).
pub fn split_graphemes(text: &str) -> Vec<String> {
    folia_lyrics::graphemes(text).into_iter().map(|range| text[range].to_owned()).collect()
}

/// A shadow blur radius as the live raster path draws it: a non-negative whole number of pixels.
pub fn round_shadow_blur(px: f64) -> f64 {
    if px.is_finite() { px.round().max(0.0) } else { 0.0 }
}

/// Channel-wise linear mix of two theme colours, rounded to bytes like `mixColors`.
pub fn mix_rgb(from: Rgb, to: Rgb, amount: f64) -> Rgb {
    let amount = clamp(amount, 0.0, 1.0);
    let channel =
        |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * amount).round().clamp(0.0, 255.0) as u8;
    Rgb { r: channel(from.r, to.r), g: channel(from.g, to.g), b: channel(from.b, to.b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_curves_match_the_original() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert!((ease_out_cubic(0.5) - 0.875).abs() < 1e-12);
        assert!((ease_in_cubic(0.5) - 0.125).abs() < 1e-12);
        assert!((ease_in_out_cubic(0.5) - 0.5).abs() < 1e-12);
        assert!((ease_in_out_cubic(0.25) - 0.0625).abs() < 1e-12);
        assert!((ease_in_out_cubic(0.75) - 0.9375).abs() < 1e-12);
    }

    #[test]
    fn delayed_glow_envelope_peaks_at_eight_tenths() {
        assert_eq!(resolve_delayed_glow_envelope(0.0, 0.8), 0.0);
        assert!((resolve_delayed_glow_envelope(0.8, 0.8) - 1.0).abs() < 1e-12);
        assert_eq!(resolve_delayed_glow_envelope(1.0, 0.8), 0.0);
        assert!(resolve_delayed_glow_envelope(0.4, 0.8) > 0.0);
    }

    #[test]
    fn quadratic_bezier_interpolates_endpoints() {
        assert_eq!(quadratic_bezier(1.0, 5.0, 9.0, 0.0), 1.0);
        assert_eq!(quadratic_bezier(1.0, 5.0, 9.0, 1.0), 9.0);
        assert_eq!(quadratic_bezier(1.0, 5.0, 9.0, 0.5), 5.0);
        assert_eq!(quadratic_bezier(1.0, 5.0, 9.0, 2.0), 9.0);
    }

    #[test]
    fn seeded_matches_the_fnv_utf16_hash() {
        assert_eq!(hash_string(""), 2_166_136_261);
        assert_eq!(seeded("fume-bg-0"), f64::from(crate::seed::hash("fume-bg-0") % 10_000) / 10_000.0);
        assert!((0.0..1.0).contains(&seeded("anything")));
    }

    #[test]
    fn cjk_detection_covers_the_three_ranges() {
        assert!(is_cjk("浮名"));
        assert!(is_cjk("かな"));
        assert!(is_cjk("한글"));
        assert!(!is_cjk("alpha beta"));
    }

    #[test]
    fn mixing_rounds_channels_like_mix_colors() {
        let white = Rgb { r: 255, g: 255, b: 255 };
        let black = Rgb { r: 0, g: 0, b: 0 };
        assert_eq!(mix_rgb(black, white, 0.5), Rgb { r: 128, g: 128, b: 128 });
        assert_eq!(mix_rgb(black, white, 0.0), black);
        assert_eq!(mix_rgb(black, white, 1.0), white);
    }

    #[test]
    fn rounding_matches_javascript() {
        assert_eq!(js_round(24.5), 25.0);
        assert_eq!(js_round(24.4), 24.0);
        assert_eq!(round_shadow_blur(-3.0), 0.0);
        assert_eq!(round_shadow_blur(f64::NAN), 0.0);
        assert_eq!(round_shadow_blur(2.6), 3.0);
    }
}
