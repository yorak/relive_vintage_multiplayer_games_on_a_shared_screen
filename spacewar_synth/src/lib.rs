//! # `spacewar_synth` — Harmony Compiler synthesis engine
//!
//! `no_std` + `alloc`.  Provides the Spacewar! sound engine:
//!
//!   * **Score parser** — text DSL → `Vec<ScoreEvent>`
//!   * **Compiler** — `Score` → `CompiledVoice` (integer sample tables)
//!   * **VoiceCursor** — O(1) per-sample playback of compiled voices
//!   * **Biquad filter** — Q2.14 fixed-point lowpass
//!   * **FX generators** — procedural one-shot effects (integer only)
//!   * **FxMixer** — mixes up to 4 concurrent effects
//!   * **render_frames** — 4-voice stereo render loop
//!
//! No floating-point in the per-sample path.  All arithmetic is integer.
//!
//! Audio output is NOT handled here — that's the job of a backend crate
//! (e.g. `spacewar_music` for cpal, or a future `spacewar_music_c64`
//! for the SID chip).

#![no_std]
#![deny(unsafe_code)]

extern crate alloc;

pub mod score;
pub mod compiled;
pub mod filter;
pub mod fx;
pub mod render;

#[cfg(test)]
pub mod synth;

// ─────────────────────────────────────────────────────────────────────
// Embedded score data
// ─────────────────────────────────────────────────────────────────────

/// Bass voice score (BWV 578).
pub const BASS_SCORE_SRC: &str = include_str!("scores/bass.txt");
/// Tenor voice score (BWV 578).
pub const TENOR_SCORE_SRC: &str = include_str!("scores/tenor.txt");
/// Alto voice score (BWV 578).
pub const ALTO_SCORE_SRC: &str = include_str!("scores/alto.txt");
/// Treble voice score (BWV 578).
pub const TREBLE_SCORE_SRC: &str = include_str!("scores/treble.txt");

/// Tempo for the Bach fugue (BWV 578).
pub const BPM: u32 = 80;
/// Beats per measure.
pub const BEATS_PER_MEASURE: u32 = 4;
/// Biquad lowpass cutoff in millihertz.
pub const FILTER_CUTOFF_MHZ: u32 = 2_000_000;
/// Preferred sample rate.
pub const PREFERRED_SAMPLE_RATE_HZ: u32 = 48_000;
