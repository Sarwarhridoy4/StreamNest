# AGENTS.md — StreamNest Project Instructions

## Project overview

**StreamNest** is a cross-platform desktop media downloader written in **Rust** with **egui/eframe**,
driving **yt-dlp** and **FFmpeg** as child processes. It supports single-media and playlist downloads,
quality selection, MP3 extraction, playlist range/item selection, live progress + speed + ETA,
guided FFmpeg installation, Fernet-encrypted history/settings, and System/Dark/Light themes.

**Author:** Sarwar Hossain (Sarwarhridoy4)
**Repo:** https://github.com/Sarwarhridoy4/StreamNest
**Current version:** 3.7.0
**MSRV:** Rust 1.88

The project is **100% Rust**: no Python code, no Python interpreter dependency, no interpreter-based
package management. The only external tools are the standalone `yt-dlp` binary and `ffmpeg`. Do not add
Python (or any interpreter-based) dependencies; if yt-dlp is missing, the app downloads the official
standalone binary into `<state dir>/tools/`.

---

## Repository layout

```
StreamNest/
├── build.rs                    # Windows icon resource (rc.exe, MSVC)
├── Cargo.toml                  # deps: eframe/egui 0.29, serde, serde_json, fernet, dirs, chrono, image
├── src/
│   ├── main.rs                 # eframe bootstrap (window size, icon, Windows GUI subsystem)
│   ├── app/mod.rs              # StreamNestApp, AppEvent, tabs, theme switch, event pump, toasts
│   ├── app/actions.rs          # all user actions: downloads, formats, playlist, history, ffmpeg, folders
│   ├── ui/                     # immediate-mode views + shared widgets + dialogs
│   ├── services/downloader.rs  # DownloadRequest → argv, worker thread, queue, cancel, progress parser
│   ├── services/format_extractor.rs
│   ├── services/ffmpeg.rs      # detection, version, install plan, sudo execution
│   ├── services/ytdlp.rs       # discovery, --version, self-update + standalone download
│   ├── services/thumbnail.rs   # argv-only fetch, PNG/JPEG decode, resize, URL normalization
│   ├── state.rs                # AppState, Settings, HistoryEntry, DownloadMode/Context, ThemeMode
│   ├── theme.rs                # palette + egui Visuals + card frame
│   ├── platform.rs             # OS family, which(), hidden-console command(), open folder/URL
│   └── utils/                  # validators, file_manager, secure_store, history_store, settings_store
├── assets/                     # icons (embedded with include_bytes!)
├── packaging/                  # desktop entry, AppImage/deb scripts, RPM spec, WiX source
└── .github/workflows/          # ci.yml (fmt/clippy/test) + release.yml (AppImage, deb, rpm, msi)
```

---

## Architecture

```
main.rs ──► StreamNestApp (app/mod.rs)
              ├─ AppEvent channel  ◄── worker threads (formats, playlist, ffmpeg install, yt-dlp update)
              ├─ DownloadEvent channel ◄── DownloaderService worker thread
              ├─ ui/* views (immediate mode, mutate app state directly)
              ├─ services/* (no UI types, no global state)
              └─ utils/* (pure helpers + encrypted persistence)
```

**Key principles**

- **Threads + channels only.** Background work never touches UI state; it sends `AppEvent` /
  `DownloadEvent` values and the UI drains them in `pump_events`.
- **Immediate mode.** Views are plain functions `fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui)`.
  No retained widget tree, no widget handles.
- **Services are UI-free.** `services/*` may spawn processes but must not import `egui` or `app`.
- **No shells.** Always build `Vec<String>` argv and use `Command`. Never concatenate command strings.
- **Security first.** All user URLs go through `utils::validators::is_valid_url`; all save paths go
  through `utils::file_manager::resolve_download_directory`; every persisted byte is Fernet-encrypted.
- **Settings are typed.** `state::Settings` is the single source of truth; its serde field names are the
  stable on-disk contract and must not be renamed without a migration.

---

## How to run / develop

```bash
cargo run                        # debug build + run
cargo test                       # unit tests
cargo fmt                        # format
cargo clippy --all-targets -- -D warnings
./scripts/build_linux_packages.sh   # release binary + .desktop + tar.gz in dist/
```

Prerequisites for running: `yt-dlp` and `ffmpeg` on `PATH` (or `STREAMNEST_YTDLP`).

---

## Coding conventions

- `cargo fmt` clean, `cargo clippy --all-targets -- -D warnings` clean.
- No comments unless they explain a non-obvious decision (security checks, debounce, threading).
- Public items get doc comments only where behaviour is not obvious from the signature.
- Prefer `Result<T, String>` for user-facing errors — the message is shown in toasts/status lines.
- Keep `DownloadRequest` → argv mapping in one place (`DownloadRequest::build_args`) and extend tests there.
- 140-column soft limit, 4-space indent, module-per-concern.
- All strings shown to the user are plain ASCII-friendly English.

---

## How to add a yt-dlp option

1. Add the field to `state::Settings` (`#[serde(default)]` covers old payloads) and to `Settings::default`.
2. Add the same field to `services::downloader::DownloadRequest` + its `Default` impl.
3. Map it to a CLI flag inside `DownloadRequest::build_args` (use `push_opt` for optional strings).
4. Pass it through `StreamNestApp::build_request` in `app/actions.rs`.
5. Expose a control in `ui/settings.rs` (checkbox/combo → mutate settings directly; text → add a
   `TextBuffers` field and parse it in `sync_settings_from_buffers`).
6. Add/extend a unit test in `services/downloader.rs` asserting the argv contains the flag.
7. Update `features.md` and `changelog.md`.

## How to add a UI surface

1. Create `src/ui/<name>.rs` exposing `pub fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui)`.
2. Register it in `src/ui/mod.rs` and dispatch from `StreamNestApp::update` (or a tab in `Tab`).
3. Use the shared widgets (`ui::card`, `ui::section`, `ui::labeled`, `ui::primary_button`, `ui::chip`).

---

## Testing

Unit tests live beside the code (`#[cfg(test)] mod tests`). They must not spawn network calls, open
windows, or depend on `yt-dlp`/`ffmpeg` being installed. Cover:

- `utils::validators` — URL acceptance/rejection matrix
- `utils::file_manager` — formatting, size cap, path resolution
- `utils::secure_store` — encrypt/decrypt round-trip in a temp dir
- `services::format_extractor` — selectors, ranges, quality options
- `services::downloader` — argv building, progress parsing, speed fallback
- `services::ffmpeg` — version parsing, password validation
- `services::thumbnail` — URL normalization/safety, PNG/JPEG decoding, downscaling, extension detection
- `utils::file_manager` — `format_duration` clock formatting

---

## Git workflow

- Default branch: `production`
- Branch feature work from the current work branch; open PRs against `production`
- Do not commit unless the user asks
- Releases are cut by pushing a `v*` tag; the release workflow builds every package

---

## Known limitations

- Thumbnail previews use `curl`/`wget` for transport and the `image` crate for PNG/JPEG decoding; webp and other formats show a graceful "Preview unavailable" state.
- `System` theme uses the OS theme detected at launch; live OS theme changes are not observed.
- Automatic FFmpeg install supports package managers only; no portable-binary download.
