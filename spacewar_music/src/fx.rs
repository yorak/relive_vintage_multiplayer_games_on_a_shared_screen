//! Cross-thread FX channel — lock-free SPSC ring buffer.
//!
//! The game thread pushes [`AudioEvent`]s via [`FxSender`]; the audio
//! callback drains them into the [`FxMixer`] (from `spacewar_synth`).

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;

pub use spacewar_synth::fx::{AudioEvent, FxMixer, FX_ATTENUATION_SHIFT, MUSIC_ATTENUATION_SHIFT};

// ─────────────────────────────────────────────────────────────────────
// Lock-free SPSC ring buffer (16 slots)
// ─────────────────────────────────────────────────────────────────────

const RING_SIZE: usize = 16;
const RING_EMPTY: u8 = 0xFF;

pub struct FxRingBuf {
    buf: [AtomicU8; RING_SIZE],
    write: AtomicU32,
    read: AtomicU32,
}

impl FxRingBuf {
    fn new() -> Self {
        #[allow(clippy::declare_interior_mutable_const)]
        const INIT: AtomicU8 = AtomicU8::new(RING_EMPTY);
        Self { buf: [INIT; RING_SIZE], write: AtomicU32::new(0), read: AtomicU32::new(0) }
    }

    fn push(&self, ev: AudioEvent) {
        let w = self.write.load(Ordering::Relaxed);
        let r = self.read.load(Ordering::Acquire);
        if w.wrapping_sub(r) >= RING_SIZE as u32 { return; }
        let idx = (w as usize) & (RING_SIZE - 1);
        self.buf[idx].store(ev as u8, Ordering::Relaxed);
        self.write.store(w.wrapping_add(1), Ordering::Release);
    }

    pub fn pop(&self) -> Option<AudioEvent> {
        let r = self.read.load(Ordering::Relaxed);
        let w = self.write.load(Ordering::Acquire);
        if r == w { return None; }
        let idx = (r as usize) & (RING_SIZE - 1);
        let val = self.buf[idx].load(Ordering::Relaxed);
        self.read.store(r.wrapping_add(1), Ordering::Release);
        AudioEvent::from_u8(val)
    }
}

pub struct FxSender { ring: Arc<FxRingBuf> }

impl FxSender {
    pub fn push(&self, ev: AudioEvent) { self.ring.push(ev); }
}

pub fn fx_channel() -> (FxSender, Arc<FxRingBuf>) {
    let ring = Arc::new(FxRingBuf::new());
    (FxSender { ring: Arc::clone(&ring) }, ring)
}

/// Drain all pending events from the ring buffer into the mixer.
pub fn drain_into_mixer(ring: &FxRingBuf, mixer: &mut FxMixer) {
    while let Some(ev) = ring.pop() {
        mixer.push_event(ev);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_push_pop() {
        let (sender, ring) = fx_channel();
        sender.push(AudioEvent::TorpedoFire);
        sender.push(AudioEvent::ShipExplode);
        assert_eq!(ring.pop(), Some(AudioEvent::TorpedoFire));
        assert_eq!(ring.pop(), Some(AudioEvent::ShipExplode));
        assert_eq!(ring.pop(), None);
    }

    #[test]
    fn ring_buffer_overflow() {
        let (sender, ring) = fx_channel();
        for _ in 0..20 { sender.push(AudioEvent::TorpedoFire); }
        let mut count = 0;
        while ring.pop().is_some() { count += 1; }
        assert_eq!(count, RING_SIZE);
    }
}
