//! # `spacewar_music_c64` — SID chip music player
//!
//! `no_std` + `alloc`.  Drives the C64's MOS 6581/8580 SID chip to play
//! the Bach BWV 578 fugue and procedural sound effects, using score data
//! from `spacewar_synth`.
//!
//! ## Architecture
//!
//!   * **Voices 1–2**: music (two of the four Bach voices, square wave)
//!   * **Voice 3**: sound effects (square/noise), stolen from music
//!     when an [`AudioEvent`] fires
//!
//! The player is driven frame-by-frame at 50 Hz (PAL) or 60 Hz (NTSC).
//! Call [`SidPlayer::tick()`] once per frame (typically from a raster
//! interrupt or the main loop).  All computation is integer — no floats.
//!
//! ## SID frequency
//!
//! ```text
//! sid_freq_reg = freq_hz × 2²⁴ / clock_hz
//! ```
//!
//! PAL clock = 985 248 Hz, NTSC clock = 1 022 727 Hz.  A compile-time
//! lookup table maps `(class, octave)` → `u16` SID register value.

#![no_std]

extern crate alloc;
use alloc::vec::Vec;

use spacewar_synth::fx::AudioEvent;
use spacewar_synth::score::{Note, Score};
use spacewar_synth::{
    ALTO_SCORE_SRC, BASS_SCORE_SRC, BEATS_PER_MEASURE, BPM, TENOR_SCORE_SRC, TREBLE_SCORE_SRC,
};

// ─────────────────────────────────────────────────────────────────────
// Clock constants
// ─────────────────────────────────────────────────────────────────────

/// PAL frame rate.
pub const PAL_FPS: u32 = 50;
/// NTSC frame rate.
pub const NTSC_FPS: u32 = 60;

// ─────────────────────────────────────────────────────────────────────
// SID frequency table — pure integer, computed at init
// ─────────────────────────────────────────────────────────────────────

/// Pre-computed SID frequency register values for octave 1.
///
/// `sid_freq = round(freq_hz × 2²⁴ / clock_hz)`
///
/// Higher octaves: `sid_freq_oct1[class] << (octave - 1)`.
/// All runtime arithmetic is u16 — no u64 on the 6502.

/// PAL (985 248 Hz clock).
pub const PAL_SID_FREQ_OCT1: [u16; 12] = [
    557,  // C1
    590,  // C#1
    625,  // D1
    662,  // D#1
    702,  // E1
    743,  // F1
    788,  // F#1
    835,  // G1
    884,  // G#1
    937,  // A1
    992,  // A#1
    1051, // B1
];

/// NTSC (1 022 727 Hz clock).
pub const NTSC_SID_FREQ_OCT1: [u16; 12] = [
    537,  // C1
    568,  // C#1
    602,  // D1
    638,  // D#1
    676,  // E1
    716,  // F1
    759,  // F#1
    804,  // G1
    852,  // G#1
    902,  // A1
    956,  // A#1
    1013, // B1
];

/// Look up the SID frequency register value for a note.
///
/// Pure u16 arithmetic: table lookup + bit shift.
fn sid_freq_reg(class: u8, octave: u8, table: &[u16; 12]) -> u16 {
    if octave == 0 {
        return 0;
    }
    let base = table[class as usize];
    base << (octave - 1)
}

// ─────────────────────────────────────────────────────────────────────
// SID-compiled voice — (end_frame, sid_freq) pairs
// ─────────────────────────────────────────────────────────────────────

/// One compiled event for SID playback.
#[derive(Clone, Copy)]
struct SidEvent {
    /// Frame number at which this event ends (exclusive).
    end_frame: u16,
    /// SID frequency register value.  0 = rest (gate off).
    sid_freq: u16,
}

/// A score compiled for SID playback at a specific frame rate.
struct SidCompiledVoice {
    events: Vec<SidEvent>,
    /// Total loop length in frames.
    loop_len: u16,
}

impl SidCompiledVoice {
    /// Compile a `Score` for the given frame rate and SID clock.
    fn compile(score: &Score, fps: u32, bpm: u32, bpm_beats: u32, freq_table: &[u16; 12]) -> Self {
        // Whole-note length in Q8.8 fixed-point frames.
        let wnf_q8: u32 = (60 * bpm_beats * fps / bpm) * 256;

        let mut cum_q8: u32 = 0;
        let mut prev_end: u16 = 0;
        let mut events = Vec::with_capacity(score.events.len());

        for ev in &score.events {
            cum_q8 += wnf_q8 / ev.duration as u32;
            let end = ((cum_q8 + 128) >> 8) as u16;

            let sid_freq = match ev.note {
                Note::Rest => 0u16,
                Note::Pitch { class, octave } => sid_freq_reg(class, octave, freq_table),
            };

            if end > prev_end {
                events.push(SidEvent { end_frame: end, sid_freq });
                prev_end = end;
            }
        }

        let loop_len = ((cum_q8 + 128) >> 8) as u16;
        Self { events, loop_len }
    }
}

/// Lightweight cursor that walks a `SidCompiledVoice`.
struct SidVoiceCursor {
    idx: usize,
}

impl SidVoiceCursor {
    fn new() -> Self {
        Self { idx: 0 }
    }

    fn reset(&mut self) {
        self.idx = 0;
    }

    /// Return the SID frequency register value at `frame_pos`.
    /// 0 means rest (gate should be off).
    fn freq_at(&mut self, frame_pos: u16, voice: &SidCompiledVoice) -> u16 {
        // Advance past expired events.
        while self.idx < voice.events.len()
            && voice.events[self.idx].end_frame <= frame_pos
        {
            self.idx += 1;
        }
        if self.idx >= voice.events.len() {
            return 0;
        }
        voice.events[self.idx].sid_freq
    }
}

// ─────────────────────────────────────────────────────────────────────
// SID FX — simple one-shot effects via voice 3
// ─────────────────────────────────────────────────────────────────────

/// Waveform + frequency control for a SID FX.
#[derive(Clone, Copy)]
struct SidFx {
    /// SID frequency register value.
    freq: u16,
    /// Frequency delta per frame (signed, for sweeps).
    freq_delta: i16,
    /// Remaining frames.
    remaining: u8,
    /// true = noise waveform, false = pulse (square).
    noise: bool,
}

impl SidFx {
    fn tick(&mut self) -> Option<(u16, bool)> {
        if self.remaining == 0 {
            return None;
        }
        let f = self.freq;
        let n = self.noise;
        self.freq = (self.freq as i32 + self.freq_delta as i32).max(0) as u16;
        self.remaining -= 1;
        Some((f, n))
    }
}

/// Create a SID FX for an audio event.
fn make_sid_fx(event: AudioEvent, freq_table: &[u16; 12]) -> SidFx {
    match event {
        // Torpedo fire: descending square 1200 → 200 Hz, ~3 frames
        AudioEvent::TorpedoFire => {
            let hi = sid_freq_reg(0, 6, freq_table); // ~1047 Hz (C6)
            SidFx { freq: hi, freq_delta: -400, remaining: 3, noise: false }
        }
        // Torpedo puff: short noise burst
        AudioEvent::TorpedoPuff => {
            SidFx { freq: 4000, freq_delta: -200, remaining: 4, noise: true }
        }
        // Ship explode: long noise
        AudioEvent::ShipExplode => {
            SidFx { freq: 8000, freq_delta: -100, remaining: 30, noise: true }
        }
        // Hyperspace in: ascending square
        AudioEvent::HyperIn => {
            let lo = sid_freq_reg(2, 4, freq_table); // D4
            SidFx { freq: lo, freq_delta: 300, remaining: 10, noise: false }
        }
        // Hyperspace out OK: short beep
        AudioEvent::HyperOutOk => {
            let f = sid_freq_reg(7, 5, freq_table); // G5
            SidFx { freq: f, freq_delta: 0, remaining: 5, noise: false }
        }
        // Hyperspace out fail: noise explosion
        AudioEvent::HyperOutFail => {
            SidFx { freq: 10000, freq_delta: -200, remaining: 20, noise: true }
        }
        // Star warp: noise whoosh
        AudioEvent::StarWarp => {
            SidFx { freq: 6000, freq_delta: -300, remaining: 5, noise: true }
        }
        // Score point: ascending arpeggio (simplified to one beep)
        AudioEvent::ScorePoint => {
            let f = sid_freq_reg(0, 6, freq_table); // C6
            SidFx { freq: f, freq_delta: 200, remaining: 8, noise: false }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────
// SID register writer — trait to abstract hardware access
// ─────────────────────────────────────────────────────────────────────

/// Abstraction over SID register writes.
///
/// On real hardware, implement this with `unsafe` writes to $D400.
/// For testing, a mock implementation can record the writes.
pub trait SidChip {
    /// Set frequency register for voice `voice` (0, 1, or 2).
    fn set_frequency(&mut self, voice: u8, freq: u16);
    /// Set pulse width for voice `voice`.
    fn set_pulse_width(&mut self, voice: u8, width: u16);
    /// Set control register for voice `voice`.
    fn set_control(&mut self, voice: u8, control: u8);
    /// Set attack/decay for voice `voice`.
    fn set_attack_decay(&mut self, voice: u8, ad: u8);
    /// Set sustain/release for voice `voice`.
    fn set_sustain_release(&mut self, voice: u8, sr: u8);
    /// Set global volume (0–15).
    fn set_volume(&mut self, volume: u8);
}

/// Control register bits.
pub const SID_GATE: u8 = 0x01;
pub const SID_PULSE: u8 = 0x40;
pub const SID_NOISE: u8 = 0x80;

// ─────────────────────────────────────────────────────────────────────
// SidPlayer — the main player
// ─────────────────────────────────────────────────────────────────────

/// Which two of the four Bach voices to play on the SID.
#[derive(Clone, Copy)]
pub enum VoiceAssignment {
    /// Bass + Treble (default — widest register spread).
    BassAndTreble,
    /// Bass + Alto.
    BassAndAlto,
    /// Tenor + Treble.
    TenorAndTreble,
    /// Tenor + Alto.
    TenorAndAlto,
}

/// SID music player.  Call [`tick()`] once per frame.
///
/// [`tick()`]: SidPlayer::tick
pub struct SidPlayer {
    voice_a: SidCompiledVoice,
    voice_b: SidCompiledVoice,
    cursor_a: SidVoiceCursor,
    cursor_b: SidVoiceCursor,
    prev_freq_a: u16,
    prev_freq_b: u16,
    frame_pos: u16,
    loop_len: u16,
    active_fx: Option<SidFx>,
    muted: bool,
    music_muted: bool,
    freq_table: &'static [u16; 12],
}

impl SidPlayer {
    /// Create a new player.
    ///
    /// `fps` is the frame rate (50 for PAL, 60 for NTSC).
    /// `freq_table` is the SID frequency lookup table for the target
    /// system — use [`PAL_SID_FREQ_OCT1`] or [`NTSC_SID_FREQ_OCT1`].
    pub fn new(fps: u32, freq_table: &'static [u16; 12], assignment: VoiceAssignment) -> Self {
        let bass = Score::parse(BASS_SCORE_SRC);
        let tenor = Score::parse(TENOR_SCORE_SRC);
        let alto = Score::parse(ALTO_SCORE_SRC);
        let treble = Score::parse(TREBLE_SCORE_SRC);

        let (src_a, src_b) = match assignment {
            VoiceAssignment::BassAndTreble => (&bass, &treble),
            VoiceAssignment::BassAndAlto => (&bass, &alto),
            VoiceAssignment::TenorAndTreble => (&tenor, &treble),
            VoiceAssignment::TenorAndAlto => (&tenor, &alto),
        };

        let voice_a = SidCompiledVoice::compile(src_a, fps, BPM, BEATS_PER_MEASURE, freq_table);
        let voice_b = SidCompiledVoice::compile(src_b, fps, BPM, BEATS_PER_MEASURE, freq_table);
        let loop_len = voice_a.loop_len;

        Self {
            voice_a,
            voice_b,
            cursor_a: SidVoiceCursor::new(),
            cursor_b: SidVoiceCursor::new(),
            prev_freq_a: 0,
            prev_freq_b: 0,
            frame_pos: 0,
            loop_len,
            active_fx: None,
            muted: false,
            music_muted: false,
            freq_table,
        }
    }

    /// Convenience constructor for PAL (50 Hz, 985 248 Hz clock).
    pub fn new_pal(assignment: VoiceAssignment) -> Self {
        Self::new(PAL_FPS, &PAL_SID_FREQ_OCT1, assignment)
    }

    /// Convenience constructor for NTSC (60 Hz, 1 022 727 Hz clock).
    pub fn new_ntsc(assignment: VoiceAssignment) -> Self {
        Self::new(NTSC_FPS, &NTSC_SID_FREQ_OCT1, assignment)
    }

    /// Trigger a sound effect.  Steals voice 3 from music.
    pub fn push_event(&mut self, event: AudioEvent) {
        self.active_fx = Some(make_sid_fx(event, self.freq_table));
    }

    /// Mute/unmute all output.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// Mute/unmute music only (FX still play).
    pub fn set_music_muted(&mut self, muted: bool) {
        self.music_muted = muted;
    }

    /// Initialize SID registers.  Call once before the first [`tick()`].
    pub fn init(&self, sid: &mut impl SidChip) {
        sid.set_volume(15);

        // Voice 1 + 2: square wave, fast attack, max sustain, short release.
        for v in 0..2 {
            sid.set_pulse_width(v, 0x0800); // 50% duty = square
            sid.set_attack_decay(v, 0x00);  // attack 2ms, decay 6ms
            sid.set_sustain_release(v, 0xF0); // sustain 15, release 6ms
        }

        // Voice 3: configured per-FX.
        sid.set_pulse_width(2, 0x0800);
        sid.set_attack_decay(2, 0x00);
        sid.set_sustain_release(2, 0x90); // sustain 9, release 300ms for tails
    }

    /// Advance one frame and program the SID.
    ///
    /// Call this exactly once per frame (50/60 Hz).
    pub fn tick(&mut self, sid: &mut impl SidChip) {
        if self.muted {
            // Silence all voices.
            for v in 0..3 {
                sid.set_control(v, SID_PULSE); // gate off
            }
            // Still advance position so we stay in sync.
            self.frame_pos += 1;
            if self.frame_pos >= self.loop_len {
                self.frame_pos = 0;
                self.cursor_a.reset();
                self.cursor_b.reset();
            }
            return;
        }

        // ── Music voices 1 + 2 ──────────────────────────────────
        let freq_a = self.cursor_a.freq_at(self.frame_pos, &self.voice_a);
        let freq_b = self.cursor_b.freq_at(self.frame_pos, &self.voice_b);

        if !self.music_muted {
            // Voice 1
            if freq_a != self.prev_freq_a {
                sid.set_frequency(0, freq_a);
                sid.set_control(0, if freq_a > 0 { SID_PULSE | SID_GATE } else { SID_PULSE });
                self.prev_freq_a = freq_a;
            }

            // Voice 2
            if freq_b != self.prev_freq_b {
                sid.set_frequency(1, freq_b);
                sid.set_control(1, if freq_b > 0 { SID_PULSE | SID_GATE } else { SID_PULSE });
                self.prev_freq_b = freq_b;
            }
        } else {
            // Music muted — gate off, but still track position.
            sid.set_control(0, SID_PULSE);
            sid.set_control(1, SID_PULSE);
        }

        // ── FX on voice 3 ───────────────────────────────────────
        if let Some(ref mut fx) = self.active_fx {
            if let Some((freq, noise)) = fx.tick() {
                sid.set_frequency(2, freq);
                let waveform = if noise { SID_NOISE } else { SID_PULSE };
                sid.set_control(2, waveform | SID_GATE);
            } else {
                // FX finished — gate off.
                sid.set_control(2, SID_PULSE);
                self.active_fx = None;
            }
        }

        // ── Advance frame ───────────────────────────────────────
        self.frame_pos += 1;
        if self.frame_pos >= self.loop_len {
            self.frame_pos = 0;
            self.cursor_a.reset();
            self.cursor_b.reset();
        }
    }
}

// ─────────────────────────────────────────────────────────────────────
// mos-hardware SidChip implementation
// ─────────────────────────────────────────────────────────────────────

/// Implementation of [`SidChip`] for the real C64 SID at `$D400`,
/// using `mos_hardware::sid` types directly.
///
/// All writes go through the `volatile_register::WO` interface.
/// This does NOT depend on the `c64` feature of `mos-hardware`,
/// only on the `sid` feature (pure Rust types, no C compilation).
pub struct HardwareSid;

/// SID chip base address on the C64.
const SID_BASE: *const mos_hardware::sid::MOSSoundInterfaceDevice = 0xD400 as *const _;

/// Get a reference to the SID chip.
///
/// # Safety
/// Only valid on a real C64 (or emulator) where `$D400` maps to the SID.
fn sid_ref() -> &'static mos_hardware::sid::MOSSoundInterfaceDevice {
    unsafe { &*SID_BASE }
}

impl SidChip for HardwareSid {
    fn set_frequency(&mut self, voice: u8, freq: u16) {
        let sid = sid_ref();
        unsafe {
            match voice {
                0 => sid.channel1.frequency.write(freq),
                1 => sid.channel2.frequency.write(freq),
                _ => sid.channel3.frequency.write(freq),
            }
        }
    }

    fn set_pulse_width(&mut self, voice: u8, width: u16) {
        let sid = sid_ref();
        unsafe {
            match voice {
                0 => sid.channel1.pulse_width.write(width),
                1 => sid.channel2.pulse_width.write(width),
                _ => sid.channel3.pulse_width.write(width),
            }
        }
    }

    fn set_control(&mut self, voice: u8, control: u8) {
        let sid = sid_ref();
        let flags = mos_hardware::sid::VoiceControlFlags::from_bits_truncate(control);
        unsafe {
            match voice {
                0 => sid.channel1.control.write(flags),
                1 => sid.channel2.control.write(flags),
                _ => sid.channel3.control.write(flags),
            }
        }
    }

    fn set_attack_decay(&mut self, voice: u8, ad: u8) {
        let sid = sid_ref();
        unsafe {
            match voice {
                0 => sid.channel1.attack_decay.write(ad),
                1 => sid.channel2.attack_decay.write(ad),
                _ => sid.channel3.attack_decay.write(ad),
            }
        }
    }

    fn set_sustain_release(&mut self, voice: u8, sr: u8) {
        let sid = sid_ref();
        unsafe {
            match voice {
                0 => sid.channel1.sustain_release.write(sr),
                1 => sid.channel2.sustain_release.write(sr),
                _ => sid.channel3.sustain_release.write(sr),
            }
        }
    }

    fn set_volume(&mut self, volume: u8) {
        let sid = sid_ref();
        unsafe {
            sid.volume_filter_mode.write(volume & 0x0F);
        }
    }
}
