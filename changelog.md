# Changelog

All notable changes to this project are documented in this file.

## [3.7.0] - 2027-01-02

### Fixed — Windows pure GUI
- **No console window:** Windows release builds now link as `windows_subsystem = "windows"`
  (`src/main.rs`). Every child process (yt-dlp, ffmpeg, curl/wget, Deno, PowerShell, explorer,
  `cmd /C start`) goes through `platform::command()` / `apply_no_window()`, which sets
  `CREATE_NO_WINDOW` (0x08000000) on Windows, so no black console flashes behind the GUI.
  Debug/test builds keep the console for `cargo test` output.
- **Taskbar icon:** `build.rs` compiles `assets/icon.ico` into the PE icon resource with the
  Windows SDK `rc.exe` (no new crates/dependencies), using `cargo:rustc-link-arg-bins`.
  eframe's `with_icon` alone only sets the window icon; the embedded resource is what Explorer,
  the taskbar and the Start Menu show. The WiX Start Menu shortcut now also declares
  `Icon="StreamNestIcon"`.

### Fixed — "Format extraction failed" on Windows
- Old distro/PyPI yt-dlp builds on Windows `PATH` reject `--js-runtimes`,
  `--remote-components` and `--no-cookies-from-browser` (added in 2025.11.12), so
  `--dump-single-json` exited before returning any formats. `runtime::extractor_args_with()`
  gates those flags on `supports_ejs_flags(ytdlp_version)` (refreshed on the version event and
  after every yt-dlp reload), `DownloadRequest` uses the same gate for its argv, and
  `FormatExtractor::dump_json()` retries with universally supported flags when stderr contains
  "no such option" / "unrecognized arguments" (also after a cookies-free retry).
- Cookie failures still get the documented cookies-free retry; a compatibility notice is shown
  with "Install / update yt-dlp" guidance. `handle_formats()` now logs the real yt-dlp error and
  shows an actionable error dialog + hint instead of only a generic toast.

### Cross-platform verification
- CI gained `Windows GUI tests` and `macOS tests` jobs (`cargo test --all-targets`, clippy
  `-D warnings`, plus a `cargo build --release` on Windows that exercises the icon resource),
  alongside the existing Linux quality/build jobs and the multi-OS release packages.
- Local/offline harness: 66 tests green (platform, ytdlp, runtime, format extractor, downloader,
  filenames), clippy `-D warnings`, rustfmt; real yt-dlp 2026.12.12 downloaded a Bengali-titled
  H.264/AAC MP4 with the generated args; fake legacy/cookie-failing yt-dlp verified the
  compatibility, cookies-free and combined retry paths. Seven previously Unix-only test
  expectations now build paths/runtime values with the platform's own rules.

## [3.6.0] - 2027-01-02

### Fixed — "File name too long" on Unicode titles (`Errno 36`)
- yt-dlp's `.120s` title precision and `--trim-filenames 120` count Unicode **characters**, while
  ext4/APFS/NTFS allow only 255 **bytes** per path component. A 120-character Bengali title is
  360 bytes, so yt-dlp could not create the `.m4a.part` resume file and exited with status 1.
- `utils/filenames.rs` now caps stems by both characters (120) and UTF-8 bytes (180), truncating
  on a char boundary and trimming trailing separators; `unique_stem()` includes its `-2`/`-3`
  suffix in the byte budget. ASCII titles keep their full 120-character length, and the same
  helper still drives `Save thumbnail`, so video and thumbnail stems continue to match.
- Template-driven paths (playlists, downloads without loaded metadata) now use `.60s` and
  `--trim-filenames 60`, the largest precision that stays under 255 bytes even with 4-byte glyphs
  (60 × 4 = 240 plus extension, `.part` and autonumber). Explicit Rust-capped stems keep
  `--trim-filenames 120` so they are never shortened by yt-dlp.
- New tests cover Bengali/emoji byte caps, char-boundary-safe truncation, collision suffixes and
  the 255-byte worst case for both templates. Verified with the real yt-dlp 2026.12.12 and a
  200-character Bengali title: the old template produced a 298-byte name (303 bytes with `.part`),
  while the new template produces 118 bytes (123 with `.part`); the playlist guard is 156 bytes
  even with 4-byte emoji, and an explicit 180-byte Rust stem stays unchanged under the 120-char trim.

## [3.5.0] - 2027-01-02

### Fixed — deprecated bun warning
- yt-dlp deprecates `bun` (only 1.2.11–1.3.14 accepted); a detected `bun 1.4.2` produced a
  permanent yellow "yt-dlp deprecates bun; use Deno instead" warning in **Settings → Quick setup**
  even when Deno 2.9.10 was ready. StreamNest no longer detects, lists, offers or forwards bun:
  `RUNTIME_SPECS` / `RUNTIME_NAMES` now contain exactly `deno`, `node`, `quickjs` (the EJS wiki's
  supported, non-deprecated runtimes), `.bun/bin` was dropped from detection, and
  `is_deprecated_runtime()` keeps saved `bun` values out of `--js-runtimes` args.
- `handle_auto_setup()` already drops unusable saved runtime values, so a previously saved bun value
  is replaced by automatic detection on the next startup; EJS hint texts, the custom runtime hint,
  the "npm (Deno)" label, README requirements and the system overview now match.

### Changed — automatic dependency install / update
- `auto_setup()` still installs the current standalone yt-dlp (missing or >30 days old, bundles
  `yt-dlp-ejs`), installs Deno when no usable runtime exists, installs Python's `secretstorage`
  when GNOME-keyring cookies need it, and applies `--remote-components ejs:github`.
- **New:** a StreamNest-managed Deno is refreshed from the official `latest` release when its file
  is older than 30 days, using `install_deno(force)` / `managed_deno_is_stale()` — the same cadence
  as the yt-dlp freshness check. Download/refresh runs on the background setup thread at launch,
  so the recommended runtime stays current without user action. FFmpeg installs remain an explicit,
  user-confirmed action because they need a system package manager and possibly sudo.

### Security / repository hygiene
- Documented Dependabot alert #12 (GHSA-rr9w-vmjp-9cg9 / CVE-2026-137940, Pillow `ImageMath`
  divide-by-`-1` crash) in `SECURITY.md`: the vulnerable `pillow 13.0.0` came from `flet[all] 1.0.5`
  in the removed Python/Flet 2.1.0 `uv.lock`, not from the Rust application. There is no patched
  Pillow version, so removal is the fix.
- CI now fails if a Python dependency manifest (`uv.lock`, `pyproject.toml`, `requirements*.txt`,
  `Pipfile*`, `poetry.lock`, `setup.py`) is committed, preventing the stale dependency from returning.
- Repository admins should dismiss the stale alert with reason "This is not used"; the automation
  token lacks the `security_events` permission required to dismiss it.

### Tests
- New unit tests: deprecated runtimes are never detected/offered, deprecated saved values are
  dropped from `--js-runtimes`, minimum versions match the EJS wiki, and the managed-Deno refresh
  cadence is 30 days.

## [3.4.4] - 2027-01-01

### Added — Inter typeface
- Bundled **Inter** (400 Regular TTF, SIL OFL 1.1; `assets/Inter-Regular.ttf`,
  `assets/Inter-OFL.txt`) and installed it with `egui::FontInsert` at
  `FontPriority::Highest` for the proportional family. egui's built-in fonts and the native
  system-font provider remain fallbacks, so Bengali and other non-Latin scripts still render.

### Fixed — Unicode-safe "Title as file name" (items 1, 2, 3)
1. Dropped `--restrict-filenames`: yt-dlp 2026.12.12 turns a Bengali/Arabic/CJK title into `_`
   in restricted mode. `--windows-filenames` replaces only reserved characters with full-width
   equivalents and `--trim-filenames 120` still bounds the length, so titles stay readable.
2. Added collision-safe naming in `utils/filenames.rs`: a Unicode-safe `title_stem` (falls back to
   the extractor `id` or `streamnest-video` when the title is unusable) and `unique_stem`, which
   appends `-2`, `-3`, ... when `<stem>.<ext>` already exists. `MediaInfo.id`, `AppState.media_id`
   and `DownloadRequest.output_stem` carry the metadata to the download args. Playlists use the
   official `%(autonumber)s` template field with `--autonumber-size 1` so repeated titles cannot
   collide.
3. `Save thumbnail` now uses the same stem helper, so `Clip.mp4` and `Clip.jpg` sit next to each
   other under the title instead of using two different sanitizers.

### Tests
- New unit tests: Unicode/id fallback stems, 120-character cap, stem collision suffixes,
  Unicode `--output` args, collision retry args, and the playlist autonumber guard.
- Verified with the real yt-dlp 2026.12.12: a Bengali-titled H.264/AAC MP4 downloads as
  `আর কোনো ছাড় নয়.mp4` (the old `--restrict-filenames` path reduced it to `_`), and two
  Unicode-titled URLs with the playlist guard produce `...-1.mp4` and `...-2.mp4`.

## [3.4.3] - 2026-12-31

### Fixed — PEP 668 system install and non-fatal keyring exit codes
- `python3 -m pip install secretstorage` fails on Debian/Ubuntu with
  `error: externally-managed-environment` (PEP 668). The installer now tries a **system-wide**
  install first: `apt-get install -y python3-secretstorage`, then
  `python -m pip install --break-system-packages secretstorage` (via sudo or as root), with
  `--user --break-system-packages` as a no-root fallback. Each attempt verifies
  `import secretstorage` with the interpreter that actually runs yt-dlp.
- When sudo needs a password, Quick setup / "Fix automatically" opens an **administrator
  password dialog** (Linux), runs `sudo -S`, and only retries the download afterwards. Skipping
  the dialog continues with the `+basictext` keyring or no browser cookies.
- `secretstorage` availability is now checked against yt-dlp's own shebang interpreter (or a
  self-contained PyInstaller/zipimport binary), instead of trusting `python3` on PATH — that
  mismatch was why `chrome+gnomekeyring` was still selected on a Debian Python 3.14 system.
- yt-dlp sets exit code 1 for a **non-fatal** `ERROR: secretstorage not available` even when the
  media was already downloaded. Downloads now retry once with `--no-cookies-from-browser` and
  `--no-cookies` appended last (official override order), so a keyring error cannot mark a
  completed download as failed. `could not find <browser> cookies database` is now recognized as
  a cookie failure too (found by testing with the real yt-dlp), so a stale browser choice is
  retried without cookies instead of failing the job.

### Changed — Title as the file name, unblocked preview buttons
- Downloads now use the **media title as the file name**: the official output template is
  `%(title,id|streamnest-video).120s.%(ext)s` (no `[%(id)s]` suffix), with
  `--restrict-filenames` / `--windows-filenames` / `--trim-filenames 120` still doing the
  safe-name handling. `Save thumbnail` uses the same 120-character title stem.
- Fixed the preview card: `allocate_ui` inherited the surrounding horizontal layout, so a long
  title (e.g. a Bengali headline) extended sideways and pushed **Download video**,
  **Save thumbnail** and **Open image** off the screen. The detail column now has its own
  top-down layout and the title label wraps within it.
- Added authentic screen captures under `screenshots/` and a screen preview list in `README.md`
  for visual verification, plus a six-screen **Screen demo** gallery (Home, Single, Playlist,
  History, Settings, About).
- Release asset replacement is now an explicit `workflow_dispatch` option instead of running on
  every `arena/**` push, so documentation-only commits cannot touch a release.

### Tests
- 4 new unit tests: yt-dlp shebang interpreter detection, system-install strategy ordering,
  PEP 668-safe install commands, and cookie-retry override ordering (90 tests total).
- Functional verification before release: a **real video download** with yt-dlp 2026.12.12
  through StreamNest's downloader (a local 36 KB H.264/AAC MP4 served over HTTP, since streaming
  sites are unreachable from the CI sandbox): the MP4 was written, progress events and yt-dlp
  output streamed, a real fatal cookie-load error was recovered by the `--no-*` retry, and real
  `--dump-single-json` metadata extraction worked. Plus 33 end-to-end checks with an offline
  yt-dlp stand-in —
  real download pipeline (file created, progress events, completion), keyring-error retry, real
  stderr error propagation, metadata/quality extraction, cookie-free `--dump-single-json` retry,
  shared helpers, and the Linux sudo-password install flow (wrong vs correct password, apt
  package, GNOME-keyring cookies enabled afterwards).

## [3.4.2] - 2026-12-31

### Fixed — browser cookie keyring failures (format extraction and downloads)
- Followed the official `--cookies-from-browser BROWSER[+KEYRING][:PROFILE][::CONTAINER]` docs:
  supported Linux keyrings are `basictext`, `gnomekeyring`, `kwallet`, `kwallet5`, `kwallet6`, and
  only Chromium-based browsers use a keyring. `runtime::cookie_setup` now mirrors yt-dlp's
  `_choose_linux_keyring` desktop detection and preserves profiles/containers when adding one.
- The GNOME keyring needs Python's `secretstorage` module (bundled in official standalone yt-dlp
  builds). When a PyPI/distro build lacks it, **Quick setup / Fix automatically installs it with
  `python3 -m pip install --user secretstorage`** (with `--break-system-packages` for PEP 668
  systems). If Python or pip is unavailable, StreamNest falls back to the documented `+basictext`
  keyring and shows the reason instead of failing with `ERROR: secretstorage not available`.
- `FormatExtractor` retries `--dump-single-json` with `--no-cookies-from-browser` and
  `--no-cookies` when cookie loading fails, so a broken keyring no longer reports
  "Format extraction failed". Non-fatal cookie notices are shown in the app log/toasts.
- Downloads and metadata dumps now emit explicit `--no-cookies-from-browser` / `--no-cookies`
  flags when no cookie source is configured, and `--cookies-from-browser` always receives a
  normalised, documented value.
- Output names now use yt-dlp's official template syntax (`%(title,id|streamnest-video).80s
  [%(id)s].%(ext)s` plus `--output-na-placeholder`), so a missing/short title can never produce a
  shared `_.mp4` file. `--embed-metadata` is only used when the "Add metadata" setting is on
  (official default is `--no-embed-metadata`), avoiding post-processing failures on existing files.
- Download failures now include the actual yt-dlp `ERROR:` line from stderr instead of only
  "yt-dlp exited with status 1". Failure hints cover `secretstorage`/keyring errors and
  "has already been downloaded"/post-processing errors; "Fix automatically" repairs cookies,
  disables them if the keyring is unusable, refreshes extractor flags and retries.

### Tests
- 10 new unit tests: cookie failure detection, desktop keyring selection, secretstorage/basictext
  fallback and upgrade, profile/container preservation, KWallet/unknown-browser fallbacks,
  official cookie flags, stderr error detail, output template / metadata gating, and real error
  line selection (86 tests total).

## [3.4.1] - 2026-12-31

### Fixed — yt-dlp EJS/JS-runtime failures (format extraction and extension downloads)
- Followed the official yt-dlp EJS wiki: Deno 2.3+ is recommended, node 22+, QuickJS
  2023-12-9+ (any QuickJS-ng) are supported, and **bun is deprecated with a hard cap at
  1.3.14**. Bundled `bun 1.4.2` was wrongly reported as a ready runtime, so no runtime was
  actually applied. Unsupported/deprecated runtimes now carry a visible reason in Quick setup
  and trigger the managed Deno install.
- Detection now runs synchronously at startup, so format extraction, single/playlist downloads
  and extension links have `--js-runtimes` / `--no-js-runtimes` flags from the first frame.
  Requests are deferred and retried automatically when the runtime install is still running.
- Effective runtime values are the **union** of custom settings and detected usable runtimes, so
  a stale saved value such as `node` (when node is not installed) can no longer disable EJS.
  Auto setup removes unusable custom values and shows "Automatic (detected runtime)".
- Added `--remote-components ejs:github` (documented fix for PyPI/distro yt-dlp builds that do
  not bundle `yt-dlp-ejs`), with a Quick setup selector for GitHub / npm / off. Official
  standalone binaries bundle the scripts, so the flag is harmless there.
- Added `--remote-components` to `DownloadRequest`, ensured `FormatExtractor` env flags refresh
  on settings changes, enforced Deno's minimum version on install, and gated old yt-dlp builds
  (pre-2025.11.12, which reject the EJS flags) behind auto-update.
- Failure hints now cover challenge-solver/signature failures and unsupported EJS flags with the
  documented versions and flags.

### Tests
- 6 new unit tests: bun version cap/deprecation, runtime union, usable-value checking, EJS flag
  version gating, remote-component args, download args (76 tests total).

## [3.4.0] - 2026-12-31

### Added — automatic setup (ready to use)
- New `services/runtime.rs` follows the official yt-dlp documentation: `--js-runtimes RUNTIME[:PATH]`
  is repeatable, priority is `deno`, `node`, `quickjs`, `bun`, only `deno` is enabled by default,
  and `--no-js-runtimes` precedes any custom runtime so lower-priority runtimes are really used.
  Minimum versions match `yt_dlp/utils/_jsruntime.py` (deno 2.3.0, node 22.0.0, quickjs 2023.12.9,
  bun 1.2.11).
- On startup a background pass installs the official standalone yt-dlp build when it is missing or
  older than 30 days (bundles `yt-dlp-ejs`), detects JS runtimes on `PATH` and in common locations,
  installs Deno from its official release zip into the app tools directory when none is usable,
  detects installed browsers and applies the detected runtime to every download/metadata request.
- Browser detection covers every `--cookies-from-browser` value in the docs: brave, chrome,
  chromium, edge, firefox, opera, safari, vivaldi, whale (binaries, profile dirs and OS-specific
  install locations).
- `FormatExtractor` now receives the same JS runtime, cookies and proxy flags as downloads, so
  **Load formats** and playlist extraction work on sites that need EJS or a signed-in session.
- **Settings → Quick setup** shows detection status chips, a one-click **Detect & fix
  automatically** button, one-click **Install / update yt-dlp**, and detected-only JS runtime and
  browser cookie dropdowns (plus a custom value field). Failure dialogs gained **Fix automatically**
  and **Open settings**; the fix enables cookies from a detected browser on 403/sign-in errors and
  retries the download.

### Added — companion browser extension
- New `extension/` ships Manifest V3 builds for Chromium (Chrome, Edge, Brave, Vivaldi, Opera) and
  Firefox 115+. Toolbar popup sends the current page as Video/Audio, right-click menus send a page or
  link, and an options page configures the local port and optional token.
- `services/bridge.rs` serves a loopback-only HTTP endpoint on `127.0.0.1:17836` (`/ping`,
  `/download`, CORS + private-network preflight), validates URLs with the app's `is_valid_url`,
  supports `STREAMNEST_EXTENSION_PORT` / `STREAMNEST_EXTENSION_TOKEN`, and forwards links into the
  app's event loop. No native-messaging host registration is needed.
- The app embeds and copies both ready-to-load extension folders into its state directory, and
  release builds publish `streamnest-extension-chromium.zip` / `streamnest-extension-firefox.zip`.

### Tests
- 14 new unit tests: runtime version parsing/minimums/flag syntax, browser key coverage, Deno release
  URL, yt-dlp argument ordering, extension request parsing and CORS responses (70 tests total).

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
