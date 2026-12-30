# Changelog

All notable changes to this project are documented in this file.

## [3.2.0] - 2026-12-30

### Fixed — `HTTP Error 403: Forbidden` downloads
- The app-managed standalone `yt-dlp` in the state directory now takes precedence over binaries found on
  `PATH`, so a months-old `apt`/distro build can no longer silently take over.
- **Settings → Install / update yt-dlp** now self-updates first, then downloads the standalone binary
  (no root required) and only then falls back to package managers.
- New **Settings → JS runtime** field is forwarded to yt-dlp as `--js-runtimes`, which current yt-dlp
  releases need to solve YouTube signatures.
- A stale yt-dlp (older than 90 days) is reported at startup in the log and as a toast.
- yt-dlp failures are diagnosed: 403, `Sign in to confirm`, a missing JavaScript runtime and a missing
  FFmpeg each produce a concrete fix in the error dialog and a `HINT:` line in the log.

### Changed — interface
- Text inputs are framed, rounded and use theme typography with hint text.
- The log window is a console with colour-coded `ERROR` / `WARNING` / `HINT` lines, line counters and a
  copy button in the header.
- Bottom navigation uses pill tabs with a primary-coloured active state.
- egui/eframe upgraded to 0.38.1 (glow renderer).

## [3.1.0] - 2026-12-30

### Changed — 100% Python-free
- The Python/Flet tree (`legacy-python/`) has been removed; the repository now contains only Rust,
  shell packaging scripts and documentation.
- yt-dlp is installed and upgraded without any interpreter: the app self-updates the standalone binary
  (`yt-dlp -U`), falls back to the platform package manager (`winget`, `scoop`, `brew`, `apt-get`, `dnf`,
  `yum`, `pacman`, `zypper`) and, as a last resort, downloads the official standalone binary
  (`yt-dlp` / `yt-dlp.exe` / `yt-dlp_macos`) into `<state dir>/tools/`.
- `services/ytdlp.rs` now also finds that managed binary, and every worker (queue + format extractor)
  is re-pointed at the newly installed binary after an install/update.
- Settings button renamed to **Install / update yt-dlp**; missing-binary messages point at the standalone
  release download instead of `pip`.

### Added
- Debian package: `packaging/build_deb.sh` builds `streamnest_<version>_amd64.deb` (binary, desktop entry,
  512/256 px icons, copyright, `Recommends: yt-dlp, ffmpeg`); the release workflow now publishes
  AppImage + `.deb` + `.rpm` + `.msi` for every tag.

### Removed
- Python-free follow-up: `__pycache__`/`.venv` ignores, the Dependabot `pip` ecosystem entry and every
  Python reference in the docs.

---

## [3.0.0] - 2026-12-30

### Changed — full Rust rewrite
- The application is now a native Rust binary (`cargo build --release`) using **egui/eframe** instead of Python/Flet.
- Download engine is driven through the **yt-dlp CLI** with machine-readable progress templates
  (`--progress-template`, `--newline`) instead of in-process Python hooks.
- Background work runs on worker threads that publish events over channels (`AppEvent`, `DownloadEvent`);
  the UI thread owns all state.
- Feature parity with 2.1.0: single downloads, playlist ranges/item selection, quality selection,
  MP3 extraction, subtitles, thumbnails, cookies/proxy, rate limits, sleep intervals, download archive,
  format sort, chapters/metadata, overwrite flags, FFmpeg detection + guided install, encrypted history,
  encrypted settings, theme cycling.
- Encrypted state keeps the same Fernet file layout and JSON field names, so existing
  `download_history.enc` / `settings.enc` files load unchanged.
- New: sequential download queue with per-event context (single vs playlist), toast notifications,
  in-app folder browser (no native dialog dependency), FFmpeg/yt-dlp log windows with copy-to-clipboard.
- Packaging: `scripts/build_linux_packages.sh` builds the Rust release binary, a `.desktop` entry
  and a `.tar.gz` archive.
- CI: GitHub Actions runs `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` and the packaging script.

### Moved
- The Python/Flet implementation (v2.1.0) was kept alongside the rewrite during the port and has since
  been removed in 3.1.0; the app no longer ships or references any Python code.

### Security
- URL validation ported: rejects non-HTTP(S) schemes, embedded credentials, `localhost`/`.local`,
  private/loopback/link-local/multicast/reserved IPs, traversal fragments and blocked ports.
- Save-path containment, 5 GB per-file cap, `0o600` key files, atomic encrypted writes and argv-only
  subprocess execution are all preserved.

---

## [2.1.0] - 2026-10-27

### Added
- Subtitle download and embed support (`writesubtitles`, `subtitleslangs`, `convertsubs`, `FFmpegEmbedSubtitle`)
- Subtitle UI controls: download/embed checkboxes, languages field, convert format dropdown
- Cookies from browser/file and proxy support (`cookiesfrombrowser`, `cookies`, `proxy`)
- Cookies/proxy UI controls: browser dropdown, cookies file field, proxy field
- Rate limit and sleep interval support (`limit_rate`, `sleep_interval`, `sleep_requests`)
- Rate limit/sleep UI controls: rate limit, sleep interval, sleep requests fields
- Download archive support (`downloadarchive`) with sequential download queue
- Download archive UI control: archive file field
- yt-dlp self-update and version display (`get_yt_dlp_version()`, `update_yt_dlp()`)
- Format sort option (`format_sort`) with UI field and Update yt-dlp button
- Verbose output toggle (`verbose`)
- No warnings toggle (`nowarnings`)
- Geo bypass toggle (`geobypass`)
- Max downloads option (`maxdownloads`)
- Playlist reverse/random order options
- Chapter embedding and splitting postprocessors
- Info JSON/description/annotations writing options
- Metadata addition option
- User-Agent/Referer options
- Socket timeout option
- No/force overwrites and no `.part` options
- Settings tab with encrypted persistence of all engine options
- Modern About tab with version badge, feature chips and links grid

### Security
- Encrypted history and settings with Fernet and `0o600` key files
- URL validation blocking localhost, private IPs, credentials and dangerous schemes
- Path traversal protection for download directories
- 5 GB download size limit
- Filename sanitization

---

## [2.0.0] - 2026-10-01

### Added
- Playlist support with range expressions, item selection and sequential downloads
- Live progress, speed and ETA
- FFmpeg detection, diagnostics and guided installation
- Welcome screen and System/Dark/Light theme cycling
- Download history with details dialog

---

## [1.0.0] - 2026-09-15

### Added
- Initial release: single video/audio downloads via Flet + yt-dlp
