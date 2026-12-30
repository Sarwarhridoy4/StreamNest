#!/usr/bin/env bash
# Builds a single-file portable AppImage for the already-compiled release binary.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${1:-$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)}"
ARCH="${2:-$(uname -m)}"
BUILD_DIR="$ROOT/build/appimage"
APPDIR="$BUILD_DIR/AppDir"

BIN="target/release/streamnest"
[ -x "$BIN" ] || { echo "missing $BIN - run 'cargo build --release' first" >&2; exit 1; }

rm -rf "$BUILD_DIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/512x512/apps"

install -Dm755 "$BIN" "$APPDIR/usr/bin/streamnest"
install -Dm644 assets/icon-512.png "$APPDIR/streamnest.png"
install -Dm644 assets/icon-512.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/streamnest.png"

install -Dm644 packaging/streamnest.desktop "$APPDIR/streamnest.desktop"
install -Dm644 packaging/streamnest.desktop "$APPDIR/usr/share/applications/streamnest.desktop"

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/streamnest" "$@"
APPRUN
chmod +x "$APPDIR/AppRun" "$APPDIR/streamnest.desktop"

TOOL="$BUILD_DIR/appimagetool"
if [ ! -x "$TOOL" ]; then
    curl -fsSL -o "$TOOL" \
        https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-x86_64.AppImage
    chmod +x "$TOOL"
fi

OUT="dist/streamnest-${VERSION}-${ARCH}.AppImage"
mkdir -p dist
ARCH="$ARCH" "$TOOL" --appimage-extract-and-run "$APPDIR" "$OUT"

echo "built $OUT"
