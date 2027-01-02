# StreamNest

**A cross-platform desktop media downloader built in Rust with egui and yt-dlp.**

StreamNest downloads video, audio and playlist items from any site yt-dlp supports, with quality selection,
live progress/speed/ETA, an encrypted download history, and a System/Dark/Light theme.

- **Language:** Rust 2021 (MSRV 1.88)
- **GUI:** [egui](https://github.com/emilk/egui) / [eframe](https://github.com/emilk/egui/tree/master/crates/eframe)
- **Engine:** `yt-dlp` CLI + `ffmpeg` (no Python at runtime)
- **Author:** Sarwar Hossain ([Sarwarhridoy4](https://github.com/Sarwarhridoy4))
- **Version:** 3.7.0
- **Windows:** pure GUI (no console), embedded taskbar icon, self-healing format extraction

> **100% Rust.** StreamNest is a single native binary: no Python interpreter, no interpreter packages and
> no Python code in the repository. Everything it needs at runtime is the standalone `yt-dlp` executable
> (which ships as a self-contained binary) and `ffmpeg`.

---

## Features

| Area | What it does |
| --- | --- |
| Single downloads | Video (MP4) or audio (MP3, 192 kbps) with quality selection (`Best`, `Worst`, `144p`…`2160p`) |
| Playlist downloads | Range expressions (`1-5`, `1,3,7-10`), per-item checkboxes, select-all/clear, sequential queue |
| Live progress | Percentage, speed, ETA, current filename, post-processing status |
| FFmpeg | Detection with version parsing, platform-specific install hints, guided auto-install (apt/dnf/yum/pacman/zypper/brew/winget) |
| History | Fernet-encrypted local history (50 entries) with details dialog and erase confirmation |
| Settings | Encrypted persistence of all engine options, debounced writes |
| Automatic setup | Detects/installs a JS runtime (Deno recommended and kept current; node/QuickJS supported; bun deprecated and ignored), keeps yt-dlp current, detects 9 browsers, applies `--js-runtimes`, `--remote-components ejs:github` and cookies automatically; one-click "Fix automatically" on failures |
| Companion extension | Bundled Manifest V3 extension for Chrome, Edge, Brave, Vivaldi, Opera and Firefox; send the current page or right-click a link straight into the app |
| Engine options | Subtitles (write/embed/convert), thumbnails (write/embed/convert), cookies (browser/file), proxy, rate limit, sleep intervals, download archive, format sort, chapters, metadata, user-agent/referer, socket timeout, overwrite flags |
| Security | URL validation (blocks localhost/private IPs/credentials/dangerous ports), 5 GB per-file cap, 0o600 key files, atomic writes, argv-only subprocess calls |
| UI | Inter typeface (bundled, SIL OFL 1.1), YouTube-inspired red/dark/light themes, rendered 16:9 thumbnail previews, splash screen, welcome screen, tabbed layout, toast notifications, log windows |
| Preview | Unicode-safe title (used as the file name), channel, platform and duration chips, duration badge, save/open thumbnail actions; long titles wrap so the buttons stay visible |

---

## Screenshots / screen previews

Screen captures kept in [`screenshots/`](screenshots) for quick visual verification. Click any
preview to open the full-size capture.

| Screen | Preview | What it shows |
| --- | --- | --- |
| Single download preview | [![Preview card with a long title](screenshots/single-preview-long-title.png)](screenshots/single-preview-long-title.png) | 16:9 thumbnail, long Bengali media title, channel/platform chips and duration badge. This is the screen that exposed the long-title layout bug: the title used to stretch sideways and push the **Download video**, **Save thumbnail** and **Open image** buttons out of view. It now wraps inside the detail column and the buttons stay visible. |
| Quick setup | [![Quick setup screen](screenshots/quick-setup.png)](screenshots/quick-setup.png) | `YT-DLP`, `JS RUNTIME`, `BROWSER COOKIES`, `BROWSERS FOUND`, **Detect & fix automatically**, runtime/cookie selectors and the official-flag help text. |
| Error dialog | [![Fix automatically dialog](screenshots/error-fix-automatically.png)](screenshots/error-fix-automatically.png) | **Download Error** with the real yt-dlp message, **OK**, **Open settings** and **Fix automatically** one-click repair. |
| HTTP 403 hint | [![HTTP 403 hint dialog](screenshots/error-http-403-hint.png)](screenshots/error-http-403-hint.png) | Actionable hint for JavaScript-runtime / browser-cookie failures, plus recent downloads. |

## Screen demo

Full-size captures of every screen in the app. Click any preview (or its title) to open the
original PNG in [`screenshots/`](screenshots).

| [Home / Welcome](screenshots/Home.png) | [Single download](screenshots/Single.png) |
| --- | --- |
| <a href="screenshots/Home.png"><img src="screenshots/Home.png" width="420" alt="Welcome to StreamNest home screen"></a> | <a href="screenshots/Single.png"><img src="screenshots/Single.png" width="420" alt="Single download screen"></a> |
| Splash/welcome screen, FFmpeg detection, feature list and **Open StreamNest**. | Save location, progress, speed/ETA, **Download** / **Cancel** / **yt-dlp log** and recent downloads. |

| [Playlist](screenshots/Playlist.png) | [History](screenshots/History.png) |
| --- | --- |
| <a href="screenshots/Playlist.png"><img src="screenshots/Playlist.png" width="420" alt="Playlist downloader screen"></a> | <a href="screenshots/History.png"><img src="screenshots/History.png" width="420" alt="Download history screen"></a> |
| Playlist URL, range expressions, quality and destination, sequential queue. | Encrypted local history with entry details and **Erase History**. |

| [Settings](screenshots/Settings.png) | [About](screenshots/About.png) |
| --- | --- |
| <a href="screenshots/Settings.png"><img src="screenshots/Settings.png" width="420" alt="Settings screen"></a> | <a href="screenshots/About.png"><img src="screenshots/About.png" width="420" alt="About screen"></a> |
| Quick setup, JS runtime/cookies options, official yt-dlp flag help and companion extension paths. | Version, feature chips, links and license/disclaimer. |

## Requirements

| Dependency | Why |
| --- | --- |
| Rust 1.76+ (`cargo`) | Building the app |
| [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) standalone binary | Download engine (found on `PATH`, downloaded by the app, or set `STREAMNEST_YTDLP`) |
| [`ffmpeg`](https://ffmpeg.org/) | Merge/remux, MP3 extraction, subtitle/thumbnail embedding |
| A JavaScript runtime (`deno` 2.3+, `node` 22+, `quickjs` 2023-12-9+; `bun` is deprecated by yt-dlp and not supported) | Needed by `yt-dlp-ejs` for full YouTube support; StreamNest installs Deno for you if none is usable and refreshes its managed build every 30 days |
| `curl` or `wget` | Fetching thumbnail previews and installing the standalone yt-dlp/Deno binaries (argv-only) |

Linux additionally needs the usual desktop build libraries for `winit`/`glutin`:

```bash
sudo apt install build-essential pkg-config libx11-dev libxi-dev libxcursor-dev \
                 libxrandr-dev libxinerama-dev libgl1-mesa-dev libwayland-dev \
                 libxkbcommon-dev libssl-dev
```

---

## Install and run

```bash
git clone https://github.com/Sarwarhridoy4/StreamNest.git
cd StreamNest
cargo run --release
```

The binary is written to `target/release/streamnest`.

### Prebuilt packages

Every tagged release ships four self-contained desktop packages plus two browser-extension zips
(no Python required):

| Platform | File | Install |
| --- | --- | --- |
| Linux (portable) | `streamnest-<version>-x86_64.AppImage` | `chmod +x` and run |
| Debian / Ubuntu | `streamnest_<version>_amd64.deb` | `sudo apt install ./streamnest_<version>_amd64.deb` |
| Fedora / RHEL / openSUSE | `streamnest-<version>-1.x86_64.rpm` | `sudo dnf install ./streamnest-<version>-1.x86_64.rpm` |
| Windows 10/11 (x64) | `streamnest-<version>-x86_64.msi` | double-click |
| Chromium browsers | `streamnest-extension-chromium.zip` | `chrome://extensions` → Developer mode → Load unpacked |
| Firefox 115+ | `streamnest-extension-firefox.zip` | `about:debugging` → Load Temporary Add-on |

### Automatic setup (ready to use)

On launch StreamNest runs a background setup pass that follows the official yt-dlp guidance: it
installs the current standalone yt-dlp build when it is missing or more than 30 days old (that build
bundles `yt-dlp-ejs`), detects Deno/Node/QuickJS on `PATH` and in common install locations (yt-dlp's
deprecated bun runtime is ignored), installs Deno into the app's tools directory when no supported
runtime exists and refreshes that managed build every 30 days, detects installed browsers, installs
Python's `secretstorage` when GNOME-keyring cookies need it, applies `--remote-components ejs:github`
and the detected runtime to every download and metadata request. **Settings → Quick
setup** shows the detected values, offers one-click **Detect & fix automatically**, and lets you
choose a JS runtime or browser cookies directly. Failure dialogs have **Fix automatically** and
**Open settings** buttons; the fix also enables cookies from your detected browser on 403/sign-in
errors and retries the download.

### Companion browser extension

The app embeds the extension and copies ready-to-load `chromium` and `firefox` folders to its local
state directory (**Settings → Companion browser extension → Open ... folder**). The toolbar popup
sends the current page (Video/Audio, with optional auto-start); right-clicking a page or link adds
**Download this page/link with StreamNest**. A loopback-only bridge on `127.0.0.1:17836` receives
the URL, validates it with the same rules as a typed link, loads formats and starts the download.
Set `STREAMNEST_EXTENSION_PORT` / `STREAMNEST_EXTENSION_TOKEN` to override the port or require a
secret, and put the same values in the extension's options page. See `extension/README.md`.

### Install yt-dlp / FFmpeg

```bash
# yt-dlp - standalone binary, no Python required
# Linux / macOS
curl -fL https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp -o ~/.local/bin/yt-dlp
chmod +x ~/.local/bin/yt-dlp
# Windows (PowerShell)
#   iwr https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe -OutFile yt-dlp.exe
# or simply press "Install / update yt-dlp" in Settings and StreamNest downloads it for you

# FFmpeg (Linux)
sudo apt install ffmpeg
# macOS
brew install ffmpeg
# Windows
winget install Gyan.FFmpeg
```

The app can also install FFmpeg for you from the welcome screen or the FFmpeg panel
(`apt-get`, `dnf`, `yum`, `pacman`, `zypper`, `brew`, `winget`), prompting for your sudo password when needed.

### Environment variables

| Variable | Purpose |
| --- | --- |
| `STREAMNEST_YTDLP` | Absolute path to a `yt-dlp` executable to use instead of `PATH` lookup |
| `STREAMNEST_HISTORY_KEY` | Fernet key for the encrypted history file |
| `STREAMNEST_SETTINGS_KEY` | Fernet key for the encrypted settings file |
| `TMPDIR` | Fallback location for encrypted state when the state directory is not writable |

---

## Usage

### Single download

1. Paste a media URL and press **Load Formats** (or press Enter) to see the 16:9 thumbnail preview,
   title, channel and duration.
2. Pick **Video (MP4)** or **Audio (MP3)** and a quality.
3. Choose a download folder (defaults to `~/Downloads`).
4. Press **Download video / Download audio** (or **Download**) — progress, speed and ETA stream in live.
   **Load Formats** is optional: a valid URL downloads at the default quality immediately.
5. **Save thumbnail** writes the original preview image to the download folder; **Open image** opens it
   in your browser.

### Playlist download

1. Open the **Playlist** tab and paste a playlist URL.
2. Optionally enter a range (`1-5`, `1,3,7-10`), then press **Load Playlist**.
3. Tick the items you want, pick a quality and folder.
4. Press **Download Selected**.

Playlist items are queued and downloaded sequentially; pressing **Cancel** stops the running job and clears the queue.

### Themes

The header button cycles **System → Dark → Light**. Dark mode uses YouTube-like `#0f0f0f`
backgrounds with a `#ff0033` accent; light mode mirrors it with white cards. System mode uses the
theme detected at launch.

---

## Building packages

```bash
./scripts/build_linux_packages.sh
```

Produces `dist/streamnest` (stripped binary), a `.desktop` entry and `dist/streamnest-<version>-x86_64.tar.gz`.

---

## Project layout

```
StreamNest/
├── Cargo.toml                  # Crate manifest (eframe/egui, serde, fernet, chrono, image)
├── build.rs                    # Embeds assets/icon.ico into the Windows .exe via rc.exe
├── src/
│   ├── main.rs                 # eframe bootstrap (GUI subsystem on Windows release)
│   ├── app/
│   │   ├── mod.rs              # App state, tabs, theme application, update loop
│   │   └── actions.rs          # Downloads, playlists, history, FFmpeg, settings, folders
│   ├── ui/
│   │   ├── mod.rs              # Shared widgets (cards, chips, buttons, sections)
│   │   ├── welcome.rs          # Welcome screen
│   │   ├── single.rs           # Single download tab
│   │   ├── playlist.rs         # Playlist tab
│   │   ├── history.rs          # History tab
│   │   ├── settings.rs         # Settings tab
│   │   ├── about.rs            # About tab
│   │   └── dialogs.rs          # Modal windows + folder picker
│   ├── services/
│   │   ├── downloader.rs       # yt-dlp argv builder, threaded runner, queue, cancel, progress parser
│   │   ├── format_extractor.rs # Metadata/quality/playlist extraction
│   │   ├── ffmpeg.rs           # Detection, version parsing, install plans, password validation
│   │   ├── ytdlp.rs            # yt-dlp discovery, version, self-update
│   │   └── thumbnail.rs        # Thumbnail fetch, decode, resize, URL safety
│   ├── state.rs                # AppState, Settings, HistoryEntry, themes
│   ├── theme.rs                # Palette + egui visuals
│   ├── platform.rs             # OS detection, PATH lookup, hidden-console child commands
│   └── utils/
│       ├── validators.rs       # URL safety, filename sanitization
│       ├── file_manager.rs     # Save-dir resolution, size/speed/ETA formatting, 5 GB cap
│       ├── secure_store.rs     # Fernet-encrypted atomic file store
│       ├── history_store.rs    # Encrypted history persistence
│       └── settings_store.rs   # Encrypted settings persistence
├── assets/                     # App icons (embedded at compile time)
├── extension/                  # Companion extension (Chromium + Firefox MV3)
└── .github/workflows/ci.yml    # fmt, clippy, tests on Linux/Windows/macOS + packaging
```

---

## Testing and quality gates

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs the suite on **Linux, Windows and macOS** (Windows also builds the icon-bearing release
binary).

The suite contains over 100 unit tests. They cover URL validation, path handling, byte/speed/ETA/duration formatting,
playlist ranges, format selectors, quality option extraction, metadata parsing, thumbnail URL safety,
PNG decoding/downscaling/extension detection, yt-dlp argument construction, progress-line parsing,
FFmpeg version parsing, password validation, encrypted-store round-trips, runtime version detection,
yt-dlp runtime/cookie/keyring flag construction, failure diagnostics, and companion-bridge request parsing/CORS responses.

---

## Security

- **URL validation** rejects non-HTTP(S) schemes, embedded credentials, `localhost`, `.local` hosts,
  private/loopback/link-local/reserved IPs, traversal fragments (`..`, `%2e%2e`), and dangerous ports.
- **Path traversal protection** — save directories must resolve inside your home directory, `$TMPDIR`,
  or `~/Downloads`; anything else falls back to `~/Downloads`.
- **Download cap** — files larger than 5 GB are cancelled.
- **Encrypted state** — history and settings are Fernet-encrypted with `0o600` key files and atomic writes.
- **FFmpeg installs** — commands are built from an allowlist of package managers, no shells are spawned,
  and passwords are validated (length, control characters) and passed over stdin to `sudo -S`.
- **No shells** — every external command is executed with an explicit argv vector.
- **No Python dependencies** — only `Cargo.toml` / `Cargo.lock` are tracked; CI rejects Python
  dependency manifests. Dependency advisories and the stale Pillow alert are documented in
  [SECURITY.md](SECURITY.md).

---

## Disclaimer

Use this software lawfully and in compliance with the terms of service of the platforms you use, copyright
law, and your local regulations.

## License

MIT — see [LICENSE](LICENSE).
