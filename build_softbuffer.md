# Cross-compilation — `spacewar_softbuffer`

Build the softbuffer + winit backend for Linux, Windows, and macOS
from a Linux host.

## Prerequisites

### All targets

```bash
# Rust toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Linux (`x86_64-unknown-linux-gnu`)

```bash
# X11/Wayland dev headers (pick your display server)
sudo apt install libxkbcommon-dev libwayland-dev          # Wayland
sudo apt install libxkbcommon-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev  # X11
```

No cross-compilation needed — this is the native target.

### Windows (`x86_64-pc-windows-gnu`)

```bash
sudo apt install gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
```

### macOS — Apple Silicon (`aarch64-apple-darwin`)

Requires [osxcross](https://github.com/tpoechtrager/osxcross) with
a macOS SDK (≥ 12.0).

```bash
# 1. Build osxcross (one-time setup)
git clone https://github.com/tpoechtrager/osxcross ../osxcross
cd ../osxcross
# Place a macOS SDK tarball in tarballs/ — see osxcross README
./build.sh
cd -

# 2. Add the Rust target
rustup target add aarch64-apple-darwin

# 3. The build script auto-detects osxcross in ../osxcross/
#    Or set OSXCROSS_BIN manually:
export OSXCROSS_BIN=/path/to/osxcross/target/bin
```

### macOS — Intel (`x86_64-apple-darwin`)

Same osxcross setup as above, plus:

```bash
rustup target add x86_64-apple-darwin
```

## Build

```bash
chmod +x build_softbuffer.sh

./build_softbuffer.sh                    # all targets
./build_softbuffer.sh linux              # Linux only
./build_softbuffer.sh windows            # Windows only
./build_softbuffer.sh mac-arm            # macOS Apple Silicon
./build_softbuffer.sh mac-intel          # macOS Intel
./build_softbuffer.sh mac                # both macOS targets
./build_softbuffer.sh linux windows      # multiple targets
```

Binaries are placed in `dist/`:

```
dist/
├── spacewar-x86_64-unknown-linux-gnu
├── spacewar-x86_64-pc-windows-gnu.exe
├── spacewar-aarch64-apple-darwin
└── spacewar-x86_64-apple-darwin
```

## Notes

- **UPX** compression is applied automatically on Linux and Windows
  binaries if `upx` is installed. macOS binaries are skipped (UPX
  breaks code signing).
- The script auto-detects osxcross at `../osxcross/target/bin`,
  `~/osxcross/target/bin`, or `/opt/osxcross/target/bin`. Override
  with `OSXCROSS_BIN`.
- The script appends to `.cargo/config.toml` if needed — it never
  overwrites existing target entries.

## Building on macOS directly

If you have a Mac, no cross-compilation is needed:

```bash
cargo run --release -p spacewar_softbuffer
# or install:
cargo install --path spacewar_softbuffer
```
