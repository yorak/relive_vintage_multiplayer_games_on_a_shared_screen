# `spacewar_music`

cpal audio backend for the Spacewar! soundtrack.

Wraps [`spacewar_synth`](../spacewar_synth/README.md) with a cpal
output stream: opens the default audio device, compiles the four
Bach BWV 578 voices into integer tables, starts a real-time callback
at 48 kHz and returns an `FxSender` for the game thread to trigger
sound effects.

## Architecture

```text
spacewar_synth          (no_std + alloc)
  Score → CompiledVoice → VoiceCursor → render_frames
  AudioEvent → FxMixer
       │
spacewar_music          (std, this crate)
  MusicPlayer            opens cpal stream, owns the callback
  FxRingBuf              lock-free SPSC ring buffer (Arc + atomics)
  FxSender               game-thread handle, pushes AudioEvent
```

## Modules

| File       | Role |
|------------|------|
| `lib.rs`   | `MusicPlayer::new()` — opens cpal, parses scores (via `spacewar_synth`), starts the stream. |
| `fx.rs`    | `FxRingBuf` (SPSC), `FxSender`, `drain_into_mixer()`. Re-exports `AudioEvent`, `FxMixer` from `spacewar_synth`. |

## Usage

```rust
use spacewar_music::MusicPlayer;
use spacewar_music::fx::{AudioEvent, FxSender};

let (player, fx_sender) = MusicPlayer::new().unwrap();

// Game thread — trigger FX:
fx_sender.push(AudioEvent::TorpedoFire);

// Title screen — music plays:
player.set_music_muted(false);

// In-game — music off, FX only:
player.set_music_muted(true);

// Global mute (F8):
player.set_muted(true);
```

## License

CC0 1.0 Universal (public domain).
