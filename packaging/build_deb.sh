#!/usr/bin/env bash
# Builds a Debian package for the already-compiled release binary.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${1:-$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)}"
ARCH="${2:-amd64}"
PKG="streamnest"
PKGROOT="build/deb/${PKG}_${VERSION}_${ARCH}"

BIN="target/release/streamnest"
[ -x "$BIN" ] || { echo "missing $BIN - run 'cargo build --release' first" >&2; exit 1; }

command -v dpkg-deb >/dev/null || { echo "dpkg-deb is required to build a .deb" >&2; exit 1; }

rm -rf "$PKGROOT"
install -Dm755 "$BIN" "$PKGROOT/usr/bin/$PKG"
install -Dm644 packaging/streamnest.desktop "$PKGROOT/usr/share/applications/$PKG.desktop"
install -Dm644 assets/icon-512.png "$PKGROOT/usr/share/icons/hicolor/512x512/apps/$PKG.png"
install -Dm644 assets/icon-256.png "$PKGROOT/usr/share/icons/hicolor/256x256/apps/$PKG.png"

install -d "$PKGROOT/usr/share/doc/$PKG"
cat > "$PKGROOT/usr/share/doc/$PKG/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: StreamNest
Source: https://github.com/Sarwarhridoy4/StreamNest

Files: *
Copyright: 2025 Sarwar Hossain
License: MIT
EOF

INSTALLED_SIZE=$(du -sk "$PKGROOT" | cut -f1)

mkdir -p "$PKGROOT/DEBIAN"
cat > "$PKGROOT/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Section: video
Priority: optional
Architecture: $ARCH
Depends: libc6 (>= 2.31)
Recommends: yt-dlp, ffmpeg
Installed-Size: $INSTALLED_SIZE
Maintainer: Sarwar Hossain <sarwarhridoy4@users.noreply.github.com>
Homepage: https://github.com/Sarwarhridoy4/StreamNest
Description: Desktop downloader for video, audio and playlist items
 StreamNest drives the standalone yt-dlp and ffmpeg binaries, shows live
 progress, speed and ETA, queues downloads, extracts MP3 audio, keeps an
 encrypted download history and manages the FFmpeg installation flow.
EOF

mkdir -p dist
dpkg-deb --root-owner-group -Zxz --build "$PKGROOT" "dist/${PKG}_${VERSION}_${ARCH}.deb" >/dev/null
echo "built dist/${PKG}_${VERSION}_${ARCH}.deb"
