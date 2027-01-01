# `spacewar_music_c64`

`no_std` + `alloc`. SID chip music player for the Commodore 64.

Drives the MOS 6581/8580 SID to play the Bach BWV 578 fugue (2 of 4
voices) and procedural sound effects, using score data from
[`spacewar_synth`](../spacewar_synth/README.md).

## Architecture

- **Voices 1–2**: music (two Bach voices, square wave via SID pulse)
- **Voice 3**: sound effects (square or noise, stolen when an FX fires)

The player is driven frame-by-frame at 50 Hz (PAL) or 60 Hz (NTSC).
All per-frame arithmetic is u16/u8 — zero u32, zero u64, optimal for
the 6502.

## SID frequency

Pre-computed `const` lookup tables map the 12 chromatic classes in
octave 1 to SID register values. Higher octaves are a single left
shift:

```rust
sid_freq = PAL_SID_FREQ_OCT1[class] << (octave - 1)
```

No floating-point. No u64. ~10 cycles on the 6502.

## Voice assignment

The SID has 3 voices, the Bach fugue has 4. `VoiceAssignment`
selects which two voices to play:

| Assignment         | Voice 1 | Voice 2 |
|--------------------|---------|---------|
| `BassAndTreble`    | Bass    | Treble  |
| `BassAndAlto`      | Bass    | Alto    |
| `TenorAndTreble`   | Tenor   | Treble  |
| `TenorAndAlto`     | Tenor   | Alto    |

## Usage

```rust
use spacewar_music_c64::*;

let mut player = SidPlayer::new_pal(VoiceAssignment::BassAndTreble);
let mut sid = HardwareSid;
player.init(&mut sid);

// In the raster interrupt (50 Hz):
player.tick(&mut sid);

// Game event:
player.push_event(spacewar_synth::fx::AudioEvent::TorpedoFire);
```

## `SidChip` trait

Hardware access is abstracted behind `SidChip`. `HardwareSid`
writes directly to `$D400` via `mos-hardware` volatile registers.
For testing on desktop, implement a mock.

## Memory footprint

~100 events × 4 bytes × 2 voices ≈ 800 bytes for compiled tables,
plus ~200 bytes of player state.

## License

CC0 1.0 Universal (public domain).
