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
   (no_std)                         (fade + bloom)                   (minifb)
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

The P7 phosphor has a persistence of 0.2 to 0.5 seconds. This is
what produces the trails behind ships and the flickering halo of the
central star. Without it, the essential visual feel of the game is
lost.

---

## P7 phosphor simulation

P7 is a **two-component** phosphor: a fast blue emitter and a slow
yellow-green one. A freshly lit point flashes blue-white, then
collapses to an amber core before extinction — exactly as seen in
photographs of the original hardware.

### Differential fade

Each call to `fade()` (once per frame) applies a multiplicative
decay per channel:

| Channel | Factor | Approx. half-life |
|---------|--------|-------------------|
| R / G   | ×31/32 | ~800 ms (slow, yellow-green) |
| B       | ×13/16 | ~100 ms (fast, blue) |

These values are not specified in the PDP-1 source — they were
calibrated empirically to reproduce the historical visual feel.

### 9 × 9 bloom

Each `plot()` call deposits a **bloom** of 81 pixels (1 centre +
80 halo) around the point. The halo is spread across 4 Chebyshev
rings with decreasing intensity:

```
Ring 1 → b      (8 pixels)
Ring 2 → 3b/4   (16 pixels)
Ring 3 → b/2    (24 pixels)
Ring 4 → b/4    (32 pixels)
```

### Colours (Tint)

The `Display` trait exposes `set_tint()`, used by the core to
distinguish the two players:

| Tint    | Centre                      | Halo                    | Decay        |
|---------|-----------------------------|-------------------------|--------------|
| Default | blue-white `(180, 210, 255)`| pure blue, 4 rings      | → amber (P7) |
| Pink    | magenta `(255, 80, 220)`    | purple `(100, 0, B)`    | → warm pink  |

---

## Performance — sparse active pixel list

A 960 × 960 buffer holds 921 600 pixels, but in a typical Spacewar
frame only ~80 000 are non-black. Scanning the entire buffer would
waste memory bandwidth on ~840 000 zero-reads.

The phosphor maintains a **sparse list** (`Vec<u32>`) of indices of
currently lit pixels. A pixel is added when it transitions from
black to lit (in `blit` / `blit_blue_only`), and removed when
`fade()` decays it back to zero. Result: `fade()` visits only the
pixels that need work — typically **×10** fewer than a full scan.
The list self-compacts every frame.

### Initial capacity

`Phosphor::with_active_hint(w, h, max_plots)` lets the backend
pre-allocate the list based on the maximum number of `plot()` calls
per frame (derived from game constants: ship vertices, starfield
size, torpedo slots…). The formula uses
`max_plots × BLOOM_AREA × 5/4` — the ×5/4 factor absorbs the
trail left by moving objects across a few persistence frames.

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
`alloc` for `Vec` allocations; fade and bloom are pure integer
arithmetic.

---

## Exported constants

| Constant            | Value | Meaning |
|---------------------|------:|---------|
| `BLOOM_AREA`        |    81 | Pixels per `plot()` (1 centre + 80 halo) |
| `RG_PERSIST_FRAMES` |    76 | Frames for an R=180 pixel to reach zero (×31/32) |

---

## Tests

```bash
cargo test -p spacewar_phosphor
```

Fade brings a white pixel to black. Active list compacts after
extinction. `blit` / `blit_blue_only` track pixels correctly. Bloom
covers at least half the 9 × 9. Full fade cycle empties the active
list. `blit_blue_only` preserves R/G and uses max for B.

---

## License

CC0 1.0 Universal (public domain).
