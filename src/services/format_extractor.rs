use std::process::Stdio;

use serde_json::Value;

use crate::services::runtime;
use crate::services::ytdlp::YtDlp;
use crate::state::DownloadMode;

#[derive(Clone, Debug, PartialEq)]
pub struct QualityOption {
    pub label: String,
    pub value: String,
    #[allow(dead_code)]
    pub height: Option<u32>,
    pub filesize: Option<u64>,
}

impl QualityOption {
    pub fn best() -> Self {
        Self {
            label: "Best".to_string(),
            value: "best".to_string(),
            height: None,
            filesize: None,
        }
    }

    pub fn worst() -> Self {
        Self {
            label: "Worst".to_string(),
            value: "worst".to_string(),
            height: None,
            filesize: None,
        }
    }
}

/// yt-dlp JSON plus any non-fatal adjustment made while fetching it.
struct DumpOutcome {
    info: Value,
    notice: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MediaInfo {
    /// Non-fatal warning (e.g. browser cookies had to be skipped).
    pub notice: Option<String>,
    pub title: String,
    /// Extractor id, used as a fallback when the title cannot form a usable file name.
    pub id: String,
    pub thumbnail: String,
    pub uploader: String,
    pub duration: Option<u64>,
    pub is_playlist: bool,
    pub options: Vec<QualityOption>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaylistEntry {
    pub index: u32,
    pub title: String,
    pub url: String,
    pub duration: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct PlaylistInfo {
    /// Non-fatal warning (e.g. browser cookies had to be skipped).
    pub notice: Option<String>,
    pub title: String,
    pub entries: Vec<PlaylistEntry>,
    pub options: Vec<QualityOption>,
}

/// Extracts media metadata and available quality options through the yt-dlp CLI.
#[derive(Clone, Debug)]
pub struct FormatExtractor {
    ytdlp: YtDlp,
    /// Environment flags (JS runtime, cookies, proxy) shared with downloads.
    env_args: Vec<String>,
}

impl FormatExtractor {
    pub fn new(ytdlp: YtDlp) -> Self {
        Self {
            ytdlp,
            env_args: Vec::new(),
        }
    }

    /// Points the extractor at a freshly located yt-dlp binary.
    pub fn set_ytdlp(&mut self, ytdlp: YtDlp) {
        self.ytdlp = ytdlp;
    }

    /// Refreshes the flags every metadata/playlist dump runs with.
    pub fn set_env_args(&mut self, args: Vec<String>) {
        self.env_args = args;
    }

    /// Metadata dump with a documented cookies-free retry: a broken GNOME keyring or missing
    /// `secretstorage` module must not stop `--dump-single-json` from returning the formats.
    fn dump_json(&self, url: &str, extra: &[&str]) -> Result<DumpOutcome, String> {
        match self.run_dump(url, extra, false, false) {
            Ok(info) => Ok(DumpOutcome { info, notice: None }),
            Err(message) if runtime::is_cookie_failure(&message) => self
                .run_dump(url, extra, true, false)
                .or_else(|retry_error| {
                    // A legacy build can fail the normal cookies-free retry too, because
                    // --no-cookies-from-browser only exists in newer yt-dlp releases.
                    if is_unsupported_option(&retry_error) {
                        self.run_dump(url, extra, true, true)
                    } else {
                        Err(retry_error)
                    }
                })
                .map(|info| DumpOutcome {
                    info,
                    notice: Some(
                        "Browser cookies could not be loaded; metadata was fetched with \
                         --no-cookies-from-browser and --no-cookies. Press \
                         \"Detect & fix automatically\" to install Python's secretstorage module, \
                         choose a documented keyring, or turn browser cookies off in Quick setup."
                            .to_string(),
                    ),
                }),
            // Windows machines often have an old distro/PyPI yt-dlp on PATH. Those builds reject
            // --js-runtimes / --remote-components / --no-cookies-from-browser, so retry with only
            // universally supported flags instead of failing with "Format extraction failed".
            Err(message) if is_unsupported_option(&message) => self
                .run_dump(url, extra, true, true)
                .map(|info| DumpOutcome {
                    info,
                    notice: Some(
                        "Your yt-dlp build is too old for the external JS runtime flags (added in \
                         2025.11.12); formats were loaded with compatible flags. Press \
                         \"Install / update yt-dlp\" in Settings -> Quick setup for the current \
                         standalone build."
                            .to_string(),
                    ),
                }),
            Err(message) => Err(message),
        }
    }

    /// `compat` omits every post-2025.11.12 flag so a legacy yt-dlp can still dump metadata.
    fn run_dump(
        &self,
        url: &str,
        extra: &[&str],
        no_cookies: bool,
        compat: bool,
    ) -> Result<Value, String> {
        if !self.ytdlp.is_available() {
            return Err(self.ytdlp.missing_message());
        }

        let mut command = self.ytdlp.command();
        command
            .args([
                "--dump-single-json",
                "--skip-download",
                "--no-color",
                "--no-warnings",
            ])
            .args(extra);
        if !compat {
            command.args(&self.env_args);
        }
        // `--no-*` options override earlier ones, exactly as yt-dlp's optparse does. A legacy
        // build only gets the universally supported --no-cookies.
        if compat {
            command.arg("--no-cookies");
        } else if no_cookies {
            command.args(["--no-cookies-from-browser", "--no-cookies"]);
        }
        command
            .arg(url)
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .stdout(Stdio::piped());

        let output = command
            .output()
            .map_err(|err| format!("Unable to start yt-dlp: {err}"))?;
        if !output.status.success() {
            return Err(error_detail(&String::from_utf8_lossy(&output.stderr)));
        }

        serde_json::from_slice::<Value>(&output.stdout)
            .map_err(|err| format!("Unable to parse yt-dlp metadata: {err}"))
    }

    pub fn extract(&self, url: &str) -> Result<MediaInfo, String> {
        let outcome = self.dump_json(url, &[])?;
        let info = outcome.info;
        let is_playlist = is_playlist_json(&info);

        let source = if is_playlist {
            first_entry(&info).unwrap_or(&info)
        } else {
            &info
        };

        Ok(MediaInfo {
            notice: outcome.notice,
            title: string_field(&info, "title")
                .filter(|value| !value.is_empty())
                .or_else(|| string_field(source, "title"))
                .unwrap_or_else(|| "Untitled".to_string()),
            id: string_field(source, "id")
                .filter(|value| !value.is_empty())
                .or_else(|| string_field(&info, "id"))
                .unwrap_or_default(),
            thumbnail: string_field(source, "thumbnail")
                .filter(|value| !value.is_empty())
                .or_else(|| string_field(&info, "thumbnail"))
                .unwrap_or_default(),
            uploader: string_field(source, "uploader")
                .or_else(|| string_field(source, "channel"))
                .or_else(|| string_field(&info, "uploader"))
                .unwrap_or_default(),
            duration: numeric_field(source, "duration")
                .or_else(|| numeric_field(&info, "duration")),
            is_playlist,
            options: Self::build_quality_options(source),
        })
    }

    pub fn extract_playlist(
        &self,
        url: &str,
        items_expr: Option<&str>,
    ) -> Result<PlaylistInfo, String> {
        let mut extra: Vec<&str> = vec!["--flat-playlist"];
        if let Some(expr) = items_expr {
            if !expr.is_empty() {
                extra.push("--playlist-items");
                extra.push(expr);
            }
        }

        let outcome = self.dump_json(url, &extra)?;
        let info = outcome.info;
        let entries_json = info
            .get("entries")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let mut entries: Vec<PlaylistEntry> = Vec::new();
        let mut first_entry_source: Option<Value> = None;

        for (offset, item) in entries_json.iter().enumerate() {
            let Some(object) = item.as_object() else {
                continue;
            };
            let Some(mut item_url) = object
                .get("webpage_url")
                .and_then(Value::as_str)
                .or_else(|| object.get("url").and_then(Value::as_str))
                .map(str::to_string)
            else {
                continue;
            };
            if item_url.is_empty() {
                continue;
            }
            if !item_url.starts_with("http") {
                item_url = format!("https://www.youtube.com/watch?v={item_url}");
            }

            let fallback_index = (offset + 1) as u32;
            let index = object
                .get("playlist_index")
                .and_then(Value::as_u64)
                .map(|value| value as u32)
                .unwrap_or(fallback_index);

            entries.push(PlaylistEntry {
                index,
                title: object
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("Item {fallback_index}")),
                url: item_url,
                duration: object.get("duration").and_then(Value::as_u64),
            });

            if first_entry_source.is_none() {
                first_entry_source = Some(item.clone());
            }
        }

        let source_for_options = first_entry_source.as_ref().unwrap_or(&info);

        Ok(PlaylistInfo {
            notice: outcome.notice,
            title: string_field(&info, "title")
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "Playlist".to_string()),
            entries,
            options: Self::build_quality_options(source_for_options),
        })
    }

    /// Builds the quality dropdown contents: Best, Worst, then resolutions ascending.
    pub fn build_quality_options(info: &Value) -> Vec<QualityOption> {
        let mut options = vec![QualityOption::best(), QualityOption::worst()];
        let mut height_to_size: Vec<(u32, u64)> = Vec::new();

        let formats = info
            .get("formats")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for format in formats {
            let Some(object) = format.as_object() else {
                continue;
            };
            if object.get("vcodec").and_then(Value::as_str) == Some("none") {
                continue;
            }
            let Some(height) = object
                .get("height")
                .and_then(Value::as_u64)
                .map(|value| value as u32)
            else {
                continue;
            };
            if height < 144 {
                continue;
            }
            let filesize = object
                .get("filesize")
                .and_then(Value::as_u64)
                .or_else(|| object.get("filesize_approx").and_then(Value::as_u64));

            match height_to_size
                .iter_mut()
                .find(|(existing, _)| *existing == height)
            {
                Some((_, current)) => {
                    let candidate = filesize.unwrap_or(0);
                    if candidate > *current {
                        *current = candidate;
                    }
                }
                None => height_to_size.push((height, filesize.unwrap_or(0))),
            }
        }

        height_to_size.sort_by_key(|(height, _)| *height);

        for (height, filesize) in height_to_size {
            options.push(QualityOption {
                label: format!("{height}p"),
                value: format!("h{height}"),
                height: Some(height),
                filesize: if filesize > 0 { Some(filesize) } else { None },
            });
        }

        options
    }

    /// Maps a UI quality selection to a yt-dlp format selector.
    pub fn resolve_format_selector(quality: &str, mode: DownloadMode) -> String {
        if mode.is_audio() {
            return "bestaudio/best".to_string();
        }
        match quality {
            "worst" => "worst".to_string(),
            "best" => "bestvideo*+bestaudio/best".to_string(),
            value
                if value
                    .strip_prefix('h')
                    .map(|rest| !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit()))
                    == Some(true) =>
            {
                let height: u32 = value.trim_start_matches('h').parse().unwrap_or(0);
                format!(
                    "bestvideo[height<={height}]+bestaudio/best[height<={height}]/best[height<={height}]"
                )
            }
            _ => "bestvideo*+bestaudio/best".to_string(),
        }
    }

    /// Validates and normalizes a playlist range like `1-5` or `1,3,7-10`.
    pub fn normalize_playlist_range(expr: &str) -> Result<String, String> {
        let cleaned = expr.replace(' ', "");
        if cleaned.is_empty() {
            return Ok(String::new());
        }

        let mut normalized: Vec<String> = Vec::new();
        for token in cleaned.split(',') {
            if token.is_empty() {
                continue;
            }
            if let Some((start_str, end_str)) = token.split_once('-') {
                let invalid =
                    || "Invalid playlist range. Use values like 1-5 or 2,4,8-10.".to_string();
                if !start_str.chars().all(|ch| ch.is_ascii_digit()) || start_str.is_empty() {
                    return Err(invalid());
                }
                if !end_str.chars().all(|ch| ch.is_ascii_digit()) || end_str.is_empty() {
                    return Err(invalid());
                }
                let start: u32 = start_str.parse().map_err(|_| invalid())?;
                let end: u32 = end_str.parse().map_err(|_| invalid())?;
                if start == 0 || end == 0 || start > end {
                    return Err("Playlist range values must be positive and ascending.".to_string());
                }
                normalized.push(format!("{start}-{end}"));
            } else {
                if !token.chars().all(|ch| ch.is_ascii_digit()) {
                    return Err(
                        "Invalid playlist range. Use values like 1-5 or 2,4,8-10.".to_string()
                    );
                }
                let value: u32 = token.parse().map_err(|_| {
                    "Invalid playlist range. Use values like 1-5 or 2,4,8-10.".to_string()
                })?;
                if value == 0 {
                    return Err("Playlist range values must be positive.".to_string());
                }
                normalized.push(value.to_string());
            }
        }

        Ok(normalized.join(","))
    }
}

/// argparse-style rejection from an older yt-dlp build (common on Windows PATH installs).
fn is_unsupported_option(message: &str) -> bool {
    let text = message.to_ascii_lowercase();
    text.contains("no such option")
        || text.contains("unrecognized arguments")
        || text.contains("unknown option")
}

/// Picks the actual ERROR (or cookie warning) from yt-dlp stderr instead of a noisy last line.
fn error_detail(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines
        .iter()
        .rev()
        .find(|line| line.to_ascii_lowercase().starts_with("error:"))
        .or_else(|| {
            lines
                .iter()
                .rev()
                .find(|line| runtime::is_cookie_failure(line))
        })
        .or_else(|| lines.last())
        .map(|line| (*line).to_string())
        .unwrap_or_else(|| "yt-dlp exited with an error".to_string())
}

fn string_field(info: &Value, key: &str) -> Option<String> {
    info.get(key).and_then(Value::as_str).map(str::to_string)
}

fn numeric_field(info: &Value, key: &str) -> Option<u64> {
    let value = info.get(key)?;
    value
        .as_u64()
        .or_else(|| value.as_f64().map(|number| number as u64))
        .filter(|seconds| *seconds > 0)
}

fn is_playlist_json(info: &Value) -> bool {
    let typed_playlist = info.get("_type").and_then(Value::as_str) == Some("playlist");
    let has_entries = info
        .get("entries")
        .and_then(Value::as_array)
        .map(|entries| !entries.is_empty())
        .unwrap_or(false);
    typed_playlist || has_entries
}

fn first_entry(info: &Value) -> Option<&Value> {
    info.get("entries")
        .and_then(Value::as_array)
        .and_then(|entries| entries.iter().find(|entry| !entry.is_null()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_detail_prefers_the_real_error_line() {
        let stderr = "Extracting cookies from chrome\nERROR: secretstorage not available as the `secretstorage` module is not installed. Please install by running `python3 -m pip install secretstorage`\nWARNING: failed to decrypt cookie (AES-CBC)\n";
        let detail = error_detail(stderr);
        assert!(detail.starts_with("ERROR: secretstorage"));
        assert!(runtime::is_cookie_failure(&detail));
        assert_eq!(error_detail(""), "yt-dlp exited with an error");
    }

    #[test]
    fn detects_old_ytdlp_option_rejections() {
        assert!(is_unsupported_option(
            "yt-dlp: error: unrecognized arguments: --js-runtimes deno"
        ));
        assert!(is_unsupported_option(
            "ERROR: no such option: --remote-components"
        ));
        assert!(is_unsupported_option(
            "yt-dlp: error: unknown option --no-cookies-from-browser"
        ));
        assert!(!is_unsupported_option("ERROR: HTTP Error 403: Forbidden"));
        assert!(!is_unsupported_option("ERROR: Unsupported URL"));
        // The argparse banner has no "ERROR:" prefix, so error_detail must fall through to it.
        let stderr = "usage: yt-dlp [OPTIONS] URL [URL...]\nyt-dlp: error: unrecognized arguments: --js-runtimes deno\n";
        assert!(is_unsupported_option(&error_detail(stderr)));
    }

    #[test]
    fn resolves_quality_selectors() {
        assert_eq!(
            FormatExtractor::resolve_format_selector("best", DownloadMode::Video),
            "bestvideo*+bestaudio/best"
        );
        assert_eq!(
            FormatExtractor::resolve_format_selector("worst", DownloadMode::Video),
            "worst"
        );
        assert_eq!(
            FormatExtractor::resolve_format_selector("h720", DownloadMode::Video),
            "bestvideo[height<=720]+bestaudio/best[height<=720]/best[height<=720]"
        );
        assert_eq!(
            FormatExtractor::resolve_format_selector("h720", DownloadMode::Audio),
            "bestaudio/best"
        );
        assert_eq!(
            FormatExtractor::resolve_format_selector("unknown", DownloadMode::Playlist),
            "bestvideo*+bestaudio/best"
        );
    }

    #[test]
    fn normalizes_playlist_ranges() {
        assert_eq!(FormatExtractor::normalize_playlist_range("").unwrap(), "");
        assert_eq!(
            FormatExtractor::normalize_playlist_range(" 1 - 5 ").unwrap(),
            "1-5"
        );
        assert_eq!(
            FormatExtractor::normalize_playlist_range("1,3,7-10").unwrap(),
            "1,3,7-10"
        );
        assert!(FormatExtractor::normalize_playlist_range("5-1").is_err());
        assert!(FormatExtractor::normalize_playlist_range("a-b").is_err());
        assert!(FormatExtractor::normalize_playlist_range("0").is_err());
    }

    #[test]
    fn builds_quality_options_from_formats() {
        let info: Value = serde_json::from_str(
            r#"{
                "title": "Demo",
                "formats": [
                    {"vcodec": "none", "height": null, "filesize": 1000},
                    {"vcodec": "avc1", "height": 360, "filesize": 100},
                    {"vcodec": "avc1", "height": 360, "filesize": 400},
                    {"vcodec": "avc1", "height": 1080, "filesize_approx": 9000},
                    {"vcodec": "avc1", "height": 144, "filesize": 50}
                ]
            }"#,
        )
        .expect("valid json");

        let options = FormatExtractor::build_quality_options(&info);
        let values: Vec<&str> = options.iter().map(|option| option.value.as_str()).collect();
        assert_eq!(values, vec!["best", "worst", "h144", "h360", "h1080"]);
        assert_eq!(options[3].filesize, Some(400));
    }

    #[test]
    fn reads_preview_metadata_from_json() {
        let info: Value = serde_json::from_str(
            r#"{"title": "Demo", "duration": 254.7, "uploader": "Studio", "channel": "Fallback"}"#,
        )
        .expect("valid json");
        assert_eq!(numeric_field(&info, "duration"), Some(254));
        assert_eq!(string_field(&info, "uploader").as_deref(), Some("Studio"));
        assert_eq!(numeric_field(&info, "missing"), None);
    }

    #[test]
    fn parses_playlist_payload() {
        let info: Value = serde_json::from_str(
            r#"{
                "title": "My playlist",
                "entries": [
                    {"webpage_url": "https://www.youtube.com/watch?v=abc", "playlist_index": 1, "title": "One", "duration": 30},
                    {"url": "xyz123", "title": "Two"}
                ]
            }"#,
        )
        .expect("valid json");

        assert!(is_playlist_json(&info));
        let first = first_entry(&info).expect("entry");
        assert_eq!(string_field(first, "title").as_deref(), Some("One"));
    }
}
