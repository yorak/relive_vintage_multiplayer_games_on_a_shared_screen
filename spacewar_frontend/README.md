# `spacewar_frontend`

`no_std` + `alloc`. Shared game loop, HUD, title screen, and
game-over screen — generic over a `WindowBackend` trait that each
platform implements.

## Traits

### `WindowBackend`

Abstraction over the windowing system. Each platform crate
(`spacewar_minifb`, `spacewar_softbuffer`, …) implements this trait.
Methods cover framebuffer presentation, keyboard polling, sense
switches, frame timing.

## Two usage patterns

**Polling backends** (minifb — owns the main loop):

```rust
spacewar_frontend::run(&mut backend);  // blocks until quit
```

**Event-loop backends** (winit — the event loop drives):

```rust
let mut runner = GameRunner::new(960, 960);
// in about_to_wait():
if !runner.step(&mut backend) { el.exit(); }
```

## Game state machine

```text
TitleInit → Title → PlayInit → Playing → GameOverInit → GameOver
    ↑                   ↑                                  │
    └───────────────────┴──────────────────────────────────┘
```

The `GameRunner` drives the state machine one frame at a time via
`step()`. Display backend (phosphor or raw) is selected at compile
time by the `phosphor` feature flag.

## Features

| Feature    | Effect |
|------------|--------|
| `phosphor` | Use `spacewar_phosphor` (CRT bloom + P7 fade) |
| `stars`    | Enable the 469-star background |
| `music`    | Enable Bach fugue + sound effects via `spacewar_music` |

Without `phosphor`, `spacewar_raw` is used automatically.

## License

CC0 1.0 Universal (public domain).
