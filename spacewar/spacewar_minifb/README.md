# `spacewar_minifb`

Desktop backend using [minifb](https://crates.io/crates/minifb).
Produces the `spacewar` binary.

## Platforms

Linux and Windows. minifb does not compile reliably on macOS — use
[`spacewar_softbuffer`](../spacewar_softbuffer/README.md) instead.

## Usage

```bash
cargo run --release                        # all features
cargo run --release --no-default-features  # raw display, no music
```

## What this crate does

~140 lines. Implements `WindowBackend` for minifb:

- Opens a borderless fullscreen window (960×960, aspect-ratio stretch)
- Maps keyboard to `Controls` (X/C/V/B for P1, J/L/I/K + arrows for P2)
- Toggles sense switches on F1–F7 edges
- Paces the game at 26 Hz via `std::thread::sleep`
- Calls `spacewar_frontend::run()` which handles everything else

## License

CC0 1.0 Universal (public domain).
