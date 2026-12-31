# Changelog

All notable changes to this project are documented in this file.

## [3.3.1] - 2026-12-31

### Fixed — UI responsiveness
- Wrapping rows no longer squeeze nested frames, labels and chips into vertical strips of single letters.
  The root cause was `horizontal_wrapped` handing the leftover sliver of a row to a container whose
  natural width was unknown; cards/chips/fields now have exact, measured footprints.
- New `ui::responsive_columns` and `ui::flow_rows` helpers compute equal-width columns from the available
  width; `ui::chip`, `ui::tag` and `ui::labeled_width` allocate exact sizes so they wrap as units.
- **Welcome** feature cards and **About** feature pills/link cards reflow to 3, 2 or 1 column(s) as the
  window narrows; long chip values are truncated instead of stretching a card.
- Header brand block has a fixed footprint and the theme/Home actions drop to their own row on narrow
  windows; the version text in the bottom nav hides when space is tight.
- Settings, single and playlist labeled controls use exact widths; playlist index fields and checkboxes
  sit on separate rows; the preview's detail column gets an explicit width.

### Fixed — dock / window icon
- `eframe` now sets `ViewportBuilder::with_icon` from the embedded 256 px PNG, so the OS dock, taskbar
  and alt-tab switcher show StreamNest instead of the generic fallback icon. `with_app_id("streamnest")`
  matches the `.desktop` entry's `StartupWMClass`.
- Regenerated the icon set (64/128/256/512 PNG + multi-size `.ico`) as a rounded red play badge with an
  opaque white triangle, matching the YouTube-inspired theme. The old transparent triangle cutout
  disappeared against dark dock backgrounds.

### Tests
- Three new unit tests cover responsive column math and chip text truncation (56 tests total).

## [3.3.0] - 2026-12-31

### Added — thumbnail previews and download options
- **Rendered thumbnails in-app.** `services/thumbnail.rs` downloads the metadata thumbnail with an
  argv-only `curl`/`wget` call, decodes PNG/JPEG with the `image` crate, downscales to 640 px and
  hands RGBA pixels to an egui texture. YouTube `vi_webp` URLs are normalized to their JPG twins.
- The preview card shows a 16:9 image (or a branded loading/empty state), a duration badge, title,
  channel and platform chips, plus **Download video / Download audio**, **Save thumbnail** and
  **Open image** actions. Saved thumbnails keep the original bytes and extension in the download folder.
- `MediaInfo` now carries `uploader` and `duration`; `format_duration` powers the badge and playlist rows.
- Downloads can start straight from a pasted URL — pressing **Download** no longer requires **Load Formats**.

### Changed — YouTube-inspired premium theme
- Dark palette: `#0f0f0f` background, `#1b1b1b` cards, `#272727` surfaces, `#f1f1f1` text and the
  `#ff0033` accent red; light theme mirrors it with white cards and neutral hairline borders.
- Red play badge in the header, rounded pill buttons, neutral secondary buttons, red progress bar,
  neutral chip surfaces and crisper typography/corner radii.
- Welcome, About, result dialogs, history, playlist and settings surfaces were restyled to match.

### Fixed — UI/UX
- The **Settings → Subtitles** row no longer squeezes the "Convert subtitles" label into a vertical
  strip of letters; the language field and converter each get their own row.
- Framed text inputs no longer force their width inside nested layouts, which removes right-edge clipping.
- Bottom navigation wraps on narrow windows and hides the version text when space is tight.
- Toasts use a stable `Area` id, so the anchored notification layer no longer flickers.
- Editing the URL clears stale metadata, quality options and the old thumbnail texture.
- Playlist items show durations; **Download Selected** requires an actual selection; button states and
  wrapped rows are consistent across tabs.

### Security
- Thumbnail URLs go through `is_valid_url` (public HTTP(S), no credentials/private hosts/blocked ports),
  are fetched with an explicit `Vec<String>` argv, `curl --proto`/`--proto-redir` restricted to
  `https,http`, and capped at 8 MB before decoding. No shell is spawned and no Rust HTTP/TLS stack is added.

### Tests
- New unit tests cover thumbnail URL normalization/safety, PNG decoding, downscaling, invalid bytes,
  extension detection, duration formatting and metadata parsing (53 tests total).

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
