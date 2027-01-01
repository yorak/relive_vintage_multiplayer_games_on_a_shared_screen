//! Fixed-point Q16.16 arithmetic, integer square root.
//!
//! Replaces the PDP-1's `mpy`, `idv`, `sqt` (cf. Annexe K.7).
//!
//! All functions are `#[inline]` and const-friendly where possible.

use crate::types::{Fp, FP_ONE};

/// Multiply two Q16.16 numbers, widening through `i64` to avoid overflow.
/// Result is truncated toward zero (arithmetic right shift of a negative
/// value *rounds towards −∞*, which is close enough for gameplay).
#[inline]
pub fn fp_mul(a: Fp, b: Fp) -> Fp {
    (((a as i64) * (b as i64)) >> 16) as Fp
}

/// Divide two Q16.16 numbers, widening through `i64`.
/// Returns 0 on division by zero (the PDP-1 would trap/halt — we just
/// clamp because halting the game loop isn't an option).
#[inline]
pub fn fp_div(a: Fp, b: Fp) -> Fp {
    if b == 0 {
        return 0;
    }
    (((a as i64) << 16) / (b as i64)) as Fp
}

/// Integer square root: ⌊√n⌋.
/// Newton-Raphson with a bit-level initial estimate.  Converges in
/// ≤ 5 iterations for any `u64` (the old code started from `x = n`,
/// which needed ~25 iterations for the `r² << 16` values gravity
/// passes in — roughly 2^33..2^47 — because each early step merely
/// halves `x`).
pub fn isqrt(n: u64) -> u32 {
    if n == 0 {
        return 0;
    }
    // Place the initial guess within a factor of √2 of the answer.
    // `bits` = position of the highest set bit (1..=64).
    // √n has roughly `bits/2` bits; rounding up guarantees x₀ ≥ √n,
    // which is what the `while y < x` convergence test requires.
    let bits = 64 - n.leading_zeros(); // 1..=64
    let mut x = 1u64 << bits.div_ceil(2); // guaranteed ≥ ⌊√n⌋
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            break;
        }
        x = y;
    }
    x as u32
}

/// `1 / sqrt(x² + y²)` in Q16.16, for gravity & normalization.
/// Returns 0 if `x = y = 0` (to avoid division by zero).
pub fn inv_sqrt_q16(x: Fp, y: Fp) -> Fp {
    let r2 = fp_mul(x, x).saturating_add(fp_mul(y, y));
    if r2 <= 0 {
        return 0;
    }
    // r² is in Q16.16. To get r in Q16.16, we need √(r² in Q16.16).
    // If r² = R * 2^16, then r = √(R * 2^16) = √R * 2^8.
    // We want r in Q16.16 = r_real * 2^16 = √R * 2^8 * 2^0.
    // Hmm, that's not quite right. Let's do it properly:
    //   r_real = √(r²_real) ; r²_q16 = r²_real * 2^16.
    //   r_q16 = r_real * 2^16 = √(r²_real) * 2^16 = √(r²_q16 * 2^16) = √r²_q16 * 2^8.
    // So: r_q16 = isqrt(r²_q16) << 8. Wait — that would shift √R * 2^8 right by 0 bits, giving √R * 2^8 — which is off by 2^8 compared to desired r_q16 = √R * 2^16.
    //
    // The cleanest trick: take r²_q16 as a u64, shift LEFT by 16 (giving
    // r²_real * 2^32), take isqrt → that's r_real * 2^16 = r_q16.
    let r2_shifted = (r2 as u64).wrapping_shl(16);
    let r_q16 = isqrt(r2_shifted) as Fp;
    if r_q16 == 0 {
        return 0;
    }
    fp_div(FP_ONE, r_q16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fp_mul_sanity() {
        // 2.0 × 3.5 = 7.0
        let a = 2 * FP_ONE;
        let b = 3 * FP_ONE + FP_ONE / 2;
        assert_eq!(fp_mul(a, b), 7 * FP_ONE);
    }

    #[test]
    fn fp_mul_negative() {
        let a = -FP_ONE; // -1
        let b = FP_ONE / 2; // 0.5
        assert_eq!(fp_mul(a, b), -FP_ONE / 2);
    }

    #[test]
    fn fp_div_sanity() {
        // 1.0 / 4.0 = 0.25
        assert_eq!(fp_div(FP_ONE, 4 * FP_ONE), FP_ONE / 4);
    }

    #[test]
    fn fp_div_by_zero_is_zero() {
        assert_eq!(fp_div(FP_ONE, 0), 0);
    }

    #[test]
    fn isqrt_perfect_squares() {
        assert_eq!(isqrt(0), 0);
        assert_eq!(isqrt(1), 1);
        assert_eq!(isqrt(4), 2);
        assert_eq!(isqrt(9), 3);
        assert_eq!(isqrt(100), 10);
        assert_eq!(isqrt(65536), 256);
        assert_eq!(isqrt(1_000_000), 1000);
    }

    #[test]
    fn isqrt_flooring() {
        // √2 ≈ 1.414 → floor = 1
        assert_eq!(isqrt(2), 1);
        assert_eq!(isqrt(3), 1);
        // √99 ≈ 9.94 → 9
        assert_eq!(isqrt(99), 9);
    }

    #[test]
    fn inv_sqrt_at_unit_distance() {
        // At (1.0, 0) → 1/1 = 1
        let r = inv_sqrt_q16(FP_ONE, 0);
        // Tolerance because of isqrt rounding.
        assert!((r - FP_ONE).abs() < 256, "got {}", r);
    }
}
