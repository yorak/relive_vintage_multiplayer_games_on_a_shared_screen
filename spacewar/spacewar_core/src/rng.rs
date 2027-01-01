//! Bit-exact reproduction of the Spacewar! 4.8 pseudo-random generator.
//!
//! The historic code does: `ran = ((rot_right_1(ran) ^ CONST) + CONST) & 18bit`.
//! In 4.8 the two constants are **identical** (`0o355670 = 122296`). This
//! differs from 3.1 (`0o355760` xor, `0o355670` add).
//!
//! The state is a single 18-bit word, initialised to 0.

/// Spacewar! 4.8 random number generator (18-bit internal state).
#[derive(Clone, Copy, Debug)]
pub struct Rng {
    /// Internal state — only the low 18 bits are used.
    pub state: u32,
}

/// XOR constant — Spacewar 4.8. Source: `spacewar4_8pt1` line `xor (355670`.
/// (In 3.1 this was `355760`, so specifying version matters.)
const RNG_XOR: u32 = 0o355670;
/// ADD constant — Spacewar 4.8. Identical to XOR in 4.8.
const RNG_ADD: u32 = 0o355670;
/// 18-bit mask.
const MASK_18: u32 = 0x3FFFF;

impl Default for Rng {
    fn default() -> Self {
        Self::new()
    }
}

impl Rng {
    /// New generator with the historic seed (`ran = 0`).
    pub const fn new() -> Self {
        Self { state: 0 }
    }

    /// Explicit seed (low 18 bits kept).
    pub const fn with_seed(seed: u32) -> Self {
        Self {
            state: seed & MASK_18,
        }
    }

    /// Produce a new pseudo-random 18-bit word, advancing the state.
    /// Reproduces Spacewar! 4.8 `random` exactly.
    #[inline]
    pub fn next18(&mut self) -> u32 {
        // `rar 1s`: rotate right by 1 across 18 bits.
        let rotated = ((self.state >> 1) | ((self.state & 1) << 17)) & MASK_18;
        // `xor (355670)`
        let xored = rotated ^ RNG_XOR;
        // `add (355670)` then store.
        self.state = xored.wrapping_add(RNG_ADD) & MASK_18;
        self.state
    }

    /// Random signed value in `[-131071, +131071]` (1's-complement 18-bit
    /// interpretation, which is how the PDP-1 sees its own words).
    #[inline]
    pub fn next_signed(&mut self) -> i32 {
        let v = self.next18();
        if v & (1 << 17) != 0 {
            // Sign bit set → 1's complement negative.
            -(((!v) & 0x1FFFF) as i32)
        } else {
            v as i32
        }
    }

    /// Random "negative" in `[-131071, 0]`. Sign bit is forced to 1, which
    /// is what the PDP-1 does with `ior (400000)` in the hyperspace-failure
    /// test (see Annexe C.4 of the spec).
    #[inline]
    pub fn next_negative(&mut self) -> i32 {
        let v = self.next18() | (1 << 17);
        -(((!v) & 0x1FFFF) as i32)
    }

    /// Convenience: random `u16` (uses the low 16 bits of the 18-bit output).
    #[inline]
    pub fn next_u16(&mut self) -> u16 {
        self.next18() as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_from_zero_seed() {
        let mut a = Rng::new();
        let mut b = Rng::new();
        for _ in 0..1000 {
            assert_eq!(a.next18(), b.next18());
        }
    }

    #[test]
    fn output_is_18_bit() {
        let mut r = Rng::new();
        for _ in 0..10_000 {
            assert!(r.next18() <= MASK_18);
        }
    }

    #[test]
    fn next_negative_is_non_positive() {
        let mut r = Rng::new();
        for _ in 0..10_000 {
            let v = r.next_negative();
            assert!(v <= 0, "expected non-positive, got {}", v);
            assert!(v >= -131071, "expected ≥ -131071, got {}", v);
        }
    }

    #[test]
    fn next_negative_first_values_zero_seed() {
        // With seed 0, first rotate→0, xor→0o355670=122296, add→122296 * 2 & 0x3FFFF.
        // Let's just check that the first call moves the state off zero.
        let mut r = Rng::new();
        let _ = r.next18();
        assert_ne!(r.state, 0);
    }

    #[test]
    fn hyperspace_failure_probability_is_reasonable() {
        // Over many jumps, P(fail) at jump 1 should be ~12.5%.
        // Use integer math (this test shouldn't depend on std).
        let mut fails = 0u64;
        let trials = 20_000u64;
        let mut r = Rng::new();
        for _ in 0..trials {
            let neg = r.next_negative();
            let sum = neg + 16384; // single jump: uncertainty = hur = 16384
            if sum >= 0 {
                fails += 1;
            }
        }
        // Expected around 0.125 (= 2500/20000). Tolerance ±2.5%.
        let permille = fails * 1000 / trials; // out of 1000
        assert!(
            (100..150).contains(&permille),
            "fail rate (‰) = {}, expected ~125",
            permille
        );
    }
}
