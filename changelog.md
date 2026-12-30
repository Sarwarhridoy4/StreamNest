# Changelog

All notable changes to this project are documented in this file.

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
- Packaging: `scripts/build_linux_packages.sh` now builds the Rust release binary, a `.desktop` entry
  and a `.tar.gz` archive.
- CI: GitHub Actions runs `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` and the packaging script.

### Moved
- The complete Python/Flet implementation (v2.1.0) now lives in `legacy-python/`, together with its
  Flet build instructions, tests and UI screenshots.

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
