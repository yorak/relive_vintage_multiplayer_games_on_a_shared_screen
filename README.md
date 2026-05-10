# Spacewar! 4.8 — Rust

Faithful reimplementation of the PDP-1 **Spacewar! 4.8** (July 1963)
in Rust. Fixed-point everywhere, zero `libm`, `no_std` core.

*Two ships, a gravity well, a few stars, and a thoroughly inadvisable
"hyperspace" button.*

## Quick start

```bash
# Desktop (minifb — Linux/Windows)
cargo run --release

# Desktop (softbuffer + winit — Linux/Windows/macOS)
cargo run --release -p spacewar_softbuffer

# Install from git (choose one)
cargo install --git https://codeberg.org/sbechet/spacewar spacewar              # minifb
cargo install --git https://codeberg.org/sbechet/spacewar spacewar_softbuffer    # softbuffer (Mac)
spacewar
```

Opens fullscreen. Title screen shows controls — press any key to play.
Escape returns to the title, Escape again quits.
First to **10 points** wins the match.

## Controls

|                | Player 1           | Player 2            |
|----------------|--------------------|--------------------|
| Rotate CCW     | **X**              | **J** / **←**      |
| Rotate CW      | **C**              | **L** / **→**      |
| Thrust         | **V**              | **I** / **↑**      |
| Fire           | **B**              | **K** / **↓**      |
| Hyperspace     | **X+C** together   | **J+L** / **←+→**  |

Same physical positions on AZERTY and QWERTY — no remapping needed.

## Sense switches (F1–F8)

| Key | Effect                                         |
|-----|-------------------------------------------------|
| F1  | No angular inertia                              |
| F2  | Light central star (weaker gravity)             |
| F3  | Auto-fire (hold to shoot)                       |
| F4  | Hide starfield                                  |
| F5  | Star teleports instead of killing               |
| F6  | No gravity (hides the star)                     |
| F7  | No torpedo space-warp (default: ON)             |
| F8  | Mute / unmute music                             |

LEDs in the bottom-left corner show the current state.

## Features

```bash
cargo run --release                        # all features (default)
cargo run --release --no-default-features  # raw display, no stars, no music
cargo run --release --features stars       # raw + starfield
```

| Feature    | Default | Effect |
|------------|---------|--------|
| `phosphor` | ✓       | CRT phosphor simulation (bloom, P7 fade, trails) |
| `stars`    | ✓       | 469-star Expensive Planetarium background |
| `music`    | ✓       | Bach BWV 578 fugue + procedural sound effects |

Without `phosphor`, the raw display backend is used automatically
(no trails, minimal bloom).

## Workspace layout

```
spacewar_core         no_std, zero-dep     Game logic, physics, traits
spacewar_synth        no_std + alloc       Score parser, synthesis engine, FX generators
spacewar_phosphor     no_std + alloc       CRT phosphor Display proxy (bloom + P7 fade)
spacewar_raw          no_std + alloc       Lightweight raw-dot Display proxy
spacewar_music        std                  cpal audio backend for spacewar_synth
spacewar_music_c64    no_std + alloc       SID chip backend for spacewar_synth
spacewar_frontend     no_std + alloc       Game loop, HUD, title/game-over screens
spacewar_minifb       std (bin: spacewar)  minifb desktop backend (Linux/Windows)
spacewar_softbuffer   std (bin: spacewar)   softbuffer + winit backend (cross-platform)
```

Each crate has its own README with detailed technical notes.

## Build dependencies

**Linux**: `libxkbcommon-dev`, `libwayland-dev` (or X11 equivalents).
**macOS**: use `spacewar_softbuffer` (`-p spacewar_softbuffer`).
**Windows**: no extra dependencies.

## Cross-compilation

```bash
./build_softbuffer.sh              # linux + windows + macOS (all)
./build_softbuffer.sh mac-arm      # macOS Apple Silicon only
./build_minifb.sh                  # linux + windows (no macOS)
```

See [`build_softbuffer.md`](build_softbuffer.md) and
[`build_minifb.md`](build_minifb.md) for prerequisites and setup.

## License

CC0 1.0 Universal — public domain, honouring the original authors'
tradition.
