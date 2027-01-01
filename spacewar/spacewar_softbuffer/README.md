# `spacewar_softbuffer`

Desktop backend using [softbuffer](https://crates.io/crates/softbuffer)
and [winit](https://crates.io/crates/winit). Produces the `spacewar`
binary — same name as the minifb backend, so users get the same
command regardless of which backend they install.

## Platforms

Linux, Windows, and **macOS**. This is the recommended backend when
minifb does not compile (notably on macOS).

## Usage

```bash
cargo run --release -p spacewar_softbuffer                        # all features
cargo run --release -p spacewar_softbuffer --no-default-features  # raw, no music

# Install (produces the `spacewar` binary)
cargo install --git https://codeberg.org/sbechet/spacewar spacewar_softbuffer
spacewar
```

## Architecture

~160 lines. Implements `WindowBackend` for winit + softbuffer:

- Opens a 960×960 window via winit
- Keyboard state tracked via a `HashSet<KeyCode>`, updated from
  winit `KeyboardInput` events
- Framebuffer blitted through a softbuffer `Surface`
- Game driven by `GameRunner::step()` from the winit
  `about_to_wait()` callback — no blocking loop

## Differences from minifb backend

| Aspect        | minifb              | softbuffer + winit     |
|---------------|---------------------|------------------------|
| macOS support | no                  | **yes**                |
| Event model   | polling (`run()`)   | event loop (`step()`)  |
| Window        | borderless          | windowed               |
| Binary name   | `spacewar`          | `spacewar`             |

## License

CC0 1.0 Universal (public domain).
