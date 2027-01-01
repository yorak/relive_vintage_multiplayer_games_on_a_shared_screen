# Cross-compilation — `spacewar_minifb`

Build the minifb backend for Linux and Windows from a Linux host.

**macOS is not supported** by minifb — use
[`build_softbuffer.sh`](build_softbuffer.md) instead.

## Prerequisites

### Linux (`x86_64-unknown-linux-gnu`)

```bash
# X11/Wayland dev headers
sudo apt install libxkbcommon-dev libwayland-dev          # Wayland
sudo apt install libxkbcommon-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev  # X11
```

No cross-compilation needed — this is the native target.

### Windows (`x86_64-pc-windows-gnu`)

```bash
sudo apt install gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
```

### Optional: UPX (binary compression)

```bash
sudo apt install upx
```

## Build

```bash
chmod +x build_minifb.sh

./build_minifb.sh              # linux + windows
./build_minifb.sh linux        # Linux only
./build_minifb.sh windows      # Windows only
```

Binaries are placed in `dist/`:

```
dist/
├── spacewar-minifb-x86_64-unknown-linux-gnu
└── spacewar-minifb-x86_64-pc-windows-gnu.exe
```

## Differences from softbuffer

| | minifb | softbuffer |
|---|---|---|
| Linux | ✓ | ✓ |
| Windows | ✓ | ✓ |
| macOS | ✗ | ✓ |
| Window style | borderless fullscreen | windowed |
| Dependencies | libxkbcommon + minifb | winit + softbuffer |
