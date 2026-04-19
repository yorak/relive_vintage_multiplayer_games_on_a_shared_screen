#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────
# Build spacewar_minifb for multiple platforms.
#
# Usage:
#   ./build_minifb.sh              # all targets (linux + windows)
#   ./build_minifb.sh linux        # single target
#   ./build_minifb.sh windows      # single target
#
# Targets: linux, windows
# Note: macOS is NOT supported by minifb — use spacewar_softbuffer.
#
# Prerequisites: see build_minifb.md
# ─────────────────────────────────────────────────────────────────────
set -euo pipefail

PACKAGE="spacewar"
BIN_NAME="spacewar"
DIST="dist"

# ── Colours ──────────────────────────────────────────────────────────
RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'; NC='\033[0m'
info()  { echo -e "${GREEN}[+]${NC} $*"; }
warn()  { echo -e "${YELLOW}[!]${NC} $*"; }
error() { echo -e "${RED}[✗]${NC} $*" >&2; }

# ── Build function ───────────────────────────────────────────────────
build_target() {
    local target="$1"
    local suffix=""
    [ "$target" = "x86_64-pc-windows-gnu" ] && suffix=".exe"

    info "Building $PACKAGE for $target ..."
    cargo build --release -p "$PACKAGE" --target "$target"

    local src="target/$target/release/${BIN_NAME}${suffix}"
    local dst="$DIST/${BIN_NAME}-minifb-${target}${suffix}"
    cp "$src" "$dst"

    # Compress with UPX if available
    if command -v upx &>/dev/null; then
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

    if ! command -v x86_64-w64-mingw32-gcc &>/dev/null; then
        error "mingw not found. Install: sudo apt install gcc-mingw-w64-x86-64"
        return 1
    fi

    build_target "$target"
}

# ── Main ─────────────────────────────────────────────────────────────
mkdir -p "$DIST"

TARGETS=("${@:-linux windows}")

for t in "${TARGETS[@]}"; do
    case "$t" in
        linux)   build_linux ;;
        windows) build_windows ;;
        all)     build_linux; build_windows ;;
        mac*)    error "macOS is not supported by minifb. Use: ./build_softbuffer.sh $t"; exit 1 ;;
        *)       error "Unknown target: $t (valid: linux, windows, all)"; exit 1 ;;
    esac
done

echo ""
info "Done. Binaries in $DIST/"
ls -lh "$DIST/"
