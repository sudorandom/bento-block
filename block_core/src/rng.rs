/// Default non-zero seed used when 0 is supplied to [`XorShift32`].
pub const DEFAULT_SEED: u32 = 0x6D2B_79F5;

/// Fast 32-bit XorShift PRNG suited for `#![no_std]` and ARM7TDMI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XorShift32(pub u32);

impl XorShift32 {
    /// Creates a new generator, mapping a zero seed to [`DEFAULT_SEED`].
    pub const fn new(seed: u32) -> Self {
        Self(if seed == 0 { DEFAULT_SEED } else { seed })
    }

    /// Generates the next pseudo-random `u32`.
    pub fn next_u32(&mut self) -> u32 {
        let mut x = if self.0 == 0 { DEFAULT_SEED } else { self.0 };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Generates a pseudo-random integer in `0..max` (returns `0` if `max <= 1`).
    ///
    /// Uses 32x32->64 multiply-shift instead of division for speed on ARM7TDMI.
    pub fn next_range(&mut self, max: u32) -> u32 {
        if max <= 1 {
            return 0;
        }
        let v = self.next_u32() as u64;
        ((v * (max as u64)) >> 32) as u32
    }
}
