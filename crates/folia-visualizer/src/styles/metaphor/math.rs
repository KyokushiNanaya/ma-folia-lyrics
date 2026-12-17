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

fn fract_f32(value: f32) -> f32 {
    value - value.floor()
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

/// The flow-field sampling offset for a screen point, in screen UV units.
pub fn flow_warp(uv_x: f32, uv_y: f32, aspect: f32, fluid_time: f64, flow: f32) -> [f32; 2] {
    let tq = ((fluid_time * 8.0).floor() / 8.0) as f32;
    let px = uv_x * aspect;
    let py = uv_y;
    let wx = (glsl_vnoise(px * 3.2, py * 3.2 + tq * 0.16) - 0.5) * 0.024
        + (glsl_vnoise(px * 9.0 + tq * 0.3, py * 9.0 + 3.0) - 0.5) * 0.007;
    let wy = (glsl_vnoise(px * 3.2 + 17.3, py * 3.2 - tq * 0.13) - 0.5) * 0.024
        + (glsl_vnoise(px * 9.0 + 31.7, py * 9.0 - tq * 0.27) - 0.5) * 0.007;
    [wx * flow / aspect.max(0.0001), wy * flow]
}

/// The shared hand-wobble displacement field of shapes and note glyphs.
pub fn shake_field(world_x: f64, world_y: f64, fluid_time: f64) -> [f64; 2] {
    let t = (fluid_time * 8.0).floor() / 8.0;
    let x = world_x;
    let y = world_y;
    let sx = (y * 1.7 + t * 0.35).sin() + (x * 0.9 - t * 0.2).sin();
    let sy = (x * 1.3 - t * 0.3).sin() + (y * 1.1 + t * 0.25).sin();
    let mut shake_x =
        sx * 0.5 + 0.32 * (y * 7.1 + x * 2.3 + t * 0.6).sin() + 0.12 * ((y * 37.0 + x * 17.0).sin() + (x * 53.0).sin());
    let mut shake_y =
        sy * 0.5 + 0.32 * (x * 6.3 - y * 1.9 - t * 0.5).sin() + 0.12 * ((x * 41.0 - y * 13.0).sin() + (y * 59.0).sin());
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
        for (x, y) in [(0.0, 0.0), (1.25, 7.5), (128.0, 720.0)] {
            let a = glsl_vnoise(x, y);
            let b = glsl_vnoise(x, y);
            assert_eq!(a, b);
            assert!((0.0..=1.0).contains(&a));
            assert!((0.0..=1.0).contains(&glsl_hash(x, y)));
        }
    }
}
