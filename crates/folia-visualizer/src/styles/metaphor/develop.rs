// Metaphor's full-screen develop pass (`METAPHOR_DEVELOP_FRAGMENT` in `metaphorShaders.ts`):
// flow warp (vnoise at floor(time*8)/8), field/tint sampling, rough threshold, ink and accent
// coverage, halftone dots with the tuning angle/size, paper/ink/accent/tone mixing (including the
// accent-over-tone rule), corner crop marks, sand grain/speckle, inversion and see-through alpha.
//
// The shader is evaluated natively in f32. The flow warp, rough noise and mottle are screen-only
// and change slowly; they are cached per screen size / quantised time / seed so the per-frame cost
// stays close to the field sampling and dot/grain terms, without changing any values.

use super::field::{InkField, Texel};
use super::math::{glsl_hash, glsl_vnoise, smoothstep, step};
use super::parallel::fill_rows;

/// The develop pass uniforms (`uRes`, `uPixelRatio`, `uTime`, `uFlow`, `uGrain`, `uDot`,
/// `uAngle`, `uFlood`, `uInvert`, `uSeed`, `uSeeThrough`, palette uniforms).
#[derive(Clone, Copy, Debug)]
pub struct DevelopParams {
    /// Output/field pixel size (`uRes`).
    pub res: [f32; 2],
    /// Render pixel ratio relative to CSS pixels (`uPixelRatio`).
    pub pixel_ratio: f32,
    /// Fluid time (`uTime`).
    pub time: f32,
    /// `uFlow` after the static/audio adjustment.
    pub flow: f32,
    pub grain: f32,
    /// Halftone grid pitch in CSS pixels (`DOT_SIZE * halftone`).
    pub dot: f32,
    /// Halftone grid angle in radians.
    pub angle: f32,
    /// `uFlood` (transition ink flood).
    pub flood: f32,
    /// 0 or 1; swaps paper and ink inside the shader.
    pub invert: f32,
    pub seed: f32,
    /// 0 draws opaque paper; 1 leaves only ink/accent/dots/marks (transparent playback page).
    pub see_through: f32,
    pub paper: [f32; 3],
    pub ink: [f32; 3],
    pub accent: [f32; 3],
    pub tone: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WarpKey {
    width: usize,
    height: usize,
    tq: u32,
    flow: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct NoiseKey {
    width: usize,
    height: usize,
    ratio: u32,
    seed: u32,
}

/// Screen-only develop textures cached across frames.
#[derive(Default)]
pub struct DevelopCache {
    warp_key: Option<WarpKey>,
    warp: Vec<[f32; 2]>,
    noise_key: Option<NoiseKey>,
    rough: Vec<f32>,
    mottle: Vec<f32>,
}

impl DevelopCache {
    fn prepare(&mut self, field: &InkField, params: &DevelopParams) {
        let width = field.width;
        let height = field.height;
        if width == 0 || height == 0 {
            return;
        }
        let count = width.saturating_mul(height);
        let ratio = if params.pixel_ratio.is_finite() && params.pixel_ratio > 1e-6 { params.pixel_ratio } else { 1.0 };
        let seed = if params.seed.is_finite() { params.seed } else { 0.0 };
        let tq = (params.time * 8.0).floor() / 8.0;
        let warp_key = WarpKey { width, height, tq: tq.to_bits(), flow: params.flow.to_bits() };
        if self.warp_key != Some(warp_key) || self.warp.len() != count {
            self.warp.resize(count, [0.0; 2]);
            let res_y = height as f32;
            let res_x = width as f32;
            let aspect = (res_x / res_y).max(1e-6);
            let flow = params.flow;
            let warp = &mut self.warp;
            fill_rows(warp, width, |y, row| {
                let v = 1.0 - (y as f32 + 0.5) / res_y;
                for (x, slot) in row.iter_mut().enumerate() {
                    let u = (x as f32 + 0.5) / res_x;
                    let px = u * aspect;
                    let py = v;
                    let wx = (glsl_vnoise(px * 3.2, py * 3.2 + tq * 0.16) - 0.5) * 0.024
                        + (glsl_vnoise(px * 9.0 + tq * 0.3, py * 9.0 + 3.0) - 0.5) * 0.007;
                    let wy = (glsl_vnoise(px * 3.2 + 17.3, py * 3.2 - tq * 0.13) - 0.5) * 0.024
                        + (glsl_vnoise(px * 9.0 + 31.7, py * 9.0 - tq * 0.27) - 0.5) * 0.007;
                    *slot = [wx * flow / aspect, wy * flow];
                }
            });
            self.warp_key = Some(warp_key);
        }

        let noise_key = NoiseKey { width, height, ratio: ratio.to_bits(), seed: seed.to_bits() };
        if self.noise_key != Some(noise_key) || self.rough.len() != count || self.mottle.len() != count {
            self.rough.resize(count, 0.0);
            self.mottle.resize(count, 0.0);
            let res_y = height as f32;
            let rough = &mut self.rough;
            fill_rows(rough, width, |y, row| {
                let frag_y = (res_y - y as f32 - 0.5) / ratio;
                for (x, slot) in row.iter_mut().enumerate() {
                    let frag_x = (x as f32 + 0.5) / ratio;
                    let low = glsl_vnoise(frag_x * 0.45 + seed * 91.0, frag_y * 0.45 + seed * 91.0) - 0.5;
                    let high =
                        glsl_hash((frag_x * 0.9).floor() + seed * 13.0, (frag_y * 0.9).floor() + seed * 13.0) - 0.5;
                    *slot = low * 0.16 + high * 0.08;
                }
            });
            let mottle = &mut self.mottle;
            fill_rows(mottle, width, |y, row| {
                let frag_y = (res_y - y as f32 - 0.5) / ratio;
                for (x, slot) in row.iter_mut().enumerate() {
                    let frag_x = (x as f32 + 0.5) / ratio;
                    *slot = glsl_vnoise(frag_x * 0.12 + seed * 50.0, frag_y * 0.12 + seed * 50.0);
                }
            });
            self.noise_key = Some(noise_key);
        }
    }
}

#[inline]
fn mix3(from: [f32; 3], to: [f32; 3], amount: f32) -> [f32; 3] {
    [from[0] + (to[0] - from[0]) * amount, from[1] + (to[1] - from[1]) * amount, from[2] + (to[2] - from[2]) * amount]
}

#[inline]
fn resolve_accent_color(texel: &Texel, fallback: [f32; 3]) -> [f32; 3] {
    // 这一处强调色的墨是什么颜色（关键字各有各的）；没有墨的地方用主题的强调色
    if texel.accent > 0.002 {
        [
            (texel.tint[0] / texel.accent).clamp(0.0, 1.0),
            (texel.tint[1] / texel.accent).clamp(0.0, 1.0),
            (texel.tint[2] / texel.accent).clamp(0.0, 1.0),
        ]
    } else {
        fallback
    }
}

struct Shader<'a> {
    field: &'a InkField,
    cache: &'a DevelopCache,
    params: &'a DevelopParams,
    width: usize,
    res_x: f32,
    res_y: f32,
    ratio: f32,
    inv_w: f32,
    inv_h: f32,
    css_w: f32,
    css_h: f32,
    fine_add: f32,
    speck_add: f32,
}

impl Shader<'_> {
    #[inline]
    fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let params = self.params;
        let fx = x as f32 + 0.5;
        let fy = y as f32 + 0.5;
        let v_uv_x = fx / self.res_x;
        let v_uv_y = 1.0 - fy / self.res_y;
        let frag_x = fx / self.ratio;
        let frag_y = (self.res_y - fy) / self.ratio;
        let index = y * self.width + x;
        let warp = self.cache.warp.get(index).copied().unwrap_or([0.0, 0.0]);
        let uv_x = v_uv_x + warp[0];
        let uv_y = v_uv_y + warp[1];
        let texel = self.field.sample_uv(uv_x, uv_y);
        let accent_color = resolve_accent_color(&texel, params.accent);
        let rough = self.cache.rough.get(index).copied().unwrap_or(0.0);
        let threshold = 0.5 + rough * params.grain;
        // Screen-space finite differences of the warped sample position (dFdx/dFdy of the field).
        let right_index = if x + 1 < self.width { index + 1 } else { index };
        let up_index = if y > 0 { index - self.width } else { index };
        let right_warp = self.cache.warp.get(right_index).copied().unwrap_or(warp);
        let up_warp = self.cache.warp.get(up_index).copied().unwrap_or(warp);
        let right = self.field.sample_ink_accent(v_uv_x + self.inv_w + right_warp[0], v_uv_y + right_warp[1]);
        let up = self.field.sample_ink_accent(v_uv_x + up_warp[0], v_uv_y + self.inv_h + up_warp[1]);
        let ink_field = texel.ink + params.flood;
        let ink_edge = ((right.0 - texel.ink).abs() + (up.0 - texel.ink).abs()).max(0.0001) * 0.75;
        let ink = smoothstep(threshold - ink_edge, threshold + ink_edge, ink_field);
        let accent_edge = ((right.1 - texel.accent).abs() + (up.1 - texel.accent).abs()).max(0.0001) * 0.75;
        let accent = smoothstep(threshold - accent_edge, threshold + accent_edge, texel.accent);

        let centered_x = v_uv_x - 0.5;
        let centered_y = v_uv_y - 0.5;
        let vignette = smoothstep(0.42, 1.0, (centered_x * centered_x + centered_y * centered_y).sqrt() * 1.3);
        let tone = (texel.tone * 0.9 + (texel.ink + texel.accent) * 0.5 + vignette * 0.3).clamp(0.0, 1.0);
        let grid_size = if params.dot.abs() > 1e-6 { params.dot } else { 1.0 };
        let cos = params.angle.cos();
        let sin = params.angle.sin();
        let gx = (frag_x * cos - frag_y * sin) / grid_size;
        let gy = (frag_x * sin + frag_y * cos) / grid_size;
        let radius = tone.sqrt() * 0.58;
        let soft = 0.9 / grid_size;
        let grid_x = gx - gx.floor() - 0.5;
        let grid_y = gy - gy.floor() - 0.5;
        let grid_distance = (grid_x * grid_x + grid_y * grid_y).sqrt();
        let dots = (1.0 - smoothstep(radius - soft, radius + soft, grid_distance)) * step(0.015, tone);

        let invert = params.invert;
        let paper = mix3(params.paper, params.ink, invert);
        let ink_color = mix3(params.ink, params.paper, invert);
        let mut color = mix3(paper, mix3(paper, params.tone, 0.82), dots);
        color = mix3(color, accent_color, accent);
        let accent_over_tone = dots * accent * smoothstep(0.85, 1.0, texel.tone);
        color = mix3(color, mix3(accent_color, ink_color, 0.4), accent_over_tone);
        color = mix3(color, ink_color, ink);

        let edge_x = frag_x.min(self.css_w - frag_x);
        let edge_y = frag_y.min(self.css_h - frag_y);
        let mark_x = step((edge_x - 18.0).abs(), 0.75) * step(18.0, edge_y) * step(edge_y, 34.0);
        let mark_y = step((edge_y - 18.0).abs(), 0.75) * step(18.0, edge_x) * step(edge_x, 34.0);
        let mark = mark_x.max(mark_y);
        color = mix3(color, ink_color, mark * 0.85);

        let fine = glsl_hash((frag_x / 1.4).floor() + self.fine_add, (frag_y / 1.4).floor() + self.fine_add);
        let mottle = self.cache.mottle.get(index).copied().unwrap_or(0.5);
        let speck_hash = glsl_hash((frag_x / 2.2).floor() + self.speck_add, (frag_y / 2.2).floor() + self.speck_add);
        let speck = step(0.988, speck_hash);
        let factor = 1.0 + ((fine - 0.5) * 0.22 + (mottle - 0.5) * 0.1) * params.grain;
        color[0] *= factor;
        color[1] *= factor;
        color[2] *= factor;
        let speck_mix = speck * 0.55 * params.grain.min(1.5);
        color = mix3(color, mix3(ink_color, paper, ink), speck_mix);

        let alpha = if params.see_through <= 0.0 {
            1.0
        } else {
            let inside = ink.max(accent).max((dots * 0.82).max(mark)).max(invert);
            1.0 + (inside - 1.0) * params.see_through
        };
        // iced composites straight alpha; the shader's colour is premultiplied for a WebGL canvas.
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        [channel(color[0]), channel(color[1]), channel(color[2]), channel(alpha)]
    }
}

/// Develops the field into `out` (RGBA8, top-down, `width * height * 4` bytes).
pub fn develop_into(field: &InkField, params: &DevelopParams, cache: &mut DevelopCache, out: &mut [u8]) {
    let width = field.width;
    let height = field.height;
    if width == 0 || height == 0 {
        return;
    }
    let row_len = width.saturating_mul(4);
    let expected = row_len.saturating_mul(height);
    if out.len() < expected {
        return;
    }
    cache.prepare(field, params);
    let out = &mut out[..expected];
    let ratio = if params.pixel_ratio.is_finite() && params.pixel_ratio > 1e-6 { params.pixel_ratio } else { 1.0 };
    let res_x = params.res[0];
    let res_y = params.res[1];
    let beat = (params.time * 6.0).floor();
    let shader = Shader {
        field,
        cache: &*cache,
        params,
        width,
        res_x,
        res_y,
        ratio,
        inv_w: 1.0 / res_x,
        inv_h: 1.0 / res_y,
        css_w: res_x / ratio,
        css_h: res_y / ratio,
        fine_add: beat * 7.13 + params.seed * 3.0,
        speck_add: beat * 3.7 + 0.5,
    };
    fill_rows(out, row_len, |y, row| {
        for x in 0..width {
            let rgba = shader.pixel(x, y);
            let at = x * 4;
            row[at] = rgba[0];
            row[at + 1] = rgba[1];
            row[at + 2] = rgba[2];
            row[at + 3] = rgba[3];
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
        ([0.9, 0.86, 0.8], [0.06, 0.07, 0.1], [0.85, 0.22, 0.12], [0.45, 0.42, 0.4])
    }

    fn params(width: usize, height: usize) -> DevelopParams {
        let (paper, ink, accent, tone) = palette();
        DevelopParams {
            res: [width as f32, height as f32],
            pixel_ratio: 1.0,
            time: 0.0,
            flow: 0.0,
            grain: 0.0,
            dot: 7.0,
            angle: 0.0,
            flood: 0.0,
            invert: 0.0,
            seed: 0.25,
            see_through: 0.0,
            paper,
            ink,
            accent,
            tone,
        }
    }

    fn field(width: usize, height: usize, texel: Texel) -> InkField {
        let mut field = InkField::default();
        field.begin(width, height);
        field.pixels.fill(texel);
        field
    }

    fn develop(field: &InkField, params: &DevelopParams) -> Vec<u8> {
        let mut out = vec![0u8; field.width * field.height * 4];
        let mut cache = DevelopCache::default();
        develop_into(field, params, &mut cache, &mut out);
        out
    }

    fn pixel_at(out: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
        let at = (y * width + x) * 4;
        [out[at], out[at + 1], out[at + 2], out[at + 3]]
    }

    fn close(actual: [u8; 4], expected: [f32; 4]) -> bool {
        actual.iter().zip(expected.iter()).all(|(a, e)| (f32::from(*a) - e * 255.0).abs() <= 1.5)
    }

    #[test]
    fn uniform_ink_and_empty_paper_develop_to_the_palette() {
        let (paper, ink, _, _) = palette();
        let p = params(64, 64);
        let empty = field(64, 64, Texel::default());
        let out = develop(&empty, &p);
        let center = pixel_at(&out, 64, 32, 32);
        assert!(close(center, [paper[0], paper[1], paper[2], 1.0]), "center paper: {center:?}");

        let inked = field(64, 64, Texel { ink: 1.0, ..Texel::default() });
        let out = develop(&inked, &p);
        let center = pixel_at(&out, 64, 32, 32);
        assert!(close(center, [ink[0], ink[1], ink[2], 1.0]), "center ink: {center:?}");
    }

    #[test]
    fn inversion_swaps_paper_and_ink_in_the_shader() {
        let (paper, ink, _, _) = palette();
        let mut p = params(32, 32);
        p.invert = 1.0;
        let inked = field(32, 32, Texel { ink: 1.0, ..Texel::default() });
        let out = develop(&inked, &p);
        let center = pixel_at(&out, 32, 16, 16);
        assert!(close(center, [paper[0], paper[1], paper[2], 1.0]), "inverted ink: {center:?}");
        let empty = field(32, 32, Texel::default());
        let out = develop(&empty, &p);
        let center = pixel_at(&out, 32, 16, 16);
        assert!(close(center, [ink[0], ink[1], ink[2], 1.0]), "inverted paper: {center:?}");
    }

    #[test]
    fn flood_adds_to_ink_and_fills_the_screen() {
        let (_, ink, _, _) = palette();
        let mut p = params(32, 32);
        p.flood = 1.0;
        let empty = field(32, 32, Texel::default());
        let out = develop(&empty, &p);
        for (x, y) in [(16, 16), (1, 1), (30, 30)] {
            let texel = pixel_at(&out, 32, x, y);
            assert!(close(texel, [ink[0], ink[1], ink[2], 1.0]), "flood at {x},{y}: {texel:?}");
        }
    }

    #[test]
    fn halftone_dots_paint_tone_only_inside_the_rotated_grid_circles() {
        let (paper, _, _, tone_palette) = palette();
        let p = params(64, 64);
        let toned = field(64, 64, Texel { tone: 0.1, ..Texel::default() });
        let out = develop(&toned, &p);
        // Dot centre at CSS (31.5, 31.5) bottom-origin (top-down y = 32).
        let dot = pixel_at(&out, 64, 31, 32);
        let dotted = mix3(paper, tone_palette, 0.82);
        assert!(close(dot, [dotted[0], dotted[1], dotted[2], 1.0]), "dot centre: {dot:?}");
        // Grid corner between dots at CSS (31.5, 28.5): straight paper.
        let gap = pixel_at(&out, 64, 31, 35);
        assert!(close(gap, [paper[0], paper[1], paper[2], 1.0]), "dot gap: {gap:?}");
    }

    #[test]
    fn accent_colour_comes_from_the_tint_ratio_and_falls_back_to_the_palette() {
        let (_, _, accent, _) = palette();
        let p = params(32, 32);
        let tinted = field(32, 32, Texel { ink: 0.0, tone: 0.0, accent: 2.0, tint: [1.0, 0.4, 0.2] });
        let out = develop(&tinted, &p);
        let center = pixel_at(&out, 32, 16, 16);
        assert!(close(center, [0.5, 0.2, 0.1, 1.0]), "tinted accent: {center:?}");

        let empty = Texel::default();
        assert_eq!(resolve_accent_color(&empty, accent), accent);
        let zero_tint = Texel { ink: 0.0, tone: 0.0, accent: 1.0, tint: [0.0; 3] };
        assert_eq!(resolve_accent_color(&zero_tint, accent), [0.0; 3]);
    }

    #[test]
    fn accent_blobs_over_unsung_text_use_the_forty_percent_ink_mix() {
        let (_, ink, accent_color, _) = palette();
        let p = params(32, 32);
        let full = field(32, 32, Texel { ink: 0.0, tone: 1.0, accent: 1.0, tint: accent_color });
        let out = develop(&full, &p);
        let center = pixel_at(&out, 32, 16, 16);
        let mixed = mix3(accent_color, ink, 0.4);
        assert!(close(center, [mixed[0], mixed[1], mixed[2], 1.0]), "accent-over-tone: {center:?}");
    }

    #[test]
    fn corner_crop_marks_sit_at_eighteen_to_thirty_four_css_pixels() {
        let (paper, ink, _, _) = palette();
        let p = params(64, 64);
        let empty = field(64, 64, Texel::default());
        let out = develop(&empty, &p);
        // Top-down y=38 corresponds to bottom-origin frag.y=25.5; x=17 gives frag.x=17.5.
        let mark = pixel_at(&out, 64, 17, 38);
        let expected = mix3(paper, ink, 0.85);
        assert!(close(mark, [expected[0], expected[1], expected[2], 1.0]), "mark pixel: {mark:?}");
        let plain = pixel_at(&out, 64, 15, 38);
        assert!(close(plain, [paper[0], paper[1], paper[2], 1.0]), "plain pixel: {plain:?}");
    }

    #[test]
    fn grain_is_silent_when_zero_and_alters_the_picture_when_enabled() {
        let empty = field(64, 64, Texel { tone: 0.4, ..Texel::default() });
        let zero_a = params(64, 64);
        let mut zero_b = zero_a;
        zero_b.seed = 0.75;
        let out_a = develop(&empty, &zero_a);
        let out_b = develop(&empty, &zero_b);
        assert_eq!(out_a, out_b, "grain 0 and flow 0 must not depend on the seed");

        let mut grainy = zero_a;
        grainy.grain = 1.0;
        let out_grain = develop(&empty, &grainy);
        assert_ne!(out_a, out_grain);
    }

    #[test]
    fn flow_warp_shifts_the_sampled_field_and_quantises_time() {
        let mut gradient = InkField::default();
        gradient.begin(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let ink = (x as f32 + 0.5) / 64.0;
                gradient.pixels[y * 64 + x] = Texel { ink, tone: 0.5, accent: 0.0, tint: [0.0; 3] };
            }
        }
        let still = params(64, 64);
        let out_still = develop(&gradient, &still);

        let mut flowing = still;
        flowing.flow = 1.0;
        flowing.time = 1.0;
        let out_flow = develop(&gradient, &flowing);
        assert_ne!(out_still, out_flow);

        let mut same_tick = flowing;
        same_tick.time = 1.04;
        let mut cache_a = DevelopCache::default();
        let mut cache_b = DevelopCache::default();
        let mut a = vec![0u8; 64 * 64 * 4];
        let mut b = vec![0u8; 64 * 64 * 4];
        develop_into(&gradient, &flowing, &mut cache_a, &mut a);
        develop_into(&gradient, &same_tick, &mut cache_b, &mut b);
        assert_eq!(a, b, "inside one 1/8s flow tick the picture is identical");

        cache_a.prepare(&gradient, &flowing);
        let first = cache_a.warp_key;
        cache_a.prepare(&gradient, &same_tick);
        assert_eq!(cache_a.warp_key, first, "warp texture is reused inside a tick");
        let mut next_tick = same_tick;
        next_tick.time = 1.13;
        cache_a.prepare(&gradient, &next_tick);
        assert_ne!(cache_a.warp_key, first, "warp texture refreshes on the next tick");
    }

    #[test]
    fn see_through_keeps_only_ink_and_marks_with_alpha() {
        let mut p = params(32, 32);
        p.see_through = 1.0;
        let empty = field(32, 32, Texel::default());
        let out = develop(&empty, &p);
        let center = pixel_at(&out, 32, 16, 16);
        assert_eq!(center[3], 0, "empty paper is transparent when see-through");

        let inked = field(32, 32, Texel { ink: 1.0, ..Texel::default() });
        let out = develop(&inked, &p);
        let center = pixel_at(&out, 32, 16, 16);
        assert_eq!(center[3], 255);
    }
}
