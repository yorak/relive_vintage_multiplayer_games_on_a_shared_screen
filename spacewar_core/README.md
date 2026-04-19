# `spacewar_core`

Pure game logic for Spacewar! 4.8 (24 July 1963, MIT), faithfully
ported to Rust `#![no_std]`, no `alloc`, no external dependency,
integer arithmetic only.

This document explains **why** the code is written the way it is:
the constraints of the original PDP-1, the constants extracted from
the assembler source, and the choices made (or forced) during the
port.

> PDP-1 sources: `spacewar4.8pt1.txt` and `spacewar4.8pt2.txt`
> (bitsavers). Historic authors: Steve Russell, Martin Graetz,
> Wayne Wiitanen, Pete Samson, Dan Edwards, Alan Kotok, Bob Saunders,
> Steve Piner, "dfw", Monty Preonas — MIT, 1961–1963.

---

## The PDP-1, and why it shapes everything

Several "odd" game behaviours are not game-design choices: they are
direct consequences of the machine.

The PDP-1 has **18-bit words**, signed in one's complement (not
two's). No FPU: all trigonometry, multiplication, division and
square root are done in integer with an implicit binary point.
Constants in the source are **octal** (`41` means 33 decimal,
`100` means 64).

Coordinates are 18-bit words: overflow produces a **free toroidal
wrap** — a ship exiting on the right reappears on the left. This
behaviour is mandatory.

> The Type 30 CRT, P7 phosphor and their visual simulation are
> documented in `spacewar_phosphor/README.md`.

---

## Architecture: core / phosphor / backend

The core knows nothing about windows, framebuffers or keyboards. It
exposes three traits that backends implement:

- **`Display`** — receives points via `plot(x, y, intensity)`.
- **`Input`** — provides a 4-bit control word per player, plus sense
  switches.
- **`Clock`** — paces the main loop.

> The `Display` implementation by `spacewar_phosphor` (P7 fade,
> 9×9 bloom, toroidal mapping) is documented in
> `spacewar_phosphor/README.md`.

---

## Frame cadence: 26 Hz, not 60 Hz

The PDP-1 main loop sets `setup .mtc, 5000` then busy-waits
(`count .mtc, .`). With `isp` = 10 µs and `jmp` = 5 µs, each
iteration costs 15 µs; 5000₈ = 2560 decimal; hence a frame of
`2560 × 15 = 38 400 µs ≈ 26 Hz`.

**All temporal constants** (torpedo lifetime, reload, hyperspace
cooldown…) are calibrated for this cadence. Targeting 60 Hz would
break the gameplay balance.

---

## Types and coordinate system

### `Fp` — Q16.16 fixed-point

```rust
pub type Fp = i32;
pub const FP_ONE: Fp = 1 << 16;   // = 65536
```

`FP_ONE` represents **half the screen**, not the whole screen. The
play area goes from `-FP_ONE` to `+FP_ONE`, i.e. `2 × FP_ONE`
total width. All "relative to the screen" scales should be read as
"relative to the half-screen".

Toroidal wrap is done explicitly by `wrap_fp()`: an AND on
`FP_WIDTH - 1` (since `FP_WIDTH = 2^17`), compiled to a single
machine instruction.

### `Angle` — binary u16

```rust
pub type Angle = u16;   // 0 = 0 rad, 65536 ≡ 0
```

PDP-1 convention: at θ = 0, the nose points **+y (up)**. The nose
direction is `(-sin(θ), cos(θ))`, not `(cos(θ), sin(θ))`. This is
a consequence of the rotation matrix applied to outlines in the
source. The `u16` wraparound provides modular arithmetic for free.

### Trigonometry (`trig.rs`)

1024-entry sine table in Q1.15 (`i16`), generated as `const`. No
`libm`, no `f64` at runtime. Functions `sin_q15` and `cos_q15` take
an `Angle` and return an `i16` in `[-32767, +32767]`.

---

## Entities — the `mtb` table

The PDP-1 engine stores up to **30 objects** in a single table
called `mtb` (`nob = 30`). Each slot holds a function pointer to
its computation routine — polymorphism by pointer.

In Rust `no_std`, no `Box<dyn ...>`. An `enum Entity` with 5
variants replaces the mechanism:

| Variant              | Role |
|----------------------|------|
| `None`               | Free slot, ignored by the engine. |
| `Ship`               | Active ship (position, velocity, angle, fuel, torpedoes, hyperspace state…). |
| `Torpedo`            | In-flight torpedo (position, velocity, lifetime, owner). |
| `HyperspaceHidden`   | Phase 1: invisible, non-colliding ship. |
| `HyperspaceReentry`  | Phase 2: success/failure test. |
| `Explosion`          | Drifting particle cloud. |

---

## Physics

### Integration

Explicit Euler, one step per frame. No Verlet, no RK4. The
instability near the star is **intentional** — it is part of the
gameplay.

### Rotation

`omega -= maa` (left) or `omega += maa` (right), then
`angle += omega`. The angular acceleration `maa` is **32** in 4.8
(it was 8 in 3.1 — rotation is 4× faster).

Sense switch SW1 (F1) forces `omega = 0` every frame: instant
rotation without inertia, "beginner mode".

### Thrust

Fuel is consumed **only** during thrust (not for rotation or
torpedoes). The flame is drawn behind the ship during acceleration.

### Gravity

The central star exerts an attraction proportional to **1/r³** (not
1/r²). The PDP-1 code computes `r² = x² + y²`, then `r = √r²`,
then divides the components by `r × r²`, yielding an acceleration
in `1/r³`.

Bit-exact reproduction of the PDP-1 pipeline (`varsft`/`undosft` —
adaptive shift normalisation) would have required porting 40 lines
of specialised assembler. Instead, an empirical **`>> 10`** was
calibrated to reproduce the same orbits — both sources operate in
`O(1/r³)`, only the prefactor differs.

Sense switch SW6 (F6) disables gravity and hides the star. SW2 (F2)
reduces gravity by a factor of 4.

### Torpedoes and "space warpage"

Torpedoes are launched from the ship's nose with the ship's velocity
plus a component in the nose direction. Lifetime: 96 frames (~3.7 s).
Reload: 16 frames between shots. Maximum: 32 per player.

Torpedoes are **not** subject to the same gravity as ships. Instead,
they experience a **rotation field** around the origin (the "torpedo
space warpage") producing clockwise orbital motion with a ~15 s
period.

By default in the PDP-1 source, warpage was effectively disabled.
Our implementation enables it by default via sense switch SW7 (F7
to disable).

Firing is detected by **rising edge** (edge detect) unless sense
switch SW3 (F3) is active (hold-to-fire continuous mode).

---

## Collisions

### Ship vs ship / torpedo

Detection uses **octagonal distance** (Chebyshev + Manhattan), not
Euclidean — it is faster and matches the PDP-1 implementation:

```
dx = |x1 - x2|
dy = |y1 - y2|
collision ⟺ dx < me1 AND dy < me1 AND (dx + dy) < me1 + me2
```

With `me1 = 6000₈ = 3072` and `me2 = 3000₈ = 1536`. The engine
tests all N(N-1)/2 pairs each frame (N ≤ 30 — no spatial
optimisation needed).

Same-player torpedoes can collide with each other. A torpedo can
destroy the ship that fired it.

### Ship vs star (immersion)

The star capture radius is **2048 / 131072 = 1.56 % of the
half-screen** — about 7 pixels on a 960-pixel display.

Sense switch SW5 (F5) changes the behaviour: instead of dying, the
ship is **teleported** to an extreme position with zero velocity.

### Explosions

The explosion replaces the entity with a cloud of 7–8 randomly
scattered points that drift with the inherited velocity. Dispersion
decreases with age. Duration: 10–20 frames depending on context
(torpedo puff = 4, ship = 16–20).

---

## Hyperspace

First appearance of hyperspace in a video game — concept invented
for Spacewar!.

### Trigger

Simultaneous left + right press (edge detect). Conditions: jumps
remaining (`mhs = 8` max per match), cooldown elapsed
(`hd3 = 128` frames).

### Phase 1 — Disappearance (`hd1 = 32` frames)

The ship becomes invisible and non-colliding. Its position, velocity
and angle are **immediately** randomised around the entry position.

### Phase 2 — Reappearance and test (`hd2 = 64` frames)

Uncertainty increases by `hur = 40000₈ = 16384` per jump. The
disintegration test: a forced-high-bit random value is added to the
cumulative uncertainty; if it overflows to negative → explosion.

In practice: the 1st jump has ~0 % failure, the 2nd ~12.5 %, the
3rd ~25 %, and so on until near-certain by the 8th.

### Phase 3 — Cooldown (`hd3 = 128` frames ≈ 4.9 s)

Hyperspace is inactive during this time even if pressed.

---

## Rendering

### Outline compiler (`outline.rs`)

On the PDP-1, each ship has an "outline" encoded as 3-bit
instructions packed 6 per 18-bit word. In Rust, opcodes are decoded
once at startup into a vertex array, then walked each frame with a
rotation matrix. The raw data `OT1` (Needle) and `OT2` (Wedge) are
the original PDP-1 words encoded as constants.

### Central star

The `starp` macro in the source draws radial lines without resetting
between iterations, plus a mirror block for the other half — creating
the characteristic **flickering cross** effect.

### Starfield — Expensive Planetarium

The 469 stars from Pete Samson's catalogue (`stars.rs`) are the
bit-exact data from the PDP-1 source (lines 1577–2056 pt1). The
background scrolls slowly. Four scintillation phases: only one
quarter of the catalogue is redrawn each frame.

### Engine flame

Like the star, the flame macro accumulates without reset: each dot
is at `N × (step_x, step_y)` from the ship's tail — a **straight
line** of 0 to 15 points pointing away from the nose.

---

## Sense switches

| Bit | Flag               | F-key | Effect |
|-----|--------------------|-------|--------|
| 0   | `SW1_NO_INERTIA`   | F1    | Instant rotation, no angular inertia. |
| 1   | `SW2_LIGHT_STAR`   | F2    | Gravity ÷ 4 ("light" star). |
| 2   | `SW3_AUTO_FIRE`    | F3    | Continuous fire, no edge detect. |
| 3   | `SW4_NO_STARFIELD` | F4    | Hides the scrolling starfield. |
| 4   | `SW5_STAR_WARP`    | F5    | Star collision → teleport (not death). |
| 5   | `SW6_NO_GRAVITY`   | F6    | No gravity **and** no central star. |
| 6   | `SW7_NO_TORP_WARP` | F7    | Disables torpedo warpage (default: active). |

SW7 did not exist in the original source — it was added to expose
the torpedo warpage feature via the interface.

---

## RNG (`rng.rs`)

18-bit state, sequence `rar 1s ; xor ; add ; dac`:

```rust
const RNG_XOR: u32 = 0o355670;   // 4.8 — differs from 3.1 (0o355760)
const RNG_ADD: u32 = 0o355670;   // same value as XOR in 4.8
```

Initial state 0. The sequence produces a cycle of ~260 000 values
before looping. The first hyperspace jump fails in ~12.5 % of cases
(verified by unit test over the first 10 000 values).

---

## Game loop (`Game::tick`)

Each frame, in order:

1. `begin_frame()` — signal to Display.
2. Update each active entity (ship, torpedo, hyperspace, explosion).
3. O(N²/2) collision check on all pairs.
4. Emit background (scrolling stars + central star).
5. Check game-over and schedule restart.
6. `end_frame()`.

No respawn during a match: a destroyed ship stays destroyed until
both players are dead or out of torpedoes. Automatic restart occurs
after a delay of 64 frames (~2.5 s).

---

## Modules

| File        | Role |
|-------------|------|
| `types.rs`  | Fundamental types (`Fp`, `Angle`, `Entity`, `Controls`, `ShapeId`, `Tint`, `wrap_fp`). |
| `trig.rs`   | 1024 × `i16` Q1.15 sine table, `sin_q15`, `cos_q15`. |
| `math.rs`   | Q16.16 multiplication (`fp_mul`), integer square root (Newton-Raphson). |
| `rng.rs`    | PDP-1 18-bit RNG (4.8 constants). |
| `outline.rs`| Outline decoder: PDP-1 opcodes → `[Step; N]`, `OT1`/`OT2` data. |
| `stars.rs`  | Expensive Planetarium catalogue: 469 stars, coordinates and magnitudes. |
| `traits.rs` | `Display`, `Input`, `Clock` traits — backend contract. |
| `game.rs`   | Main state machine, physics, collisions, rendering. |

---

## Reference constants

All values in decimal. PDP-1 octal given for traceability.

| Symbol  | Octal   | Decimal | Rust              | Meaning |
|---------|---------|--------:|-------------------|---------|
| `maa`   | `40`    |      32 | `ANGULAR_ACCEL`   | Angular acceleration / frame |
| `foo`   | `-20000`|    8192 | `FUEL_INITIAL`    | Initial fuel |
| `tno`   | `41`    |      32 | `TORPEDOES_PER_SHIP` | Max torpedoes / player |
| `rlt`   | `20`    |      16 | `TORP_RELOAD`     | Frames between shots |
| `tlf`   | `140`   |      96 | `TORP_LIFE`       | Torpedo lifetime (frames) |
| `sac`   | `sar 4s`|    >> 4 | `THRUST_SHIFT`    | Thrust divisor |
| `me1`   | `6000`  |    3072 | `HIT_MAJOR`       | Collision radius (Chebyshev) |
| `me2`   | `3000`  |    1536 | (me1 + me2 = 4608)| Manhattan threshold |
| `str`   | `100`   |      64 | `STAR_CAPTURE_R2` | Star capture r² |
| `mhs`   | `10`    |       8 | `HYPERSPACE_MAX`  | Max jumps / match |
| `hd1`   | `40`    |      32 | `HYPER_HIDDEN_FRAMES` | Hidden phase frames |
| `hd2`   | `100`   |      64 | `HYPER_REENTRY_FRAMES` | Reentry phase frames |
| `hd3`   | `200`   |     128 | `HYPER_COOLDOWN_FRAMES` | Cooldown frames |
| `hur`   | `40000` |   16384 | `HYPER_UNCERT_INC` | Uncertainty increment / jump |
| RNG XOR | `355670`|  122296 | `RNG_XOR`         | RNG XOR constant (4.8) |
| RNG ADD | `355670`|  122296 | `RNG_ADD`         | RNG ADD constant (4.8) |

### Real-time durations at 26 Hz

| Constant         | Frames | Duration |
|------------------|-------:|---------:|
| Frame            |      1 |  38.4 ms |
| Reload (`rlt`)   |     16 |   615 ms |
| Torpedo life     |     96 |   3.69 s |
| Hyper hidden     |     32 |   1.23 s |
| Hyper reentry    |     64 |   2.46 s |
| Hyper cooldown   |    128 |   4.92 s |
| Restart delay    |     64 |   2.46 s |

---

## Bit-exact vs. empirical values

### Bit-exact (verbatim from the 4.8 source)

469 stars from the Expensive Planetarium catalogue. Outlines OT1 and
OT2 (compressed 6-bit opcodes). RNG 4.8 (`rar 1s ; xor 355670 ;
add 355670`). All temporal constants. `maa`, `sac`, `me1`, `me2`,
`tno`, `mhs`, `hur`.

### Equivalent-faithful (ratio preserved in Q16.16)

Ship size, torpedo speed, star capture radius, torpedo warpage,
F2 light star — all preserve the original ratios in the Q16.16
representation.

### Empirical (calibrated for historical feel)

Gravity (`>> 10` instead of the `sar 6s` / `varsft` pipeline — same
1/r³ profile, adjusted prefactor). Starfield scroll speed (1 unit /
3 frames instead of 1 / 32 — adjusted for visibility on modern
displays). Phosphor effects (bloom, fade) are documented in
`spacewar_phosphor/README.md`.

Empirical deviations are documented in the code with their
justification.

---

## Tests

```bash
cargo test -p spacewar_core
```

Sine table at cardinal angles. RNG determinism and 12.5 % first-jump
hyperspace failure probability. Q16.16 multiplication/division.
Outline decoding and mirror symmetry. FIFO aging. Edge-detected fire
vs. auto-fire. Hyperspace trigger.

---

## License

CC0 1.0 Universal (public domain). The original 1962–63 authors
placed their work in the public domain — this port honours that
tradition.
