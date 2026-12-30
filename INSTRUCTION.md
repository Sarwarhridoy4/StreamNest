# Instructions — StreamNest (Rust)

Build, install, usage and security notes for StreamNest 3.x, the Rust/egui rewrite.

---

## 1. Development environment

### Prerequisites

- Rust toolchain 1.76 or newer (`rustup default stable`)
- `yt-dlp` available on `PATH`
- `ffmpeg` available on `PATH` (needed for merging, MP3 extraction and embedding)

Install the toolchain if required:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustc --version
```

Linux desktop headers (Debian/Ubuntu):

```bash
sudo apt update
sudo apt install build-essential pkg-config libx11-dev libxi-dev libxcursor-dev \
                 libxrandr-dev libxinerama-dev libgl1-mesa-dev libwayland-dev \
                 libxkbcommon-dev libssl-dev
```

### Step 1 — clone

```bash
git clone git@github.com:Sarwarhridoy4/StreamNest.git
cd StreamNest
```

### Step 2 — build

```bash
cargo build            # debug
cargo run              # run
cargo run --release    # optimised run
```

### Step 3 — verify quality gates

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

---

## 2. Run the application

```bash
cargo run --release
# or the built binary
./target/release/streamnest
```

Startup shows a splash screen, then the Welcome screen. Press **Open StreamNest** to enter the tabbed UI.

---

## 3. Usage

### Single download

1. Paste a supported URL (`http://` or `https://`).
2. Press **Load Formats**.
3. Choose video (MP4) or audio (MP3) and a quality.
4. Pick a save folder (defaults to `~/Downloads`).
5. Press **Download**. Cancel any time.

### Playlist download

1. Open the **Playlist** tab.
2. Paste the playlist URL; optionally set a range (`1-5`, `1,3,7-10`).
3. Press **Load Playlist**.
4. Tick the items to download (or **Select all**).
5. Choose quality/folder and press **Download Selected**.

Items run sequentially; queued jobs are shown as `(n queued)`.

### Settings and history

- **Settings** holds every advanced yt-dlp flag. Changes persist automatically (debounced, encrypted).
- **History** lists completed downloads; select a row for full details, **Erase History** clears it.

### Theme

The header button cycles **System → Dark → Light**. `System` uses the theme detected at launch.

---

## 4. FFmpeg

### Automatic install

1. Press **Install FFmpeg** (welcome screen or FFmpeg panel).
2. Review the command preview and confirm.
3. Enter your administrator password when prompted (`sudo -S`).
4. Watch the **FFmpeg install log**; the app re-detects FFmpeg when the commands finish.

### Manual install

- Linux: `sudo apt install ffmpeg` (or `dnf`, `pacman`, `zypper`)
- macOS: `brew install ffmpeg`
- Windows: `winget install Gyan.FFmpeg`

Verify with `ffmpeg -version`.

---

## 5. Packaging

```bash
./scripts/build_linux_packages.sh                # version comes from Cargo.toml
./scripts/build_linux_packages.sh 3.0.0 amd64    # explicit version + arch
```

Outputs to `dist/`:

- `streamnest` — stripped release binary
- `streamnest.desktop` — desktop entry
- `streamnest-<version>-x86_64.tar.gz` — distributable archive

Cross-platform release builds:

```bash
cargo build --release --target x86_64-pc-windows-msvc
cargo build --release --target aarch64-apple-darwin
```

---

## 6. Data locations

| Data | Path |
| --- | --- |
| Encrypted history | `$XDG_STATE_HOME/streamnest/download_history.enc` (default `~/.local/state/streamnest/`) |
| History key | `$XDG_STATE_HOME/streamnest/.history.key` (mode `0o600`) |
| Encrypted settings | `$XDG_STATE_HOME/streamnest/settings.enc` |
| Settings key | `$XDG_STATE_HOME/streamnest/.settings.key` (mode `0o600`) |
| Fallback | `$TMPDIR/streamnest/` when the state directory is not writable |

Files are Fernet tokens, compatible with the Python implementation's format.

---

## 7. Security model

- **URL validation** — blocks non-HTTP(S) schemes, credentials in URLs, `localhost`, `.local` domains,
  private/loopback/link-local/multicast/reserved addresses, traversal fragments and 27 dangerous ports.
- **Path traversal protection** — save directories must resolve inside the home directory, `$TMPDIR`
  or `~/Downloads`; anything else falls back to `~/Downloads`.
- **Download size cap** — a job is cancelled when yt-dlp reports more than 5 GB.
- **Encrypted state** — Fernet-encrypted files, `0o600` keys, atomic temp-file + rename writes.
- **FFmpeg installs** — package manager allowlist, argv-only execution (no `shell=True` equivalent),
  password validation (max 256 chars, no control characters) and `sudo -S` stdin delivery.
- **Logs** never include the sudo password.

---

## 8. Troubleshooting

| Symptom | Fix |
| --- | --- |
| `yt-dlp was not found in PATH` | `pip install -U yt-dlp`, or set `STREAMNEST_YTDLP=/abs/path/to/yt-dlp` |
| MP3 or merged MP4 missing | Install FFmpeg, then press **Re-check FFmpeg** |
| `Open folder failed` on Linux | Requires `DISPLAY`/`WAYLAND_DISPLAY` and `xdg-open` or a known file manager |
| History or settings not loading | Check the state directory permissions; delete `*.enc` and the matching `.key` to reset |
| Wayland/GL errors at startup | Install `libwayland-dev`, `libxkbcommon-dev`, `libgl1-mesa-dev` |

---

## 9. Developer contacts

- **Author:** Sarwar Hossain
- **GitHub:** [Sarwarhridoy4](https://github.com/Sarwarhridoy4)
- **Website:** [streamnest-puce.vercel.app](https://streamnest-puce.vercel.app)
- **License:** MIT

**Disclaimer:** Use this software lawfully and in compliance with platform terms, copyright, and local regulations.
