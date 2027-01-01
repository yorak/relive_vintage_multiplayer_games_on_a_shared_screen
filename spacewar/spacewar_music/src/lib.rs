//! Spacewar! soundtrack — cpal audio backend.
//!
//! Wraps `spacewar_synth` (the synthesis engine) with a cpal output
//! stream.  Looping playback of J.S. Bach's *Fugue in G minor*
//! (BWV 578) with procedural sound effects.

#![deny(unsafe_code)]

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

pub mod fx;

use spacewar_synth::compiled::{CompiledVoice, VoiceCursor};
use spacewar_synth::filter::Biquad;
use spacewar_synth::score::Score;
use spacewar_synth::render::render_frames;
use spacewar_synth::{
    BASS_SCORE_SRC, TENOR_SCORE_SRC, ALTO_SCORE_SRC, TREBLE_SCORE_SRC,
    BPM, BEATS_PER_MEASURE, FILTER_CUTOFF_MHZ, PREFERRED_SAMPLE_RATE_HZ,
};
use fx::{FxMixer, FX_ATTENUATION_SHIFT, MUSIC_ATTENUATION_SHIFT, drain_into_mixer};

// ─────────────────────────────────────────────────────────────────────
// Error type
// ─────────────────────────────────────────────────────────────────────

#[derive(Debug)]
pub enum MusicError {
    NoDevice,
    NoSuitableConfig,
    UnsupportedSampleFormat,
    DefaultConfig(cpal::DefaultStreamConfigError),
    SupportedConfigs(cpal::SupportedStreamConfigsError),
    BuildStream(cpal::BuildStreamError),
    PlayStream(cpal::PlayStreamError),
}

impl fmt::Display for MusicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MusicError::NoDevice => write!(f, "no default audio output device"),
            MusicError::NoSuitableConfig => write!(f, "no suitable stereo I16 output configuration"),
            MusicError::UnsupportedSampleFormat => write!(f, "only I16 sample format is supported"),
            MusicError::DefaultConfig(e) => write!(f, "failed to query default config: {e}"),
            MusicError::SupportedConfigs(e) => write!(f, "failed to enumerate configs: {e}"),
            MusicError::BuildStream(e) => write!(f, "failed to build output stream: {e}"),
            MusicError::PlayStream(e) => write!(f, "failed to start output stream: {e}"),
        }
    }
}

impl std::error::Error for MusicError {}

// ─────────────────────────────────────────────────────────────────────
// Public player
// ─────────────────────────────────────────────────────────────────────

pub struct MusicPlayer {
    _stream: cpal::Stream,
    muted: Arc<AtomicBool>,
    music_muted: Arc<AtomicBool>,
}

impl MusicPlayer {
    pub fn new() -> Result<(Self, fx::FxSender), MusicError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(MusicError::NoDevice)?;

        let config = pick_output_config(&device)?;
        let sample_format = config.sample_format();
        let sample_rate = config.sample_rate();
        let channels = config.channels() as usize;
        let stream_config: cpal::StreamConfig = config.into();

        if sample_format != cpal::SampleFormat::I16 {
            return Err(MusicError::UnsupportedSampleFormat);
        }

        let bass_score = Score::parse(BASS_SCORE_SRC);
        let tenor_score = Score::parse(TENOR_SCORE_SRC);
        let alto_score = Score::parse(ALTO_SCORE_SRC);
        let treble_score = Score::parse(TREBLE_SCORE_SRC);

        let bass_compiled = CompiledVoice::compile(&bass_score, sample_rate, BPM, BEATS_PER_MEASURE);
        let tenor_compiled = CompiledVoice::compile(&tenor_score, sample_rate, BPM, BEATS_PER_MEASURE);
        let alto_compiled = CompiledVoice::compile(&alto_score, sample_rate, BPM, BEATS_PER_MEASURE);
        let treble_compiled = CompiledVoice::compile(&treble_score, sample_rate, BPM, BEATS_PER_MEASURE);

        let loop_len = bass_compiled.loop_len;

        let mut cur_l0 = VoiceCursor::new();
        let mut cur_l1 = VoiceCursor::new();
        let mut cur_r0 = VoiceCursor::new();
        let mut cur_r1 = VoiceCursor::new();

        let mut lpf_left = Biquad::lowpass(sample_rate, FILTER_CUTOFF_MHZ);
        let mut lpf_right = Biquad::lowpass(sample_rate, FILTER_CUTOFF_MHZ);

        let muted = Arc::new(AtomicBool::new(false));
        let muted_cb = Arc::clone(&muted);

        let music_muted = Arc::new(AtomicBool::new(false));
        let music_muted_cb = Arc::clone(&music_muted);

        let (fx_sender, fx_ring) = fx::fx_channel();
        let mut fx_mixer = FxMixer::new(sample_rate);

        let mut play_pos: u32 = 0;

        let err_fn = |err| eprintln!("spacewar_music: stream error: {err}");

        let stream = device
            .build_output_stream(
                &stream_config,
                move |data: &mut [i16], _info: &cpal::OutputCallbackInfo| {
                    let is_muted = muted_cb.load(Ordering::Relaxed);
                    let is_music_muted = music_muted_cb.load(Ordering::Relaxed);
                    let silence_music = is_muted || is_music_muted;
                    let frame_count = data.len() / channels;

                    let before_wrap = (loop_len - play_pos) as usize;

                    if frame_count <= before_wrap {
                        render_frames(
                            data, 0, frame_count, play_pos, channels, silence_music,
                            &mut cur_l0, &alto_compiled,
                            &mut cur_l1, &treble_compiled,
                            &mut cur_r0, &bass_compiled,
                            &mut cur_r1, &tenor_compiled,
                            &mut lpf_left, &mut lpf_right,
                        );
                        play_pos += frame_count as u32;
                        if play_pos >= loop_len {
                            play_pos = 0;
                            cur_l0.reset(); cur_l1.reset();
                            cur_r0.reset(); cur_r1.reset();
                        }
                    } else {
                        let first = before_wrap;
                        render_frames(
                            data, 0, first, play_pos, channels, silence_music,
                            &mut cur_l0, &alto_compiled,
                            &mut cur_l1, &treble_compiled,
                            &mut cur_r0, &bass_compiled,
                            &mut cur_r1, &tenor_compiled,
                            &mut lpf_left, &mut lpf_right,
                        );
                        cur_l0.reset(); cur_l1.reset();
                        cur_r0.reset(); cur_r1.reset();

                        let second = frame_count - first;
                        render_frames(
                            data, first, second, 0, channels, silence_music,
                            &mut cur_l0, &alto_compiled,
                            &mut cur_l1, &treble_compiled,
                            &mut cur_r0, &bass_compiled,
                            &mut cur_r1, &tenor_compiled,
                            &mut lpf_left, &mut lpf_right,
                        );
                        play_pos = second as u32;
                    }

                    // FX post-pass
                    drain_into_mixer(&fx_ring, &mut fx_mixer);
                    for i in 0..frame_count {
                        let fx_raw = fx_mixer.next_sample();
                        let fx = (fx_raw >> FX_ATTENUATION_SHIFT) as i32;
                        let base = i * channels;
                        if !is_muted {
                            let ml = (data[base] as i32) >> MUSIC_ATTENUATION_SHIFT;
                            data[base] = (ml + fx).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                            if channels >= 2 {
                                let mr = (data[base + 1] as i32) >> MUSIC_ATTENUATION_SHIFT;
                                data[base + 1] = (mr + fx).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                            }
                        }
                    }
                },
                err_fn,
                None,
            )
            .map_err(MusicError::BuildStream)?;

        stream.play().map_err(MusicError::PlayStream)?;

        Ok((
            Self { _stream: stream, muted, music_muted },
            fx_sender,
        ))
    }

    pub fn set_muted(&self, muted: bool) { self.muted.store(muted, Ordering::Relaxed); }
    pub fn is_muted(&self) -> bool { self.muted.load(Ordering::Relaxed) }
    pub fn set_music_muted(&self, muted: bool) { self.music_muted.store(muted, Ordering::Relaxed); }
    pub fn is_music_muted(&self) -> bool { self.music_muted.load(Ordering::Relaxed) }
}

// ─────────────────────────────────────────────────────────────────────
// Config selection
// ─────────────────────────────────────────────────────────────────────

fn pick_output_config(device: &cpal::Device) -> Result<cpal::SupportedStreamConfig, MusicError> {
    let default = device.default_output_config().map_err(MusicError::DefaultConfig)?;
    if default.channels() >= 2 && default.sample_format() == cpal::SampleFormat::I16 {
        return Ok(default);
    }

    let configs = device.supported_output_configs().map_err(MusicError::SupportedConfigs)?;
    let mut best_stereo: Option<cpal::SupportedStreamConfig> = None;
    let mut best_multi: Option<cpal::SupportedStreamConfig> = None;

    for range in configs {
        if range.sample_format() != cpal::SampleFormat::I16 || range.channels() < 2 { continue; }
        let min = range.min_sample_rate();
        let max = range.max_sample_rate();
        let sr = if min <= PREFERRED_SAMPLE_RATE_HZ && PREFERRED_SAMPLE_RATE_HZ <= max {
            PREFERRED_SAMPLE_RATE_HZ
        } else { max };
        let config = range.with_sample_rate(sr);
        if config.channels() == 2 { best_stereo.get_or_insert(config); }
        else { best_multi.get_or_insert(config); }
    }

    best_stereo.or(best_multi).ok_or(MusicError::NoSuitableConfig)
}
