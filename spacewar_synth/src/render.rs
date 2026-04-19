//! Hot-path render helper — fills an i16 buffer with 4-voice synthesis.
//!
//! **Zero floating-point.** All per-sample arithmetic is integer.

use crate::compiled::{CompiledVoice, VoiceCursor};
use crate::filter::Biquad;

/// Render `count` frames into `data` starting at frame offset
/// `frame_off`, reading from compiled voices starting at sample
/// position `start_pos` (which must not wrap within the run).
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub fn render_frames(
    data: &mut [i16],
    frame_off: usize,
    count: usize,
    start_pos: u32,
    channels: usize,
    muted: bool,
    cur_l0: &mut VoiceCursor,
    voice_l0: &CompiledVoice,
    cur_l1: &mut VoiceCursor,
    voice_l1: &CompiledVoice,
    cur_r0: &mut VoiceCursor,
    voice_r0: &CompiledVoice,
    cur_r1: &mut VoiceCursor,
    voice_r1: &CompiledVoice,
    lpf_l: &mut Biquad,
    lpf_r: &mut Biquad,
) {
    if muted {
        let start = frame_off * channels;
        let end = start + count * channels;
        for s in &mut data[start..end] {
            *s = 0;
        }
        return;
    }

    for i in 0..count {
        let pos = start_pos + i as u32;

        let raw_l = cur_l0.sample(pos, voice_l0) as i32
                  + cur_l1.sample(pos, voice_l1) as i32;
        let raw_r = cur_r0.sample(pos, voice_r0) as i32
                  + cur_r1.sample(pos, voice_r1) as i32;

        let out_l = lpf_l.process(raw_l);
        let out_r = lpf_r.process(raw_r);

        let base = (frame_off + i) * channels;
        data[base] = out_l.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        if channels >= 2 {
            data[base + 1] = out_r.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        }
        for c in 2..channels {
            data[base + c] = 0;
        }
    }
}
