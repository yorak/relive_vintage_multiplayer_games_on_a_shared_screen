# `spacewar_phosphor`

CRT display proxy between `spacewar_core` and any raster backend
(minifb, SDL, wgpu, bare-metal framebuffer…).

This crate implements the core's `Display` trait and simulates the
rendering of a PDP-1 **Type 30** CRT with P7 phosphor: differential
fade, bloom, and toroidal Q16.16 → pixel mapping. A vector or
embedded backend can bypass it and implement `Display` directly.

---

## Architecture: core / phosphor / backend

```
spacewar_core  ──Display.plot──▶  spacewar_phosphor  ──buffer()──▶  backend
   (no_std)                         (decay + compose)                (minifb)
```

The core knows nothing about windows, framebuffers or keyboards. It
exposes three traits that backends implement:

- **`Display`** — receives points via `plot(x, y, intensity)`.
- **`Input`** — provides a 4-bit control word per player, plus sense
  switches.
- **`Clock`** — paces the main loop.

`spacewar_phosphor` implements `Display` and handles everything
visual. The game loop (`Game::tick`) calls `begin_frame()`, emits
points via `plot()`, then `end_frame()`. The backend simply reads
`buffer()` to get an ARGB framebuffer ready to blit.

---

## The Type 30 CRT

The PDP-1 display has a logical resolution of 1024 × 1024 and
operates **point by point** via the `dpy` instruction. Coordinates
are 18-bit words: overflow produces a **free toroidal wrap** — a
ship exiting on the right reappears on the left. This behaviour is
mandatory and reproduced by the core; the coordinate → pixel
mapping is handled here.

The P7 phosphor produces the trails behind ships and the soft light
around the central star. Without it, the essential visual feel of the
game is lost.

---

## P7 phosphor simulation

Photographs of a running Type 30 show two things at once: bright, soft
blue-white dots for what is being drawn now, and a smooth green ribbon
behind anything that moves. P7 really has two layers, so the simulation
keeps two energies per pixel, RGB with 8 fractional bits:

| Layer | Shape of one dot | Blending | Decay per frame |
|-------|------------------|----------|-----------------|
| flash | bright core (radius 3 px) and faint halo (7 px) | maximum | ×0.60 |
| glow  | wide patch (9 px) | towards a ceiling | ×0.957 (half-life 0.6 s) |

A small constant loss is subtracted as well, so tails end in black.

- The **maximum** keeps the overlapping dots of a ship outline crisp.
- The **ceiling** makes the patches that a ship leaves in successive
  frames level out into an even ribbon. A ship crossing more than about
  20 pixels per frame, or a torpedo, leaves separate patches.

Kernels are round, `(1 - d²/R²)^k`, precomputed in integers.

A dim blue **ember** (slow blue tail) decays together with the glow. It
keeps the background stars, which are redrawn only every 12 frames, from
turning green or going dark. Strong glow covers it, so ships leave no
ghost outlines.

`end_frame()` clears the output and composes the layers. Flash hides the
glow below it, otherwise blue-white dots would turn green. Text and HUD
written through `buffer_mut()` must therefore be drawn after
`end_frame()`, every frame; the next `end_frame()` erases them.

All tuning values are constants at the top of `src/lib.rs`.

### Colours (Tint)

| Tint    | Flash | Glow |
|---------|-------|------|
| Default | blue-white core `(180, 210, 255)`, blue halo | P7 green `(70, 165, 45)` |
| others  | `Tint::rgb`, core slightly whitened | the same hue, darker |

---

## Performance — sparse active pixel list

Only lit pixels are stored: their indices, without duplicates, and their
energies in parallel dense arrays. A per-pixel map gives the position of
a pixel in those arrays. Pixels join when charged to a visible level
(2 of 255) and leave when they fall below it.

Dense storage matters because decay then walks memory linearly; with a
full-screen energy array most visits were cache misses. The remaining
full-buffer operation is clearing the output.

`Phosphor::with_active_hint(w, h, max_plots)` pre-allocates the arrays
from the maximum number of `plot()` calls per frame.

`examples/trail.rs` renders a scripted flight to PPM files and prints
the time per frame:

```bash
cargo run --release -p spacewar_phosphor --features spacewar_core/stars \
    --example trail -- OUT_DIR PLAYERS FRAME...
```

---

## Usage

```rust
use spacewar_core::Game;
use spacewar_phosphor::Phosphor;

let mut phosphor = Phosphor::new(960, 960);
let mut game = Game::new();

// … per frame …
game.tick(Default::default(), &mut phosphor);
// `phosphor.buffer()` is a `&[u32]` ARGB framebuffer, ready to blit.
```

No `unsafe`, no dependencies beyond `spacewar_core`. `no_std` with
`alloc` for `Vec` allocations; everything is integer arithmetic.

---

## Tests

```bash
cargo test -p spacewar_phosphor
```

They cover: fading fully to black, a consistent active list, round dots,
clipping at the edges, flash fading faster than glow, overlays erased by
the next frame, `clear()`, and a gapless trail at 8 pixels per frame.

---

## License

CC0 1.0 Universal (public domain).

## Fast movers

`Display::trail` tells the phosphor how far an outline dot moved since the
previous frame. It adds glow (never flash) at intermediate positions at most
6 pixels apart, so that a fast ship leaves a ribbon instead of separate bars.
