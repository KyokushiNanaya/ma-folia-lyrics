// Deterministic seed hashing shared by the newer lyric styles.
// Port of the original `visualizerSeedHash.ts`: FNV-1a over UTF-16 code units and
// mulberry32 streams, so seeded choices match the original frames.

/// FNV-1a 32-bit hash of a string, over UTF-16 code units like JavaScript's `charCodeAt`.
pub fn hash(value: &str) -> u32 {
    let mut hash = 2_166_136_261_u32;
    for unit in value.encode_utf16() {
        hash ^= u32::from(unit);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

/// Mixes a numeric seed with a salt so unrelated subsystems choose independently.
pub fn mix(seed: u32, salt: u32) -> u32 {
    (seed ^ salt).wrapping_mul(2_654_435_761)
}

/// Deterministic 0..1 jitter for an element index.
pub fn hash01(seed: u32, index: u32, salt: u32) -> f32 {
    mix(seed.wrapping_add((index + 1).wrapping_mul(97)), salt) as f32 / 4_294_967_296.0
}

/// A mulberry32 stream. Numeric seeds are used directly; strings are FNV-1a hashed.
#[derive(Debug, Clone)]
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

    pub fn next_f32(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut value = (self.state ^ (self.state >> 15)).wrapping_mul(1 | self.state);
        value = (value.wrapping_add((value ^ (value >> 7)).wrapping_mul(61 | value))) ^ value;
        ((value ^ (value >> 14)) as f32) / 4_294_967_296.0
    }

    pub fn index(&mut self, len: usize) -> usize {
        if len == 0 { 0 } else { (self.next_f32() * len as f32) as usize % len }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_hash_is_stable_for_ascii_and_unicode() {
        assert_eq!(hash(""), 2_166_136_261);
        assert_eq!(hash("a"), 0xe40c_292c);
        assert_ne!(hash("花火"), hash("hanabi"));
    }

    #[test]
    fn rng_is_deterministic_and_bounded() {
        let mut a = Rng::new("hanabi");
        let mut b = Rng::new("hanabi");
        for _ in 0..16 {
            let value = a.next_f32();
            assert_eq!(value.to_bits(), b.next_f32().to_bits());
            assert!((0.0..1.0).contains(&value));
        }
        let mut stream = Rng::new("x");
        for _ in 0..4 {
            stream.next_f32();
        }
        assert!((0.0..1.0).contains(&stream.next_f32()));
    }
}
