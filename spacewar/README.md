# Spacewar! 4.8 — Rust

Faithful reimplementation of the PDP-1 **Spacewar! 4.8** (July 1963)
in Rust. Fixed-point everywhere, zero `libm`, `no_std` core.

*Two ships, a gravity well, a few stars, and a thoroughly inadvisable
"hyperspace" button.*

![Two ships, torpedoes and the star](../docs/img/spacewar.png)

This is [Sébastien Béchet's recreation](https://codeberg.org/sbechet/spacewar) with
our additions: a version for 2–8 players on one screen, fullscreen, gamepads and a
reworked phosphor glow. This branch keeps to the rules of the original, graded in
[docs/FIDELITY.md](../docs/FIDELITY.md). It is part of [Relive](../README.md), but builds on its own
with Cargo and shares no code with the other games there.

| Program | Players | What it is |
|---|---|---|
| `spacewar-multiplayer` | 2–8 | everyone joins in a lobby; the last ship standing scores ([MULTIPLAYER.md](MULTIPLAYER.md)) |
| `spacewar` | 2 | the classic 1963 game, with music |

## Quick start

Run these in this folder, `spacewar/`. Rust 1.85 or newer; Linux also needs the
[libraries below](#build-dependencies).

```bash
cargo run --release -p spacewar_multiplayer   # 2-8 players
cargo run --release -p spacewar               # the classic for two, Linux/Windows
cargo run --release -p spacewar_softbuffer    # the classic for two, also macOS; keyboard only
```

`cargo build --release` builds the first two into `target/release/`. Do not add
`--workspace` to it: `spacewar_softbuffer` also makes a program called `spacewar`
and can replace the classic one. `cargo test --workspace` is fine.

Opens fullscreen with a square playfield and black bars at the sides; the
minifb frontends also accept `--windowed`. The title screen shows the
controls — press any key or controller button to play.
Escape returns to the title, Escape again quits.

As in 1963 a match has no end; `--rounds N` plays 1 to 31 rounds, and more while
the lead is tied. A round is decided when a ship is gone or both are out of
torpedoes. Play then goes on for 7.4 seconds, and a ship that is still there
scores. `spacewar_softbuffer` has no `--rounds`.

## Local 2–8 player extension

`spacewar_multiplayer` is a separate frontend with a
pre-match lobby, keyboard fallback, `gilrs` joystick hotplug support, per-player
colours, and last-ship-standing rounds. The classic `spacewar` binary and its
original two-player flow remain available.

See [MULTIPLAYER.md](MULTIPLAYER.md) for controls, architecture, build details,
and the distinction between this faithful 4.8 (1963) recreation and the exact
1962 3.1 release.

## Controls

|                | Player 1           | Player 2            |
|----------------|--------------------|--------------------|
| Rotate CCW     | **X**              | **J** / **←**      |
| Rotate CW      | **C**              | **L** / **→**      |
| Thrust         | **V**              | **I** / **↑**      |
| Fire           | **B**              | **K** / **↓**      |
| Hyperspace     | **X+C** together   | **J+L** / **←+→**  |

Same physical positions on AZERTY and QWERTY — no remapping needed.

The minifb frontend also reads gamepads, alongside the keyboard. The first two
controllers to press a button become player 1 and player 2; unplugging one
frees its place. D-pad or left stick rotates, R2 or D-pad up thrusts, South
(Cross) fires, North (Triangle) is hyperspace and Select works like
Escape. On a sideways Wii Remote: D-pad, 1 thrust, 2 fire, A/B hyperspace,
- for Escape. Off-centre and jittery sticks are compensated, see [MULTIPLAYER.md](MULTIPLAYER.md#worn-sticks).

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
cargo run --release -p spacewar                                          # all features (default)
cargo run --release -p spacewar --no-default-features                  # raw display, no stars, no music
cargo run --release -p spacewar --no-default-features --features stars # raw + starfield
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
spacewar_desktop      std                  Fullscreen window + gamepad input for the minifb bins
spacewar_multiplayer  std                  2–8 player lobby frontend (bin: spacewar-multiplayer)
spacewar_minifb       std (bin: spacewar)  minifb desktop backend (Linux/Windows)
spacewar_softbuffer   std (bin: spacewar)   softbuffer + winit backend (cross-platform)
```

Each crate has its own README with detailed technical notes.

## Build dependencies

**Linux**: `libxkbcommon-dev`, `libwayland-dev`, `libudev-dev` (gamepads), `libasound2-dev` (sound).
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

## Credits and license

Rust recreation by Sébastien Béchet,
[codeberg.org/sbechet/spacewar](https://codeberg.org/sbechet/spacewar), revision
`81139e4`; its history is part of this repository's. CC0 1.0 Universal — public
domain, honouring the original authors' tradition. Our additions are CC0 as well.
See [LICENSE](LICENSE).

Spacewar! was conceived in 1961 by Martin Graetz, Stephen Russell, and Wayne
Wiitanen. It was first realized on the PDP-1 in 1962 by Stephen Russell, Peter
Samson, Dan Edwards, and Martin Graetz, together with Alan Kotok, Steve Piner,
and Robert A Saunders. Spacewar! is in the public domain, but this credit
paragraph must accompany all distributed versions of the program.
