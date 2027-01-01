# `spacewar_synth`

`no_std` + `alloc`. Harmony Compiler synthesis engine for Spacewar!

Provides everything needed to play the Bach BWV 578 fugue and
procedural sound effects on any hardware — the actual audio output
is handled by backend crates (`spacewar_music` for cpal,
`spacewar_music_c64` for the SID chip).

## Architecture

```text
scores/*.txt          (4 text files, embedded at compile time)
       │
       ▼
   Score::parse       score.rs — tokenises the "Harmony Compiler" DSL
       │                         produces Vec<ScoreEvent>
       ▼
 CompiledVoice::compile   compiled.rs — pre-computes a table of
       │                  (end_sample, phase_step) per event
       │                  ~50 entries/voice, ~400 bytes each
       │                  All computation is integer, runs once.
       ▼
  VoiceCursor::sample     compiled.rs — sequential O(1) amortised read
       │                  1 u32 comparison + 1 wrapping_add + 1 bit-test
       │                  per sample per voice. Zero float.
       ▼
   render_frames          render.rs — cross-wired stereo mix (4 cursors)
       │                  then Biquad Q2.14 lowpass filtering
       │
       │   ┌──────────────┐
       └──→│  FxMixer     │──→ mono FX sum (i32)
           └──────────────┘
```

## Modules

| File           | Role |
|----------------|------|
| `score.rs`     | Score DSL parser. Produces `Score { events: Vec<ScoreEvent> }`. |
| `compiled.rs`  | Compiles `Score` → `CompiledVoice` (integer table) + `VoiceCursor` (playback head). |
| `filter.rs`    | Direct Form I biquad lowpass, Q2.14 arithmetic. |
| `fx.rs`        | `AudioEvent` enum, one-shot FX generators, `FxMixer`. No ring buffer, no atomics. |
| `render.rs`    | `render_frames()` — 4-voice stereo render loop with mute short-circuit. |
| `synth.rs`     | Phase-accumulator square-wave generator. Test-only; validates `compiled.rs`. |
| `lib.rs`       | Re-exports, embedded score data, constants (BPM, filter cutoff, etc.). |

## Sound effects

Each effect is a one-shot generator producing i16 samples until
natural termination. Zero float per sample.

| Effect              | Synthesis |
|---------------------|-----------|
| **Torpedo fire**    | Descending square-wave sweep 1200 → 200 Hz, 50 ms, linear decay. |
| **Torpedo puff**    | 16-bit LFSR white noise, 800 Hz lowpass, 150 ms, exponential decay. |
| **Ship explosion**  | Long white noise (600 ms), filter swept 3000 → 100 Hz, sustain + decay. |
| **Hyperspace in**   | Ascending sweep 200 → 2000 Hz, 200 ms, linear decay. |
| **Hyperspace out OK** | Two short descending notes: 800 Hz 50 ms, silence, 600 Hz 70 ms. |
| **Hyperspace fail** | Ascending attack 20 ms then explosion noise. |
| **Star warp**       | Bandpass-filtered noise 400–1200 Hz, 100 ms, fast decay. |
| **Score point**     | Ascending arpeggio C5 → E5 → G5 (40 ms each) then 180 ms decay. |

## Score format

Each voice is a text file in `src/scores/`. Tokens are whitespace-
separated, in the form `{note}t{duration}`:

- **note**: `A`–`G` (or `R` for rest), optional `#`/`b`, octave digit.
- **duration**: whole-note fraction denominator (`1` = whole, `4` = quarter, etc.).

Non-matching tokens (headers, measure numbers) are silently ignored.
All four voices must span exactly the same number of measures.

## License

CC0 1.0 Universal (public domain).
