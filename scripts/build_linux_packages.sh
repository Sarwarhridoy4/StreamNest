#!/usr/bin/env bash
# Build the StreamNest release binary and package it for Linux desktops.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

VERSION="${1:-$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)}"
ARCH="${2:-$(uname -m)}"
DIST_DIR="$REPO_ROOT/dist"
PKG_NAME="streamnest-${VERSION}-${ARCH}"

echo "==> Building StreamNest ${VERSION} (${ARCH})"
cargo build --release

echo "==> Staging ${DIST_DIR}"
rm -rf "$DIST_DIR/${PKG_NAME}"
mkdir -p "$DIST_DIR/${PKG_NAME}"

install -Dm755 target/release/streamnest "$DIST_DIR/${PKG_NAME}/streamnest"

mkdir -p "$DIST_DIR/${PKG_NAME}/share/applications" \
         "$DIST_DIR/${PKG_NAME}/share/icons/hicolor/512x512/apps"

install -Dm644 assets/icon-512.png \
    "$DIST_DIR/${PKG_NAME}/share/icons/hicolor/512x512/apps/streamnest.png"
install -Dm644 assets/icon-256.png \
    "$DIST_DIR/${PKG_NAME}/share/icons/hicolor/256x256/apps/streamnest.png"

cat > "$DIST_DIR/${PKG_NAME}/share/applications/streamnest.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=StreamNest
Comment=Media downloader powered by yt-dlp
Exec=streamnest
Icon=streamnest
Terminal=false
Categories=AudioVideo;Network;
Keywords=download;video;audio;playlist;yt-dlp;
DESKTOP

cat > "$DIST_DIR/${PKG_NAME}/README.txt" <<'NOTES'
StreamNest — media downloader (Rust + egui + yt-dlp)

Runtime requirements:
  * yt-dlp  (standalone binary: https://github.com/yt-dlp/yt-dlp/releases — or use
             Settings -> Install / update yt-dlp inside the app)
  * ffmpeg  (required for merging, MP3 extraction and embedding)

Install:
  sudo install -Dm755 streamnest /usr/local/bin/streamnest
  sudo install -Dm644 share/applications/streamnest.desktop /usr/share/applications/streamnest.desktop
  sudo install -Dm644 share/icons/hicolor/512x512/apps/streamnest.png \
       /usr/share/icons/hicolor/512x512/apps/streamnest.png

Run: streamnest
NOTES

# Convenience copies at dist root
cp "target/release/streamnest" "$DIST_DIR/streamnest"
cp "$DIST_DIR/${PKG_NAME}/share/applications/streamnest.desktop" "$DIST_DIR/streamnest.desktop"

echo "==> Creating tarball"
tar -C "$DIST_DIR" -czf "$DIST_DIR/${PKG_NAME}.tar.gz" "${PKG_NAME}"

echo "==> Done"
ls -lh "$DIST_DIR" | sed 's/^/    /'
echo "Artifacts: dist/streamnest, dist/streamnest.desktop, dist/${PKG_NAME}.tar.gz"
