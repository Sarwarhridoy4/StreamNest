# StreamNest — System Overview (Rust)

Architecture, runtime behaviour and data flow for StreamNest 3.x.

- **GUI:** egui 0.29 (immediate mode) on eframe (glow/OpenGL)
- **Engine:** `yt-dlp` CLI child process; `ffmpeg` child process spawned by yt-dlp
- **State:** in-memory `StreamNestApp` + Fernet-encrypted files under `$XDG_STATE_HOME/streamnest`

---

## 1. Layers

```
┌───────────────────────────────────────────────────────────────┐
│ main.rs            eframe::run_native(window opts)            │
└───────────────┬───────────────────────────────────────────────┘
                │
┌───────────────▼───────────────────────────────────────────────┐
│ app/   StreamNestApp                                          │
│   state: AppState (settings + runtime)                        │
│   view:  ViewState (tab, dialogs, folder picker)              │
│   text:  TextBuffers (editable text ↔ typed settings)         │
│   channels: AppEvent rx, DownloadEvent rx                     │
│   update(): pump events → theme → panels → dialogs → toasts   │
│ app/actions.rs: every user action as a method                 │
└───────┬───────────────────────────────────┬───────────────────┘
        │ (mutates)                         │ (requests work)
┌───────▼───────────────┐        ┌──────────▼───────────────────┐
│ ui/                   │        │ services/                    │
│ welcome, single,      │        │ downloader, format_extractor,│
│ playlist, history,    │        │ ffmpeg, ytdlp                │
│ settings, about,      │        │ (spawn processes, no egui)   │
│ dialogs, shared       │        └──────────┬───────────────────┘
│ widgets               │                   │
└───────┬───────────────┘        ┌──────────▼───────────────────┐
        │                        │ utils/                       │
        └───────────────────────►│ validators, file_manager,    │
                                 │ secure_store, history_store, │
                                 │ settings_store               │
                                 └──────────────────────────────┘
```

Dependency rule: `ui → app → services → utils`. `services` never import `egui` or `app`.

---

## 2. Threading model

| Thread | Responsibility |
| --- | --- |
| UI thread (main) | `eframe` event loop, all state mutation, all drawing |
| Download worker (one per job) | Spawns `yt-dlp`, streams stdout, sends `DownloadEvent` |
| Metadata workers | `--dump-single-json` for formats/playlists → `AppEvent::Formats/Playlist` |
| FFmpeg install worker | Runs plan steps sequentially → `AppEvent::FfmpegLog/FfmpegFinished` |
| yt-dlp version worker | `yt-dlp --version` at startup → `AppEvent::YtdlpVersion` |
| Thumbnail worker | `curl`/`wget` fetch + `image` decode → `AppEvent::Thumbnail` |

Worker threads never touch `StreamNestApp`. The UI drains both channels at the top of every frame and
requests a repaint while work is in flight:

```rust
if self.state.is_downloading
    || self.playlist.loading
    || self.ffmpeg.running
    || self.thumbnail.loading
{
    ctx.request_repaint_after(Duration::from_millis(100));
}
```

### Download lifecycle

```
UI: start_single_download / start_playlist_download
  └─ build_request(settings, mode, quality, save_dir)
       └─ DownloaderService::start(Job)
            ├─ busy?  → push_back(queue)  (UI shows "n queued")
            └─ idle?  → spawn worker
                 ├─ DownloadRequest::build_args() → Vec<String>
                 ├─ Command::new(yt-dlp).args(argv).stdout(piped).spawn()
                 ├─ stdout lines → parse_progress_line() → DownloadEvent::Progress
                 │                  other lines   → DownloadEvent::Log
                 ├─ stderr thread → DownloadEvent::Log
                 ├─ size guard: total_bytes > 5 GB → kill + DownloadEvent::Error
                 ├─ cancel: Shared.cancel flag + child.kill()
                 └─ coffee break → DownloadEvent::Done → finalize() → next queued job
UI: handle_download_event
     ├─ Progress → progress bar, speed/ETA, current file
     ├─ Log      → yt-dlp log buffer (capped at 1200 lines)
     ├─ Done     → status, history entry (encrypted), result dialog
     └─ Error    → status, error dialog
```

**Cancellation.** `DownloaderService::cancel()` sets an `AtomicBool`, kills the tracked child and clears
the queue. The worker sees EOF, notices the flag and reports `Done { success: false }` instead of an error.

**Queue.** Jobs submitted while a download is running are appended; `finalize()` starts the next one.
Each event carries its `DownloadContext` (single/playlist) so the right panels update.

---

## 3. Progress protocol

yt-dlp is invoked with machine-readable templates (no locale-dependent parsing):

```
--newline
--progress-template "download:STREAMNEST-DL|%(progress.status)s|%(progress.downloaded_bytes)s|\
%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|\
%(progress._percent_str)s|%(info.filename)s"
--progress-template "postprocess:STREAMNEST-PP|%(progress.status)s"
```

`parse_progress_line` maps these to `ProgressInfo`:

| Field | Source |
| --- | --- |
| `percent` | `downloaded/total`, else `_percent_str`, clamped 0..1 |
| `total_bytes` | `total_bytes`, else `total_bytes_estimate` |
| `speed` | reported value, else derived from bytes/Δtime (`SpeedTracker`) |
| `eta` | reported value, else `(total-downloaded)/speed` |
| `status` | `downloading` / `finished` / `postprocessing` (0.99) |

---

## 4. State and persistence

```
AppState
├── runtime: url, mode, quality, save dirs, progress, status, speed, eta,
│            media title, thumbnail, uploader, duration, history (≤50)
└── settings: Settings  ←→  TextBuffers (UI text ↔ Option<f64>/Option<u32>/String)

StreamNestApp also owns a ThumbnailPreview (texture, url, original bytes, loading, error).
```

- Settings changes mark `settings_dirty_at`; `flush_settings_if_due` writes at most once every 0.6 s.
- History entries are appended on success and persisted immediately.
- Both use `utils::secure_store::EncryptedStore`:

```
Fernet(token)  ──  key file  .history.key / .settings.key   (mode 0o600)
                   payload   download_history.enc / settings.enc
                   write     temp file in same dir → rename (atomic)
                   fallback  $TMPDIR/streamnest/... when the state dir fails
                   override  STREAMNEST_HISTORY_KEY / STREAMNEST_SETTINGS_KEY
```

`Settings` serde names (`subtitles_enabled`, `rate_limit`, `sleep_interval`, …) are the stable on-disk contract,
so existing encrypted files load unchanged.

---

## 5. Metadata extraction

```
FormatExtractor::extract(url)
  yt-dlp --dump-single-json --skip-download --no-color --no-warnings URL
  → MediaInfo { title, thumbnail, uploader, duration, is_playlist, options }

ThumbnailService::load(url)
  normalize_url → is_safe_url → curl/wget argv → image::load_from_memory → rgba pixels
  → ThumbnailData { url, bytes, width, height, pixels } → egui texture on the UI thread

FormatExtractor::extract_playlist(url, items_expr)
  yt-dlp ... --flat-playlist [--playlist-items 1,3,7-10] URL
  → PlaylistInfo { title, entries[], options }

build_quality_options(json)
  Best, Worst, then each distinct video height ≥144 ascending,
  labelled "{height}p", selector "h{height}", filesize = max(filesize, filesize_approx)

resolve_format_selector(quality, mode)
  audio            → bestaudio/best
  best             → bestvideo*+bestaudio/best
  worst            → worst
  h1080            → bestvideo[height<=1080]+bestaudio/best[height<=1080]/best[height<=1080]
```

---

## 6. FFmpeg subsystem

```
detect()
  which("ffmpeg") → run `ffmpeg -version` → require sentinel "ffmpeg version"
  → FfmpegInfo { found, bin_path, version: (major, minor, patch), diagnostic }

install_plan()
  windows → winget install --id Gyan.FFmpeg
  macos   → brew install ffmpeg
  linux   → apt-get update + apt-get install -y ffmpeg (sudo)
            dnf / yum / pacman / zypper alternatives

plan_requires_password()
  sudo -n true  → nonzero means a password will be needed

run_step(step, password, log)
  argv = step.command  (+ sudo -S prefix when required and not root)
  stdin = "{password}\n" only for the sudo case
  stdout+stderr streamed line-by-line into the FFmpeg log window
```

Passwords are validated first: non-empty, ≤256 characters, no control characters. They are never logged.

---

## 7. UI composition

```
┌ top bar: logo · title · subtitle ──────────── theme button · back ─┐
│                                                                    │
│  Splash → Welcome ─────────────────────────────────────────────┐   │
│                          │ Open StreamNest                     │   │
│                          ▼                                     │   │
│   Single   Playlist   History   About   Settings  (bottom nav) │   │
│   card: header, source, options, progress, recent downloads    │   │
│                          │                                     │   │
│   dialogs: result · history details · erase confirm · folder    │   │
│            picker · FFmpeg confirm · password · log windows     │   │
└────────────────────────────────────────────────────────────────────┘
```

- Palette: YouTube red `#ff0033` primary, dark background `#0f0f0f`, cards `#1b1b1b`, surfaces `#272727`, light `#f9f9f9`.
- The preview card renders a rounded 16:9 texture with a duration badge; the header uses a red play badge.
- `theme::install_fonts` embeds `assets/Inter-Regular.ttf` through `egui::FontInsert` with
  `FontPriority::Highest`, so Inter is the primary proportional font while egui's built-in fonts
  and the native system-font provider stay as fallbacks for non-Latin scripts (e.g. Bengali).
- `theme::apply` builds `egui::Visuals` once per theme change; cards use `theme::card_frame`.
- Responsive surfaces use `ui::responsive_columns` / `ui::flow_rows` plus exact-width `ui::chip`, `ui::tag`
  and `ui::labeled_width`; wrapping rows never squeeze nested containers into letter-wide slivers.
- `main.rs` embeds `assets/icon-256.png` as `egui::IconData`, sets `with_app_id("streamnest")`, and
  links Windows release builds as `windows_subsystem = "windows"`; `build.rs` compiles
  `assets/icon.ico` into the PE resource via `rc.exe` so the taskbar shows the icon. Every child
  process uses `platform::command()` (`CREATE_NO_WINDOW` on Windows) to keep the GUI console-free. Matching
  `StartupWMClass` in the desktop entry so docks and alt-tab show the StreamNest icon.
- Toasts are an anchored `Area` with 3.2 s expiry.
- `services/runtime.rs` detects/installs JS runtimes (wiki version bounds, yt-dlp's deprecated bun
  runtime excluded, managed Deno refreshed every 30 days), keeps yt-dlp current, enables
  `--remote-components ejs:github`, gates pre-2025.11.12 builds,
  detects supported browsers and normalises `--cookies-from-browser BROWSER[+KEYRING]` (installing
  Python's `secretstorage` system-wide via apt/pip `--break-system-packages`, with a Linux sudo
  password dialog, for GNOME-keyring cookies on distro/PyPI builds); `services/bridge.rs` accepts
  links from the bundled Chromium/Firefox extension over a loopback-only HTTP endpoint. Both feed
  `AppEvent`s handled by `pump_events`.

---

## 8. Security controls

| Control | Implementation |
| --- | --- |
| URL allow-listing | `utils::validators::is_valid_url` — scheme, credentials, hosts, IP ranges, traversal strings, blocked ports (also applied to thumbnail URLs) |
| Thumbnail fetch | argv-only `curl`/`wget` with `https,http` protocol restrictions and an 8 MB cap |
| Path containment | `utils::file_manager::resolve_download_directory` — canonicalize + prefix check against home/`$TMPDIR`/`~/Downloads` |
| Size cap | 5 GB (`MAX_DOWNLOAD_SIZE`), enforced from progress totals and again from downloaded bytes |
| Encryption at rest | Fernet + 0o600 keys + atomic writes |
| Command injection | argv-only `Command`, package-manager allowlist, password stdin only |
| Log hygiene | no secrets in logs; password never echoed |

---

## 9. Verification

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests focus on pure logic (validation, formatting, argv construction, progress parsing, version parsing,
thumbnail decoding/safety, duration formatting, password rules, encrypted round-trip) so they run without a
display, network, yt-dlp or ffmpeg.

---

## 10. Distribution

| Package | Built by | Contents |
| --- | --- | --- |
| `.AppImage` | `packaging/build_appimage.sh` + `appimagetool` | single portable file, `AppRun` launcher, desktop entry, hicolor icon |
| `.deb` | `packaging/build_deb.sh` + `dpkg-deb` | `/usr/bin/streamnest`, desktop entry, icons, copyright |
| Extension zips | `.github/workflows/release.yml` (extension job) | `streamnest-extension-chromium.zip` / `streamnest-extension-firefox.zip` |
| `.rpm` | `packaging/streamnest.spec` + `rpmbuild` | same layout under `/usr` |
| `.msi` | `packaging/wix/main.wxs` + WiX (`candle`/`light`) | `%ProgramFiles%\StreamNest\streamnest.exe`, Start-menu shortcut, ARP entry |

All four are produced by `.github/workflows/release.yml` on a `v*` tag push and attached to the GitHub
release by a single publish job. Neither the build nor the app's core requires Python: the app shells
out to the standalone `yt-dlp` executable (`services/ytdlp.rs` locates it on `PATH`, honours
`STREAMNEST_YTDLP`, and otherwise downloads the official build into `<state dir>/tools/`). Python 3 is
used opportunistically (apt / `python3 -m pip --break-system-packages`, with sudo password prompt
when needed) only to install the optional `secretstorage` dependency when a distro/PyPI yt-dlp
build needs GNOME-keyring cookie decryption; unzip/Python zipfile is also
one of the fallbacks for extracting the Deno download.
