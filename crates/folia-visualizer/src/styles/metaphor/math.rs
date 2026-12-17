// Numeric helpers and deterministic randomness for the Metaphor port.

use crate::seed::hash;

pub const TAU: f64 = std::f64::consts::TAU;

pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.clamp(min, max)
}

pub fn clamp01(value: f64) -> f64 {
    clamp(value, 0.0, 1.0)
}

pub fn lerp(from: f64, to: f64, amount: f64) -> f64 {
    from + (to - from) * amount
}

pub fn ease_out_cubic(value: f64) -> f64 {
    let value = clamp01(value);
    1.0 - (1.0 - value).powi(3)
}

/// `Math.round` for positive finite values.
pub fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn fract(value: f64) -> f64 {
    value - value.floor()
}

/// mulberry32, the exact stream of the original `createVisualizerRng`.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn new(seed: &str) -> Self {
        Self { state: hash(seed) }
    }

    #[cfg(test)]
    pub fn from_number(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn next(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut value = (self.state ^ (self.state >> 15)).wrapping_mul(1 | self.state);
        value = value.wrapping_add((value ^ (value >> 7)).wrapping_mul(61 | value)) ^ value;
        f64::from(value ^ (value >> 14)) / 4_294_967_296.0
    }

    pub fn span(&mut self, min: f64, max: f64) -> f64 {
        min + self.next() * (max - min)
    }

    pub fn index(&mut self, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        ((self.next() * len as f64).floor() as usize).min(len - 1)
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        if items.len() < 2 {
            return;
        }
        for index in (1..items.len()).rev() {
            let other = self.index(index + 1);
            items.swap(index, other);
        }
    }
}

pub fn fract_f32(value: f32) -> f32 {
    value - value.floor()
}

/// GLSL `step(edge, x)`: 0 below the edge, 1 at or above it.
pub fn step(edge: f32, value: f32) -> f32 {
    if value < edge { 0.0 } else { 1.0 }
}

/// GLSL `smoothstep`. The shader never passes an inverted range; equal edges fall back to a step.
pub fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-12 {
        return step(edge0, value);
    }
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The develop shader's `hash(vec2)` (no sin; stable at pixel coordinates).
pub fn glsl_hash(x: f32, y: f32) -> f32 {
    let mut qx = fract_f32(x * 0.1031);
    let mut qy = fract_f32(y * 0.1031);
    let mut qz = fract_f32(x * 0.1031);
    let dot = qx * (qy + 33.33) + qy * (qz + 33.33) + qz * (qx + 33.33);
    qx += dot;
    qy += dot;
    qz += dot;
    fract_f32((qx + qy) * qz)
}

/// The develop shader's 2D value noise `vnoise(vec2)`.
pub fn glsl_vnoise(x: f32, y: f32) -> f32 {
    let ix = x.floor();
    let iy = y.floor();
    let mut fx = x - ix;
    let mut fy = y - iy;
    fx = fx * fx * (3.0 - 2.0 * fx);
    fy = fy * fy * (3.0 - 2.0 * fy);
    let a = glsl_hash(ix, iy);
    let b = glsl_hash(ix + 1.0, iy);
    let c = glsl_hash(ix, iy + 1.0);
    let d = glsl_hash(ix + 1.0, iy + 1.0);
    (a + (b - a) * fx) + ((c + (d - c) * fx) - (a + (b - a) * fx)) * fy
}

/// The shader's quantised wobble clock: `floor(time * 8) / 8`.
pub fn shake_time(fluid_time: f64) -> f32 {
    ((fluid_time * 8.0).floor() / 8.0) as f32
}

/// The shared hand-wobble displacement field of shapes and note glyphs, evaluated in f32 at an
/// already-quantised `shake_time`. Returns the displacement scaled by the shader's 0.05
/// world-unit base (callers multiply by the `uWobble` flow factor).
pub fn shake_field_f32(x: f32, y: f32, tq: f32) -> [f32; 2] {
    let sx = (y * 1.7 + tq * 0.35).sin() + (x * 0.9 - tq * 0.2).sin();
    let sy = (x * 1.3 - tq * 0.3).sin() + (y * 1.1 + tq * 0.25).sin();
    let mut shake_x = sx * 0.5
        + 0.32 * (y * 7.1 + x * 2.3 + tq * 0.6).sin()
        + 0.12 * ((y * 37.0 + x * 17.0).sin() + (x * 53.0).sin());
    let mut shake_y = sy * 0.5
        + 0.32 * (x * 6.3 - y * 1.9 - tq * 0.5).sin()
        + 0.12 * ((x * 41.0 - y * 13.0).sin() + (y * 59.0).sin());
    shake_x *= 0.05;
    shake_y *= 0.05;
    [shake_x, shake_y]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_deterministic_and_bounded() {
        let mut first = Rng::new("");
        let mut second = Rng::new("");
        for _ in 0..16 {
            let a = first.next();
            let b = second.next();
            assert_eq!(a.to_bits(), b.to_bits());
            assert!((0.0..1.0).contains(&a));
        }
        let mut from_number = Rng::from_number(7);
        assert!((0.0..1.0).contains(&from_number.next()));
    }

    #[test]
    fn glsl_noise_is_bounded_and_deterministic() {
        assert_eq!(glsl_hash(0.0, 0.0), 0.0);
        assert_eq!(glsl_vnoise(0.0, 0.0), 0.0);
        for (x, y) in [(0.0, 0.0), (1.25, 7.5), (128.0, 720.0)] {
            let a = glsl_vnoise(x, y);
            let b = glsl_vnoise(x, y);
            assert_eq!(a, b);
            assert!((0.0..=1.0).contains(&a));
            assert!((0.0..=1.0).contains(&glsl_hash(x, y)));
        }
    }

    #[test]
    fn smoothstep_and_step_follow_the_shader_semantics() {
        assert_eq!(step(0.5, 0.4), 0.0);
        assert_eq!(step(0.5, 0.5), 1.0);
        assert_eq!(step(0.5, 0.6), 1.0);
        assert!((smoothstep(0.0, 1.0, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(smoothstep(0.0, 1.0, -1.0), 0.0);
        assert_eq!(smoothstep(0.0, 1.0, 2.0), 1.0);
        assert_eq!(smoothstep(0.5, 0.5, 0.5), 1.0);
        assert_eq!(smoothstep(0.5, 0.5, 0.4), 0.0);
    }

    #[test]
    fn shake_field_is_zero_at_the_origin_only_when_the_field_cancels() {
        let tq = shake_time(12.345);
        let first = shake_field_f32(0.0, 0.0, tq);
        let second = shake_field_f32(0.0, 0.0, tq);
        assert_eq!(first, second);
        assert!(first[0].is_finite() && first[1].is_finite());
        assert!(first[0].abs() <= 0.05 * 1.56 + 1e-4);
        assert!(first[1].abs() <= 0.05 * 1.56 + 1e-4);
        let moved = shake_field_f32(1.25, -2.5, tq);
        assert_ne!(first, moved);
        let quantised = shake_time(12.345);
        let next = shake_field_f32(1.25, -2.5, quantised + 0.125);
        assert_ne!(moved, next);
    }
}
