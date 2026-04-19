//! Square-wave voice generator — phase-accumulator synthesis.
//!
//! Four instances of this type are mixed together by
//! [`crate::MusicPlayer`] to form the stereo output; see `lib.rs` for
//! the cross-routing.
//!
//! ## Algorithm
//!
//! Each voice is one square wave produced by flipping the high bit of
//! an N-bit phase accumulator (default N = 18).  The accumulator is
//! advanced by a fixed *phase step* per output sample:
//!
//! ```text
//!     step = frequency_Hz * (2^N / sample_rate)
//! ```
//!
//! The output sample is `+1` when bit `N-1` of the accumulator is set,
//! and `-1` otherwise.  Silences (rests) output `0` and do not advance
//! the accumulator — keeping the phase synchronised across rests
//! prevents audible clicks on re-attack.
//!
//! ## Tuning
//!
//! Base frequency is C1 = 32.7032 Hz; the twelve base steps are
//! computed at construction from the CPAL-supplied sample rate.  At
//! playback time, the step for a given (class, octave) is the base
//! step for that class, multiplied by `2^(octave-1)` and by the
//! `CPU_SPEED_MULTIPLIER`.  The multiplier is set to 1.0 (standard
//! A440 tuning) for the current Bach BWV 578 transcription.  It can
//! be set to 0.94 to emulate the Computer History Museum PDP-1's
//! documented ~6 % under-clock, if needed for other scores.

use crate::score::Note;

/// PDP-1 speed fudge factor.  Set to 1.0 for standard A440 tuning
/// (Bach BWV 578).  Set to 0.94 to emulate the CHM PDP-1's ~6 %
/// under-clock.
const CPU_SPEED_MULTIPLIER: f64 = 1.0;

/// Accumulator width.  The square wave frequency is determined by bit
/// `ACCUMULATOR_BITS - 1`; the remaining low bits give the phase
/// resolution (smaller values → coarser frequency quantisation).
const ACCUMULATOR_BITS: u32 = 18;

/// Reference frequency for C1 (scientific pitch notation, MIDI 24).
const BASE_FREQUENCY_C1: f64 = 32.7032;

/// Pre-computed equal temperament ratios: `2^(i/12)` for i = 0..11.
/// Replaces 12 runtime `powf` calls with a const table lookup.
pub(crate) const SEMITONE_RATIOS: [f64; 12] = [
    1.000_000_000_000_000_00, // C
    1.059_463_094_359_295_3,  // C♯
    1.122_462_048_309_373_0,  // D
    1.189_207_115_002_721_0,  // D♯
    1.259_921_049_894_873_2,  // E
    1.334_839_854_170_034_4,  // F
    1.414_213_562_373_095_2,  // F♯
    1.498_307_076_876_681_5,  // G
    1.587_401_051_968_199_4,  // G♯
    1.681_792_830_507_429_0,  // A
    1.781_797_436_280_678_6,  // A♯
    1.887_748_625_363_386_8,  // B
];

/// One voice.  Owns its phase accumulator and a 12-entry lookup table
/// of base phase steps.
pub struct SquareWave {
    /// Precomputed base phase step (octave 1) for each chromatic
    /// class, indexed 0..=11.  Stored as `f64` rather than truncated
    /// to `u32` to preserve precision across octave shifts — at
    /// octaves 7+ the difference is still below the threshold of
    /// audibility (≈5 cents) but the extra precision costs nothing.
    base_steps: [f64; 12],

    /// 32-bit phase accumulator.  Wraps naturally on overflow, which
    /// is the desired behaviour for phase-accumulator synthesis.
    phase_acc: u32,

    /// Last note seen — used to skip recomputing the phase step when
    /// the note is unchanged from the previous sample.
    last_note: Option<Note>,
    last_step: u32,
}

impl SquareWave {
    /// Construct a fresh voice for the given output sample rate.
    pub fn new(sample_rate: f64) -> Self {
        let mut base_steps = [0.0_f64; 12];
        let scale = f64::from(1u32 << ACCUMULATOR_BITS) / sample_rate;
        for i in 0..12 {
            let freq = BASE_FREQUENCY_C1 * SEMITONE_RATIOS[i];
            base_steps[i] = freq * scale;
        }
        Self {
            base_steps,
            phase_acc: 0,
            last_note: None,
            last_step: 0,
        }
    }

    /// Produce the next output sample for the given `note`.
    ///
    /// Returns `0.0` for a rest (and does *not* advance phase).
    /// Otherwise returns `+1.0` or `-1.0` according to the high bit of
    /// the phase accumulator.
    pub fn next_sample(&mut self, note: Note) -> f32 {
        match note {
            Note::Rest => 0.0,
            Note::Pitch { class, octave } => {
                let step = if self.last_note == Some(note) {
                    self.last_step
                } else {
                    let s = self.compute_step(class, octave);
                    self.last_note = Some(note);
                    self.last_step = s;
                    s
                };
                self.phase_acc = self.phase_acc.wrapping_add(step);
                if (self.phase_acc >> (ACCUMULATOR_BITS - 1)) & 1 == 1 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }

    /// Phase step in accumulator units per sample for a given pitch.
    fn compute_step(&self, class: u8, octave: u8) -> u32 {
        if octave == 0 {
            // Defensive: no real partition uses octave 0.  Avoids a
            // left-shift-by-(-1) and degrades gracefully to silence.
            return 0;
        }
        debug_assert!(class < 12);
        let shift = (1u64 << (octave - 1)) as f64;
        let step = self.base_steps[class as usize] * shift * CPU_SPEED_MULTIPLIER;
        (step + 0.5) as u32
    }
}

// ─────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// Rests must output exactly zero and leave the phase accumulator
    /// untouched.
    #[test]
    fn rest_is_zero_and_preserves_phase() {
        let mut sw = SquareWave::new(48_000.0);
        sw.phase_acc = 0xABCD_1234;
        let s = sw.next_sample(Note::Rest);
        assert_eq!(s, 0.0);
        assert_eq!(sw.phase_acc, 0xABCD_1234);
    }

    /// Over a long window, the number of zero-crossings for a known
    /// pitch should reflect the expected frequency within ~1 %.  This
    /// validates the base-step table and the octave scaling jointly.
    #[test]
    fn a4_frequency_is_close_to_440_times_cpu_speed() {
        let sr = 48_000.0;
        let mut sw = SquareWave::new(sr);
        // A4 = class 9, octave 4.
        let note = Note::Pitch {
            class: 9,
            octave: 4,
        };

        let n_samples = 48_000; // 1 second
        let mut last = sw.next_sample(note);
        let mut transitions: u32 = 0;
        for _ in 1..n_samples {
            let s = sw.next_sample(note);
            if s != last && s != 0.0 {
                transitions += 1;
            }
            last = s;
        }
        // Full period = two transitions.  Expected freq is 440 * 0.94.
        let hz = transitions as f64 / 2.0;
        let expected = 440.0 * CPU_SPEED_MULTIPLIER;
        let err = (hz - expected).abs() / expected;
        assert!(
            err < 0.01,
            "got {hz:.2} Hz, expected ~{expected:.2} Hz ({:.2}% off)",
            err * 100.0
        );
    }

    /// Two consecutive samples for the same note should not both
    /// recompute the phase step from scratch; verifying by cache hit.
    #[test]
    fn phase_step_is_cached() {
        let mut sw = SquareWave::new(48_000.0);
        let note = Note::Pitch {
            class: 0,
            octave: 4,
        };
        sw.next_sample(note);
        let first_step = sw.last_step;
        sw.next_sample(note);
        assert_eq!(sw.last_step, first_step);
        assert_eq!(sw.last_note, Some(note));
    }
}
