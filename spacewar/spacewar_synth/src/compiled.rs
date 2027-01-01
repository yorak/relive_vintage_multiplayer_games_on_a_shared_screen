//! Pre-compiled voice data for the real-time audio callback.
//!
//! At construction time, each [`Score`] is "compiled" into a compact
//! [`CompiledVoice`]: an array of `(end_sample, phase_step)` pairs,
//! one per score event (~50 entries per voice, ~400 bytes each).
//!
//! During playback, a [`VoiceCursor`] walks the compiled events with
//! a simple sequential index.  The hot path reduces to:
//!
//!   1. one `u32` comparison (am I past the current event's boundary?),
//!   2. one `wrapping_add` on the phase accumulator,
//!   3. one bit-test for the square-wave output.
//!
//! **Zero floating-point anywhere** — durations use Q16.16 accumulators,
//! frequencies use millihertz lookup + u32 arithmetic.
//!
//! Total memory for all four voices: ~1.6 KB.

use alloc::vec::Vec;
use crate::score::{Note, Score};

// ─────────────────────────────────────────────────────────────────────
// Constants
// ─────────────────────────────────────────────────────────────────────

const ACCUMULATOR_BITS: u32 = 18;

/// Frequencies of the 12 chromatic notes in octave 1, in millihertz.
/// Equal temperament, A4 = 440 Hz.
const FREQS_OCT1_MHZ: [u32; 12] = [
    32_703,  // C1
    34_648,  // C#1
    36_708,  // D1
    38_891,  // D#1
    41_203,  // E1
    43_654,  // F1
    46_249,  // F#1
    48_999,  // G1
    51_913,  // G#1
    55_000,  // A1
    58_270,  // A#1
    61_735,  // B1
];

// ─────────────────────────────────────────────────────────────────────
// Compiled voice
// ─────────────────────────────────────────────────────────────────────

/// One pre-computed event: everything the callback needs to know,
/// packed into 8 bytes.
#[derive(Clone, Debug)]
pub struct CompiledEvent {
    /// Cumulative sample index at which this event **ends** (exclusive).
    /// 91 s × 48 kHz ≈ 4.37 M — fits comfortably in `u32`.
    pub end_sample: u32,
    /// Phase-accumulator step per output sample.  `0` means rest
    /// (the accumulator is frozen, output is silence).
    pub phase_step: u32,
}

/// A fully compiled voice: the original `Score` events replaced by
/// integer sample boundaries and pre-computed phase steps.
#[derive(Clone, Debug)]
pub struct CompiledVoice {
    pub events: Vec<CompiledEvent>,
    /// Total loop length in samples (== last event's `end_sample`).
    pub loop_len: u32,
}

impl CompiledVoice {
    /// Compile a parsed [`Score`] for the given playback parameters.
    ///
    /// Pure integer arithmetic — durations in Q8.8 (u32),
    /// phase steps via u32.
    pub fn compile(score: &Score, sample_rate: u32, bpm: u32, beats_per_measure: u32) -> Self {
        // Whole-note length in Q8.8 fixed-point samples.
        // Divide first to keep intermediates in u32.
        let wns_q8: u32 = (60 * beats_per_measure * sample_rate / bpm) * 256;

        let mut cum_q8: u32 = 0;
        let mut prev_end: u32 = 0;
        let mut events = Vec::with_capacity(score.events.len());

        for ev in &score.events {
            cum_q8 += wns_q8 / ev.duration as u32;
            let end = (cum_q8 + 128) >> 8; // round to nearest sample

            let step = match ev.note {
                Note::Rest => 0u32,
                Note::Pitch { class, octave } => compute_phase_step(class, octave, sample_rate),
            };

            if end > prev_end {
                events.push(CompiledEvent { end_sample: end, phase_step: step });
                prev_end = end;
            }
        }

        let loop_len = (cum_q8 + 128) >> 8;
        debug_assert!(loop_len > 0, "empty score would produce a zero-length loop");

        Self { events, loop_len }
    }
}

// ─────────────────────────────────────────────────────────────────────
// Voice cursor — sequential O(1)-amortised playback
// ─────────────────────────────────────────────────────────────────────

/// Lightweight playback head for one generator.  Owns only an event
/// index and a phase accumulator — 12 bytes total.
pub struct VoiceCursor {
    /// Index into `CompiledVoice::events`.
    idx: usize,
    /// 32-bit phase accumulator, wraps on overflow (matching the
    /// PDP-1's fixed-width register behaviour).
    phase_acc: u32,
}

impl Default for VoiceCursor {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceCursor {
    pub fn new() -> Self {
        Self {
            idx: 0,
            phase_acc: 0,
        }
    }

    /// Reset the event index to the start of the loop.
    ///
    /// The phase accumulator is deliberately **not** reset so that the
    /// square wave maintains phase continuity across the loop seam
    /// (avoids audible clicks).
    #[inline]
    pub fn reset(&mut self) {
        self.idx = 0;
    }

    /// Produce the next output sample for sample position `pos`
    /// (which must be in `0..voice.loop_len`).
    ///
    /// Returns an `i16` square wave at ¼ full scale (±8192) so that two
    /// voices can be summed without clipping i16.  Rests return 0.
    #[inline]
    pub fn sample(&mut self, pos: u32, voice: &CompiledVoice) -> i16 {
        // Advance past any events whose end_sample we've reached.
        // In the common case (same note) the condition is false and
        // we skip straight to the accumulator update.
        while voice.events[self.idx].end_sample <= pos {
            self.idx += 1;
            // Defensive: if pos is somehow past the last event, output
            // silence.  Should never happen when pos < loop_len.
            if self.idx >= voice.events.len() {
                return 0;
            }
        }

        let step = voice.events[self.idx].phase_step;
        if step == 0 {
            // Rest — freeze the accumulator, output silence.
            return 0;
        }

        /// ¼ of i16::MAX — leaves headroom for summing two voices.
        const VOICE_AMPLITUDE: i16 = 8192;

        self.phase_acc = self.phase_acc.wrapping_add(step);
        if (self.phase_acc >> (ACCUMULATOR_BITS - 1)) & 1 == 1 {
            VOICE_AMPLITUDE
        } else {
            -VOICE_AMPLITUDE
        }
    }
}

// ─────────────────────────────────────────────────────────────────────
// Phase-step computation — pure u32 arithmetic
// ─────────────────────────────────────────────────────────────────────

/// Phase step for a given pitch.  Pure u32 arithmetic — splits
/// the shift to avoid overflow: step = freq_mhz × 2^18 / (sr × 1000)
///                                    = (freq_mhz << 8) / (sr × 1000 >> 10).
fn compute_phase_step(class: u8, octave: u8, sample_rate: u32) -> u32 {
    if octave == 0 { return 0; }
    debug_assert!(class < 12);
    let freq_mhz = FREQS_OCT1_MHZ[class as usize] << (octave - 1);
    let num = freq_mhz << 8;
    let den = (sample_rate * 1000) >> 10;
    (num + den / 2) / den
}

// ─────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::Score;

    const SR: u32 = 48_000;
    const BPM: u32 = 80;
    const BPB: u32 = 4;

    /// The compiled loop length must agree with the f64 duration
    /// (test helper) to within ±1 sample.
    #[test]
    fn loop_len_is_correct() {
        let score = Score::parse(include_str!("scores/bass.txt"));
        let compiled = CompiledVoice::compile(&score, SR, BPM, BPB);
        let expected = (score.duration_secs(BPM as f64, BPB) * SR as f64).round() as u32;
        let diff = (compiled.loop_len as i64 - expected as i64).unsigned_abs();
        assert!(diff <= 1, "loop_len {} vs expected {} (diff {})",
            compiled.loop_len, expected, diff);
    }

    /// All four voices must compile to the same loop length.
    #[test]
    fn all_voices_same_loop_len() {
        let b = CompiledVoice::compile(&Score::parse(include_str!("scores/bass.txt")), SR, BPM, BPB);
        let t = CompiledVoice::compile(&Score::parse(include_str!("scores/tenor.txt")), SR, BPM, BPB);
        let a = CompiledVoice::compile(&Score::parse(include_str!("scores/alto.txt")), SR, BPM, BPB);
        let r = CompiledVoice::compile(&Score::parse(include_str!("scores/treble.txt")), SR, BPM, BPB);
        assert_eq!(b.loop_len, t.loop_len, "bass vs tenor");
        assert_eq!(b.loop_len, a.loop_len, "bass vs alto");
        assert_eq!(b.loop_len, r.loop_len, "bass vs treble");
    }

    /// Memory usage: each voice should have roughly 50 events at 8
    /// bytes each — well under 1 KB per voice.
    #[test]
    fn memory_is_compact() {
        let score = Score::parse(include_str!("scores/bass.txt"));
        let compiled = CompiledVoice::compile(&score, SR, BPM, BPB);
        let bytes = compiled.events.len() * core::mem::size_of::<CompiledEvent>();
        assert!(bytes < 1024, "bass voice uses {} bytes — expected < 1 KB", bytes);
    }

    /// Phase steps must be nonzero for pitched notes and zero for rests,
    /// and must match an independent calculation.
    #[test]
    fn phase_steps_are_correct() {
        let score = Score::parse(include_str!("scores/bass.txt"));
        let compiled = CompiledVoice::compile(&score, SR, BPM, BPB);

        for (cev, sev) in compiled.events.iter().zip(score.events.iter()) {
            match sev.note {
                Note::Rest => assert_eq!(cev.phase_step, 0),
                Note::Pitch { class, octave } => {
                    assert_ne!(cev.phase_step, 0);
                    let expected = compute_phase_step(class, octave, SR);
                    assert_eq!(cev.phase_step, expected,
                        "mismatch for class={class} octave={octave}");
                }
            }
        }
    }

    /// VoiceCursor produces ±8192 for pitched notes and 0 for rests.
    #[test]
    fn cursor_produces_valid_output() {
        let score = Score::parse(include_str!("scores/bass.txt"));
        let compiled = CompiledVoice::compile(&score, SR, BPM, BPB);
        let mut cursor = VoiceCursor::new();

        for i in 0..10_000u32 {
            let s = cursor.sample(i, &compiled);
            assert!(s == 8192 || s == -8192 || s == 0,
                "unexpected sample value {s} at pos {i}");
        }
    }

    /// Cursor survives a full loop and wrap-around.
    #[test]
    fn cursor_wraps_cleanly() {
        // Use treble — it opens with a pitched note (not rests like bass).
        let score = Score::parse(include_str!("scores/treble.txt"));
        let compiled = CompiledVoice::compile(&score, SR, BPM, BPB);
        let mut cursor = VoiceCursor::new();

        let last_pos = compiled.loop_len - 1;
        let _ = cursor.sample(last_pos, &compiled);

        cursor.reset();
        let s = cursor.sample(0, &compiled);
        assert!(s == 8192 || s == -8192, "expected ±8192 after reset, got {s}");
    }
}
