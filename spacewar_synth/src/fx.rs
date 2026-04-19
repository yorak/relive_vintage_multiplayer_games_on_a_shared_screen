//! Sound-effect synthesis — procedurally generated one-shot effects.
//!
//! **Zero floating-point** — all arithmetic is integer.
//!
//! This module provides the [`AudioEvent`] enum, individual generator
//! structs, and [`FxMixer`] which manages up to 4 concurrent effects.
//! The transport layer (ring buffer, Arc) is NOT here — it lives in the
//! backend crate (e.g. `spacewar_music`) that bridges the game thread
//! and the audio callback.

use crate::filter::Biquad;

// ─────────────────────────────────────────────────────────────────────
// AudioEvent
// ─────────────────────────────────────────────────────────────────────

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioEvent {
    TorpedoFire = 0, TorpedoPuff = 1, ShipExplode = 2,
    HyperIn = 3, HyperOutOk = 4, HyperOutFail = 5,
    StarWarp = 6, ScorePoint = 7,
}

impl AudioEvent {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::TorpedoFire), 1 => Some(Self::TorpedoPuff),
            2 => Some(Self::ShipExplode), 3 => Some(Self::HyperIn),
            4 => Some(Self::HyperOutOk),  5 => Some(Self::HyperOutFail),
            6 => Some(Self::StarWarp),    7 => Some(Self::ScorePoint),
            _ => None,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────
// LFSR noise source (16-bit Galois)
// ─────────────────────────────────────────────────────────────────────

struct Lfsr(u16);

impl Lfsr {
    fn new(seed: u16) -> Self { Self(if seed == 0 { 0xACE1 } else { seed }) }

    #[inline]
    fn next_sample(&mut self, amplitude: i16) -> i16 {
        let bit = self.0 & 1;
        self.0 >>= 1;
        if bit != 0 { self.0 ^= 0xB400; }
        if bit != 0 { amplitude } else { -amplitude }
    }
}

// ─────────────────────────────────────────────────────────────────────
// Phase-step helper — pure integer
// ─────────────────────────────────────────────────────────────────────

const ACCUMULATOR_BITS: u32 = 18;

#[inline]
fn hz_to_step_mhz(freq_mhz: u32, sample_rate: u32) -> u32 {
    let num = freq_mhz << 8;
    let den = (sample_rate * 1000) >> 10;
    (num + den / 2) / den
}

// ─────────────────────────────────────────────────────────────────────
// Active FX generator — enum dispatch
// ─────────────────────────────────────────────────────────────────────

enum ActiveFx {
    TorpedoFire(TorpedoFireGen),
    TorpedoPuff(TorpedoPuffGen),
    ShipExplode(ShipExplodeGen),
    HyperIn(HyperInGen),
    HyperOutOk(HyperOutOkGen),
    HyperOutFail(HyperOutFailGen),
    StarWarp(StarWarpGen),
    ScorePoint(ScorePointGen),
}

impl ActiveFx {
    #[inline]
    fn next_sample(&mut self) -> Option<i16> {
        match self {
            Self::TorpedoFire(g) => g.next_sample(),
            Self::TorpedoPuff(g) => g.next_sample(),
            Self::ShipExplode(g) => g.next_sample(),
            Self::HyperIn(g)     => g.next_sample(),
            Self::HyperOutOk(g)  => g.next_sample(),
            Self::HyperOutFail(g)=> g.next_sample(),
            Self::StarWarp(g)    => g.next_sample(),
            Self::ScorePoint(g)  => g.next_sample(),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────
// Individual generators (identical to the original — pure integer)
// ─────────────────────────────────────────────────────────────────────

struct TorpedoFireGen {
    phase_acc: u32, phase_step: u32, step_delta: u32,
    envelope: i32, env_delta: i32, remaining: u32,
}
impl TorpedoFireGen {
    fn new(sr: u32) -> Self {
        let duration = sr / 20;
        let step_hi = hz_to_step_mhz(1_200_000, sr);
        let step_lo = hz_to_step_mhz(200_000, sr);
        let step_delta = (step_hi - step_lo) / duration.max(1);
        let amplitude: i32 = 8192;
        let env_delta = (amplitude / duration.max(1) as i32).max(1);
        Self { phase_acc: 0, phase_step: step_hi, step_delta,
               envelope: amplitude, env_delta, remaining: duration }
    }
    fn next_sample(&mut self) -> Option<i16> {
        if self.remaining == 0 || self.envelope <= 0 { return None; }
        self.remaining -= 1;
        self.phase_acc = self.phase_acc.wrapping_add(self.phase_step);
        let sq = if (self.phase_acc >> (ACCUMULATOR_BITS - 1)) & 1 == 1
            { self.envelope } else { -self.envelope };
        self.phase_step = self.phase_step.saturating_sub(self.step_delta);
        self.envelope -= self.env_delta;
        Some(sq as i16)
    }
}

struct TorpedoPuffGen {
    lfsr: Lfsr, filter: Biquad, envelope: i32,
    remaining: u32, decay_counter: u32, decay_interval: u32,
}
impl TorpedoPuffGen {
    fn new(sr: u32) -> Self {
        let duration = sr * 3 / 20;
        Self { lfsr: Lfsr::new(0x1234), filter: Biquad::lowpass(sr, 800_000),
               envelope: 4096, remaining: duration,
               decay_counter: 0, decay_interval: sr * 3 / 80 }
    }
    fn next_sample(&mut self) -> Option<i16> {
        if self.remaining == 0 { return None; }
        self.remaining -= 1;
        let noise = self.lfsr.next_sample(self.envelope as i16) as i32;
        let filtered = self.filter.process(noise);
        self.decay_counter += 1;
        if self.decay_counter >= self.decay_interval { self.decay_counter = 0; self.envelope >>= 1; }
        Some(filtered.clamp(i16::MIN as i32, i16::MAX as i32) as i16)
    }
}

struct ShipExplodeGen {
    lfsr: Lfsr, filter: Biquad, sample_rate: u32,
    remaining: u32, total: u32, pos: u32,
    sustain_end: u32, amplitude: i32,
    sweep_step: u32, sweep_counter: u32,
    cutoff_start_mhz: u32, cutoff_end_mhz: u32,
}
impl ShipExplodeGen {
    fn new(sr: u32) -> Self {
        let duration = sr * 3 / 5;
        let sustain_end = duration / 2;
        let sweep_step = (duration / 14).max(1);
        Self { lfsr: Lfsr::new(0xBEEF), filter: Biquad::lowpass(sr, 3_000_000),
               sample_rate: sr, remaining: duration, total: duration, pos: 0,
               sustain_end, amplitude: 8192, sweep_step, sweep_counter: 0,
               cutoff_start_mhz: 3_000_000, cutoff_end_mhz: 100_000 }
    }
    fn next_sample(&mut self) -> Option<i16> {
        if self.remaining == 0 { return None; }
        self.remaining -= 1;
        let env = if self.pos < self.sustain_end { self.amplitude }
        else {
            let dl = self.total - self.sustain_end;
            let dp = self.pos - self.sustain_end;
            self.amplitude * (dl.saturating_sub(dp)) as i32 / dl.max(1) as i32
        };
        let noise = self.lfsr.next_sample(env as i16) as i32;
        let filtered = self.filter.process(noise);
        self.sweep_counter += 1;
        if self.sweep_counter >= self.sweep_step {
            self.sweep_counter = 0;
            let r100 = (self.cutoff_end_mhz / 100) as i32 - (self.cutoff_start_mhz / 100) as i32;
            let interp = r100 * self.pos as i32 / self.total.max(1) as i32;
            let cutoff = (self.cutoff_start_mhz as i32 + interp * 100).max(50_000) as u32;
            self.filter.retune(self.sample_rate, cutoff);
        }
        self.pos += 1;
        Some(filtered.clamp(i16::MIN as i32, i16::MAX as i32) as i16)
    }
}

struct HyperInGen {
    phase_acc: u32, phase_step: u32, step_delta: u32,
    envelope: i32, env_delta: i32, remaining: u32,
}
impl HyperInGen {
    fn new(sr: u32) -> Self {
        let duration = sr / 5;
        let step_lo = hz_to_step_mhz(200_000, sr);
        let step_hi = hz_to_step_mhz(2_000_000, sr);
        let step_delta = (step_hi - step_lo) / duration.max(1);
        let amplitude: i32 = 6144;
        let env_delta = (amplitude / duration.max(1) as i32).max(1);
        Self { phase_acc: 0, phase_step: step_lo, step_delta,
               envelope: amplitude, env_delta, remaining: duration }
    }
    fn next_sample(&mut self) -> Option<i16> {
        if self.remaining == 0 || self.envelope <= 0 { return None; }
        self.remaining -= 1;
        self.phase_acc = self.phase_acc.wrapping_add(self.phase_step);
        let sq = if (self.phase_acc >> (ACCUMULATOR_BITS - 1)) & 1 == 1
            { self.envelope } else { -self.envelope };
        self.phase_step = self.phase_step.saturating_add(self.step_delta);
        self.envelope -= self.env_delta;
        Some(sq as i16)
    }
}

struct HyperOutOkGen {
    phase_acc: u32, step1: u32, step2: u32, pos: u32,
    note1_end: u32, silence_end: u32, note2_end: u32, amplitude: i16,
}
impl HyperOutOkGen {
    fn new(sr: u32) -> Self {
        Self { phase_acc: 0, step1: hz_to_step_mhz(800_000, sr),
               step2: hz_to_step_mhz(600_000, sr), pos: 0,
               note1_end: sr / 20, silence_end: sr / 20 + sr * 3 / 100,
               note2_end: sr / 20 + sr * 3 / 100 + sr * 7 / 100, amplitude: 6144 }
    }
    fn next_sample(&mut self) -> Option<i16> {
        if self.pos >= self.note2_end { return None; }
        let r = if self.pos < self.note1_end {
            self.phase_acc = self.phase_acc.wrapping_add(self.step1);
            if (self.phase_acc >> (ACCUMULATOR_BITS - 1)) & 1 == 1 { self.amplitude } else { -self.amplitude }
        } else if self.pos < self.silence_end { 0 }
        else {
            self.phase_acc = self.phase_acc.wrapping_add(self.step2);
            if (self.phase_acc >> (ACCUMULATOR_BITS - 1)) & 1 == 1 { self.amplitude } else { -self.amplitude }
        };
        self.pos += 1; Some(r)
    }
}

struct HyperOutFailGen { phase: u8, sweep: HyperOutFailSweep, explosion: ShipExplodeGen }
struct HyperOutFailSweep { phase_acc: u32, phase_step: u32, step_delta: u32, remaining: u32, amplitude: i16 }
impl HyperOutFailGen {
    fn new(sr: u32) -> Self {
        let d = sr / 50;
        let lo = hz_to_step_mhz(200_000, sr);
        let hi = hz_to_step_mhz(1_500_000, sr);
        Self { phase: 0,
            sweep: HyperOutFailSweep { phase_acc: 0, phase_step: lo,
                step_delta: (hi - lo) / d.max(1), remaining: d, amplitude: 8192 },
            explosion: ShipExplodeGen::new(sr) }
    }
    fn next_sample(&mut self) -> Option<i16> {
        if self.phase == 0 {
            if self.sweep.remaining == 0 { self.phase = 1; return self.explosion.next_sample(); }
            self.sweep.remaining -= 1;
            self.sweep.phase_acc = self.sweep.phase_acc.wrapping_add(self.sweep.phase_step);
            let out = if (self.sweep.phase_acc >> (ACCUMULATOR_BITS - 1)) & 1 == 1
                { self.sweep.amplitude } else { -self.sweep.amplitude };
            self.sweep.phase_step = self.sweep.phase_step.saturating_add(self.sweep.step_delta);
            Some(out)
        } else { self.explosion.next_sample() }
    }
}

struct StarWarpGen { lfsr: Lfsr, filter: Biquad, envelope: i32, env_delta: i32, remaining: u32 }
impl StarWarpGen {
    fn new(sr: u32) -> Self {
        let d = sr / 10; let a: i32 = 4096;
        Self { lfsr: Lfsr::new(0xCAFE), filter: Biquad::lowpass(sr, 1_200_000),
               envelope: a, env_delta: (a / d.max(1) as i32).max(1), remaining: d }
    }
    fn next_sample(&mut self) -> Option<i16> {
        if self.remaining == 0 || self.envelope <= 0 { return None; }
        self.remaining -= 1;
        let n = self.lfsr.next_sample(self.envelope as i16) as i32;
        let f = self.filter.process(n);
        self.envelope -= self.env_delta;
        Some(f.clamp(i16::MIN as i32, i16::MAX as i32) as i16)
    }
}

struct ScorePointGen {
    phase_acc: u32, step_c5: u32, step_e5: u32, step_g5: u32,
    pos: u32, note_dur: u32, decay_end: u32, amplitude: i32,
}
impl ScorePointGen {
    fn new(sr: u32) -> Self {
        let nd = sr / 25; let dd = sr * 9 / 50;
        Self { phase_acc: 0, step_c5: hz_to_step_mhz(523_250, sr),
               step_e5: hz_to_step_mhz(659_260, sr), step_g5: hz_to_step_mhz(783_990, sr),
               pos: 0, note_dur: nd, decay_end: nd * 3 + dd, amplitude: 6144 }
    }
    fn next_sample(&mut self) -> Option<i16> {
        if self.pos >= self.decay_end { return None; }
        let ae = self.note_dur * 3;
        let (step, env) = if self.pos < self.note_dur { (self.step_c5, self.amplitude) }
        else if self.pos < self.note_dur * 2 { (self.step_e5, self.amplitude) }
        else if self.pos < ae { (self.step_g5, self.amplitude) }
        else {
            let dl = self.decay_end - ae; let dp = self.pos - ae;
            (self.step_g5, self.amplitude * (dl.saturating_sub(dp)) as i32 / dl.max(1) as i32)
        };
        self.phase_acc = self.phase_acc.wrapping_add(step);
        let out = if (self.phase_acc >> (ACCUMULATOR_BITS - 1)) & 1 == 1 { env } else { -env };
        self.pos += 1; Some(out as i16)
    }
}

// ─────────────────────────────────────────────────────────────────────
// FxMixer — no ring buffer, no Arc, no atomics
// ─────────────────────────────────────────────────────────────────────

const MAX_ACTIVE_FX: usize = 4;

/// Attenuation shifts applied by the cpal backend when mixing music + FX.
pub const FX_ATTENUATION_SHIFT: u32 = 0;
pub const MUSIC_ATTENUATION_SHIFT: u32 = 2;

/// Mixes up to [`MAX_ACTIVE_FX`] concurrent one-shot effects.
///
/// Call [`push_event`] to spawn a generator, and [`next_sample`] to
/// advance all active generators by one sample and return their sum.
///
/// [`push_event`]: FxMixer::push_event
/// [`next_sample`]: FxMixer::next_sample
pub struct FxMixer {
    slots: [Option<ActiveFx>; MAX_ACTIVE_FX],
    sample_rate: u32,
}

impl FxMixer {
    pub fn new(sample_rate: u32) -> Self {
        Self { slots: [None, None, None, None], sample_rate }
    }

    /// Spawn the generator for `event`.  If all slots are occupied,
    /// the oldest (slot 0) is replaced.
    pub fn push_event(&mut self, event: AudioEvent) {
        let sr = self.sample_rate;
        let gen = match event {
            AudioEvent::TorpedoFire  => ActiveFx::TorpedoFire(TorpedoFireGen::new(sr)),
            AudioEvent::TorpedoPuff  => ActiveFx::TorpedoPuff(TorpedoPuffGen::new(sr)),
            AudioEvent::ShipExplode  => ActiveFx::ShipExplode(ShipExplodeGen::new(sr)),
            AudioEvent::HyperIn      => ActiveFx::HyperIn(HyperInGen::new(sr)),
            AudioEvent::HyperOutOk   => ActiveFx::HyperOutOk(HyperOutOkGen::new(sr)),
            AudioEvent::HyperOutFail => ActiveFx::HyperOutFail(HyperOutFailGen::new(sr)),
            AudioEvent::StarWarp     => ActiveFx::StarWarp(StarWarpGen::new(sr)),
            AudioEvent::ScorePoint   => ActiveFx::ScorePoint(ScorePointGen::new(sr)),
        };
        for slot in &mut self.slots {
            if slot.is_none() { *slot = Some(gen); return; }
        }
        self.slots[0] = Some(gen);
    }

    #[inline]
    pub fn next_sample(&mut self) -> i32 {
        let mut sum: i32 = 0;
        for slot in &mut self.slots {
            if let Some(gen) = slot {
                match gen.next_sample() {
                    Some(s) => sum += s as i32,
                    None => *slot = None,
                }
            }
        }
        sum
    }
}
