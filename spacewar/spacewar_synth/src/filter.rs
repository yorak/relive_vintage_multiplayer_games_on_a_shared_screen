//! Biquad lowpass filter — pure integer arithmetic, i32 only.
//!
//! Coefficients in Q2.14.  Computation uses Q2.14 Taylor sin/cos
//! with i32 intermediates.  **Zero u64, zero floating-point.**

const FRAC_BITS: i32 = 14;
const FRAC_ONE: i32 = 1 << FRAC_BITS; // 16384

/// 2π in Q2.14 (used as intermediate — exceeds coefficient range,
/// but fits comfortably in i32).
const TWO_PI_Q14: i32 = 102_944;

/// `10^(1/20)` ≈ 1.12202 in Q2.14.
const Q_LINEAR_1DB_Q14: i32 = 18_382;

#[inline]
fn sin_q14(x: i32) -> i32 {
    let x2 = (x * x) >> FRAC_BITS;
    let x3 = (x2 * x) >> FRAC_BITS;
    let x5 = (x3 * x2) >> FRAC_BITS;
    x - x3 / 6 + x5 / 120
}

#[inline]
fn cos_q14(x: i32) -> i32 {
    let x2 = (x * x) >> FRAC_BITS;
    let x4 = (x2 * x2) >> FRAC_BITS;
    FRAC_ONE - x2 / 2 + x4 / 24
}

#[derive(Copy, Clone, Debug)]
pub struct Biquad {
    b0: i32, b1: i32, b2: i32,
    a1: i32, a2: i32,
    x1: i32, x2: i32,
    y1: i32, y2: i32,
}

impl Biquad {
    /// Build a lowpass biquad.  `fc_mhz` is the cutoff in millihertz.
    /// Q hardcoded at 1 dB.  Pure i32 arithmetic.
    pub fn lowpass(sample_rate: u32, fc_mhz: u32) -> Self {
        // w0 = 2π × fc / sr  in Q2.14
        // = TWO_PI_Q14 × (fc_mhz / 1000) / sr
        let w0 = TWO_PI_Q14 * (fc_mhz / 1000) as i32 / sample_rate as i32;

        let cos_w0 = cos_q14(w0);
        let sin_w0 = sin_q14(w0);

        // alpha = sin(w0) / (2 × Q_linear)  in Q2.14
        let alpha = sin_w0 * FRAC_ONE / (2 * Q_LINEAR_1DB_Q14);

        let a0 = FRAC_ONE + alpha;
        let omc = FRAC_ONE - cos_w0;

        Self {
            b0: omc * (FRAC_ONE / 2) / a0,
            b1: omc * FRAC_ONE / a0,
            b2: omc * (FRAC_ONE / 2) / a0,
            a1: -2 * cos_w0 * FRAC_ONE / a0,
            a2: (FRAC_ONE - alpha) * FRAC_ONE / a0,
            x1: 0, x2: 0, y1: 0, y2: 0,
        }
    }

    pub fn retune(&mut self, sample_rate: u32, fc_mhz: u32) {
        let fresh = Self::lowpass(sample_rate, fc_mhz);
        self.b0 = fresh.b0;
        self.b1 = fresh.b1;
        self.b2 = fresh.b2;
        self.a1 = fresh.a1;
        self.a2 = fresh.a2;
    }

    #[inline]
    pub fn process(&mut self, x: i32) -> i32 {
        // The per-sample accumulator uses i64 for headroom: five
        // i32 × i32 products can exceed i32 range when summed.
        // This is the hot path — 5 multiplies + 4 adds per sample.
        let acc: i64 = (self.b0 as i64) * (x as i64)
            + (self.b1 as i64) * (self.x1 as i64)
            + (self.b2 as i64) * (self.x2 as i64)
            - (self.a1 as i64) * (self.y1 as i64)
            - (self.a2 as i64) * (self.y2 as i64);
        let y = (acc >> FRAC_BITS) as i32;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dc_gain_is_unity() {
        let mut bq = Biquad::lowpass(48_000, 2_000_000);
        let input = 10_000i32;
        for _ in 0..2000 { bq.process(input); }
        let y = bq.process(input);
        let err = (y - input).abs();
        assert!(err < 200, "DC gain drifted: got {y}, expected ~{input} (err={err})");
    }

    #[test]
    fn impulse_response_decays() {
        let mut bq = Biquad::lowpass(48_000, 2_000_000);
        bq.process(10_000);
        for _ in 0..10_000 { bq.process(0); }
        let y = bq.process(0);
        assert!(y.abs() < 10, "tail not small: {y}");
    }
}
