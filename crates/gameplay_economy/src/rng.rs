//! Deterministic, cross-architecture PRNG (SplitMix64).
//!
//! Avoids platform-dependent libm transcendentals and external RNG crate bloat
//! so fixed-seed demo runs behave identically on x86_64 Linux, Windows, and
//! Apple Silicon (`aarch64-apple-darwin`).

/// Small, fast, deterministic SplitMix64 generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in `[0.0, 1.0)` built from exact 24-bit integer mantissa.
    pub fn next_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) / ((1u32 << 24) as f32)
    }

    /// Uniform float in `[-1.0, 1.0)`.
    pub fn next_signed_f32(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    /// Bell-shaped sample in `[-2.0, 2.0]` via sum of 4 centered uniforms.
    /// Zero transcendentals so it stays deterministic across CPUs.
    pub fn next_bell_f32(&mut self) -> f32 {
        let sum = self.next_f32() + self.next_f32() + self.next_f32() + self.next_f32();
        sum - 2.0
    }

    /// Uniform index in `0..upper` (returns 0 if `upper == 0`).
    pub fn range_usize(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        (self.next_u64() as usize) % upper
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_core::config::DEMO_SEED;

    #[test]
    fn identical_seeds_produce_identical_sequences() {
        let mut a = SeededRng::new(DEMO_SEED);
        let mut b = SeededRng::new(DEMO_SEED);
        for _ in 0..128 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn float_ranges_stay_in_bounds() {
        let mut rng = SeededRng::new(DEMO_SEED);
        for _ in 0..1024 {
            let u = rng.next_f32();
            assert!((0.0..1.0).contains(&u));
            let s = rng.next_signed_f32();
            assert!((-1.0..1.0).contains(&s));
            let bell = rng.next_bell_f32();
            assert!((-2.0..=2.0).contains(&bell));
        }
    }
}
