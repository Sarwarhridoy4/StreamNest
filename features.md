# StreamNest features

Status of yt-dlp capabilities in the pure-Rust implementation (v3.5.0).
✅ implemented · ⬜ planned

## Downloads

| Feature | yt-dlp flag(s) | Where | Status |
| --- | --- | --- | --- |
| Video download with merges | `-f`, `--merge-output-format mp4`, `--remux-video mp4` | `services/downloader.rs` | ✅ |
| Audio extraction to MP3 | `--extract-audio --audio-format mp3 --audio-quality 192K` | `services/downloader.rs` | ✅ |
| Quality selection | `-f bestvideo[height<=N]+bestaudio` | `format_extractor.rs` | ✅ |
| Metadata embedding | `--embed-metadata` | `services/downloader.rs` | ✅ |
| Retries / resume / Unicode-safe filenames | `--retries 5 --continue --windows-filenames --trim-filenames 60/120` (no `--restrict-filenames`), UTF-8 byte-capped stems | `services/downloader.rs`, `utils/filenames.rs` | ✅ |
| Sequential queue | internal | `services/downloader.rs` | ✅ |
| Cancel running job + clear queue | process kill | `services/downloader.rs` | ✅ |

## Playlists

| Feature | yt-dlp flag(s) | Status |
| --- | --- | --- |
| Playlist metadata (flat) | `--flat-playlist` | ✅ |
| Range expression (`1-5`, `1,3,7-10`) | `--playlist-items` | ✅ |
| Per-item checkboxes / select all / clear | `--playlist-items` | ✅ |
| Start/end indices | `--playlist-start`, `--playlist-end` | ✅ |
| Skip unavailable, no abort on error | `--ignore-errors --skip-unavailable --no-abort-on-error` | ✅ |
| Reverse / random order | `--playlist-reverse`, `--playlist-random` | ✅ |
| Max downloads | `--max-downloads` | ✅ |

## Post-processing

| Feature | yt-dlp flag(s) | Status |
| --- | --- | --- |
| Subtitles write | `--write-subs`, `--sub-langs` | ✅ |
| Subtitle conversion | `--convert-subs srt/vtt/ttml` | ✅ |
| Subtitle embedding | `--embed-subs` | ✅ |
| Thumbnail write/convert | `--write-thumbnail`, `--convert-thumbnails` | ✅ |
| Thumbnail embedding | `--embed-thumbnail` | ✅ |
| Chapter embedding / splitting | `--embed-chapters`, `--split-chapters` | ✅ |
| Info JSON / description / annotations | `--write-info-json`, `--write-description`, `--write-annotations` | ✅ |

## Network & access

| Feature | yt-dlp flag(s) | Status |
| --- | --- | --- |
| Cookies from browser | `--cookies-from-browser` | ✅ |
| Cookies file | `--cookies` | ✅ |
| Proxy | `--proxy` | ✅ |
| Rate limit | `--limit-rate` | ✅ |
| Sleep interval / sleep requests | `--sleep-interval`, `--sleep-requests` | ✅ |
| User-Agent / Referer | `--user-agent`, `--referer` | ✅ |
| Socket timeout | `--socket-timeout` | ✅ |
| Geo bypass | `--geo-bypass` | ✅ |
| Download archive | `--download-archive` | ✅ |
| Format sort | `--format-sort` | ✅ |
| Verbose / no warnings | `--verbose`, `--no-warnings` | ✅ |
| Overwrite control | `--no-overwrites`, `--force-overwrites`, `--no-part` | ✅ |

## Desktop app

| Feature | Status |
| --- | --- |
| Splash + welcome screens | ✅ |
| Tabbed single/playlist/history/settings/about | ✅ |
| Live progress bar, speed, ETA, current file | ✅ |
| Toast notifications + result dialogs | ✅ |
| Encrypted history (Fernet, 50 entries) | ✅ |
| Encrypted settings with debounced writes | ✅ |
| FFmpeg detection, version check, install plans | ✅ |
| FFmpeg install log + yt-dlp log windows | ✅ |
| System/Dark/Light theme cycling | ✅ |
| In-app folder browser with path containment | ✅ |
| URL validation + size cap + sanitized filenames | ✅ |
| Thumbnail rendering in-app | ✅ (rendered 16:9 preview + duration badge) |
| Save thumbnail image to disk | ✅ (original bytes + detected extension) |
| YouTube-inspired dark/light theme | ✅ (red accent, neutral surfaces) |
| Responsive wrapping layout + dock/window icon | ✅ (width-aware cells, embedded 256 px icon) |
| Automatic runtime / browser detection and install | ✅ (deno, node, quickjs, bun; 9 browsers; auto-update yt-dlp) |
| Companion browser extension | ✅ (Chromium MV3 + Firefox MV3, loopback bridge, right-click send) |
| Live OS theme change detection | ⬜ (uses launch-time detection) |
| Portable FFmpeg binary download | ⬜ (package managers only) |
| Concurrent (parallel) downloads | ⬜ (sequential queue by design) |

## Parsing / extraction

| Feature | Status |
| --- | --- |
| Quality list from formats (144p+ deduped) | ✅ |
| File-size estimates per quality | ✅ |
| Playlist entry normalization (bare IDs → watch URLs) | ✅ |
| Progress template parsing with speed/ETA fallback | ✅ |
| Metadata precheck before download | ✅ |
