#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────
# Build spacewar_softbuffer for multiple platforms.
#
# Usage:
#   ./build_softbuffer.sh              # all targets
#   ./build_softbuffer.sh linux        # single target
#   ./build_softbuffer.sh mac-arm mac-intel  # multiple targets
#
# Targets: linux, windows, mac-arm, mac-intel
#
# Prerequisites: see build_softbuffer.md
# ─────────────────────────────────────────────────────────────────────
set -euo pipefail

PACKAGE="spacewar_softbuffer"
BIN_NAME="spacewar"
DIST="dist"

# ── Colours ──────────────────────────────────────────────────────────
RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'; NC='\033[0m'
info()  { echo -e "${GREEN}[+]${NC} $*"; }
warn()  { echo -e "${YELLOW}[!]${NC} $*"; }
error() { echo -e "${RED}[✗]${NC} $*" >&2; }

# ── osxcross auto-detect ─────────────────────────────────────────────
find_osxcross() {
    for d in ../osxcross/target/bin ../../osxcross/target/bin \
             "$HOME/osxcross/target/bin" /opt/osxcross/target/bin; do
        if [ -d "$d" ]; then
            echo "$d"
            return 0
        fi
    done
    return 1
}

setup_osxcross() {
    if [ -z "${OSXCROSS_BIN:-}" ]; then
        OSXCROSS_BIN=$(find_osxcross) || {
            error "osxcross not found. Set OSXCROSS_BIN or see build_softbuffer.md"
            return 1
        }
    fi
    export PATH="$OSXCROSS_BIN:$PATH"
    info "osxcross: $OSXCROSS_BIN"

    # Auto-detect toolchain prefix (e.g. aarch64-apple-darwin23)
    DARWIN_PREFIX=$(ls "$OSXCROSS_BIN" | grep -oP 'aarch64-apple-darwin\d+' | head -1) || true
    if [ -z "$DARWIN_PREFIX" ]; then
        DARWIN_PREFIX="aarch64-apple-darwin23"
        warn "Could not detect darwin prefix, defaulting to $DARWIN_PREFIX"
    fi
    DARWIN_VER="${DARWIN_PREFIX#aarch64-apple-darwin}"
    info "Darwin SDK version: $DARWIN_VER"
}

# ── Cargo config for cross-compilation ───────────────────────────────
ensure_cargo_config() {
    local target="$1" linker="$2"
    mkdir -p .cargo
    local cfg=".cargo/config.toml"
    if [ -f "$cfg" ] && grep -q "\[target\.$target\]" "$cfg" 2>/dev/null; then
        return 0  # already configured
    fi
    cat >> "$cfg" << TOML

[target.$target]
linker = "$linker"
TOML
    info "Added [$target] to $cfg"
}

# ── Build function ───────────────────────────────────────────────────
build_target() {
    local target="$1"
    local suffix=""
    [ "$target" = "x86_64-pc-windows-gnu" ] && suffix=".exe"

    info "Building $PACKAGE for $target ..."
    cargo build --release -p "$PACKAGE" --target "$target"

    local src="target/$target/release/${BIN_NAME}${suffix}"
    local dst="$DIST/${BIN_NAME}-${target}${suffix}"
    cp "$src" "$dst"

    # Compress with UPX if available (not for macOS — UPX breaks code signing)
    if command -v upx &>/dev/null && [[ "$target" != *apple* ]]; then
        upx -9 --best "$dst" 2>/dev/null && info "UPX compressed: $dst" || true
    fi

    local size=$(du -h "$dst" | cut -f1)
    info "→ $dst ($size)"
}

# ── Target builders ──────────────────────────────────────────────────
build_linux() {
    local target="x86_64-unknown-linux-gnu"
    rustup target add "$target" 2>/dev/null || true
    build_target "$target"
}

build_windows() {
    local target="x86_64-pc-windows-gnu"
    rustup target add "$target" 2>/dev/null || true

    # Check for mingw linker
    if ! command -v x86_64-w64-mingw32-gcc &>/dev/null; then
        error "mingw not found. Install: sudo apt install gcc-mingw-w64-x86-64"
        return 1
    fi

    build_target "$target"
}

build_mac_arm() {
    local target="aarch64-apple-darwin"
    rustup target add "$target" 2>/dev/null || true
    setup_osxcross
    ensure_cargo_config "$target" "${DARWIN_PREFIX}-clang"
    build_target "$target"
}

build_mac_intel() {
    local target="x86_64-apple-darwin"
    rustup target add "$target" 2>/dev/null || true
    setup_osxcross
    ensure_cargo_config "$target" "x86_64-apple-darwin${DARWIN_VER}-clang"
    build_target "$target"
}

# ── Main ─────────────────────────────────────────────────────────────
mkdir -p "$DIST"

TARGETS=("${@:-linux windows mac-arm mac-intel}")

for t in "${TARGETS[@]}"; do
    case "$t" in
        linux)     build_linux ;;
        windows)   build_windows ;;
        mac-arm)   build_mac_arm ;;
        mac-intel) build_mac_intel ;;
        mac)       build_mac_arm; build_mac_intel ;;
        all)       build_linux; build_windows; build_mac_arm; build_mac_intel ;;
        *)         error "Unknown target: $t (valid: linux, windows, mac-arm, mac-intel, mac, all)"; exit 1 ;;
    esac
done

echo ""
info "Done. Binaries in $DIST/"
ls -lh "$DIST/"
