use std::path::{Path, PathBuf};

use crate::app::{
    parse_optional_float, parse_positive_int, AppEvent, FolderPicker, LogKind, ResultDialog,
    StreamNestApp, Tab,
};
use crate::services::bridge;
use crate::services::downloader::{
    DownloadEvent, DownloadRequest, DownloadResult, Job, ProgressInfo, ProgressStatus,
};
use crate::services::ffmpeg::{self, InstallStep};
use crate::services::format_extractor::{FormatExtractor, MediaInfo, PlaylistInfo, QualityOption};
use crate::services::runtime::{self, SetupReport};
use crate::services::thumbnail;
use crate::services::ytdlp::YtDlp;
use crate::state::{
    detect_platform_label, new_entry_id, utc_timestamp, DownloadContext, DownloadMode,
    HistoryEntry, Settings,
};
use crate::theme;
use crate::utils::file_manager::{
    ensure_download_directory, format_eta, format_speed, resolve_download_directory,
};
use crate::utils::filenames;
use crate::utils::validators::is_valid_url;

/// True when recent yt-dlp log lines report an actual cookie/keyring error or warning.
fn cookie_failure_in_log(lines: &[String]) -> bool {
    lines.iter().rev().take(120).any(|line| {
        let lower = line.to_ascii_lowercase();
        (lower.contains("error:") || lower.contains("warning:"))
            && runtime::is_cookie_failure(&lower)
    })
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

impl StreamNestApp {
    // ---------------------------------------------------------------- formats

    pub fn request_formats(&mut self) {
        if !self.ensure_runtime_ready(DownloadContext::Single) {
            return;
        }
        self.state.url = self.text.media_url.trim().to_string();
        if !is_valid_url(&self.state.url) {
            self.set_status("Invalid URL. Please enter a valid link.");
            self.show_toast("Invalid URL.", theme::ERROR);
            return;
        }
        if self.state.is_fetching_formats {
            return;
        }

        self.state.is_fetching_formats = true;
        self.set_status("Fetching formats...");

        let extractor = self.extractor.clone();
        let tx = self.tx.clone();
        let url = self.state.url.clone();
        std::thread::spawn(move || {
            let result = extractor.extract(&url);
            let _ = tx.send(AppEvent::Formats(result));
        });
    }

    pub fn handle_formats(&mut self, result: Result<MediaInfo, String>) {
        self.state.is_fetching_formats = false;
        match result {
            Ok(info) => {
                if let Some(notice) = &info.notice {
                    self.push_ytdlp_log(format!("COOKIES: {notice}"));
                    self.show_toast(
                        "Browser cookies were unavailable; formats loaded without them.",
                        theme::WARNING,
                    );
                }
                self.state.media_title = info.title;
                self.state.media_id = info.id;
                self.state.thumbnail_url = info.thumbnail;
                self.state.media_uploader = info.uploader;
                self.state.media_duration = info.duration;
                self.media.is_playlist = info.is_playlist;
                self.media.quality_options = info.options;
                if !self
                    .media
                    .quality_options
                    .iter()
                    .any(|option| option.value == self.state.quality)
                {
                    self.state.quality = "best".to_string();
                }
                self.update_estimated_size();
                self.set_status("Formats loaded");
                self.show_toast("Formats loaded successfully.", theme::SUCCESS);
                self.request_thumbnail(self.state.thumbnail_url.clone());
            }
            Err(message) => {
                // Surface the real yt-dlp error (including Windows-specific option/startup
                // failures) instead of only a generic toast.
                self.push_ytdlp_log(format!("ERROR: {message}"));
                let hint = self.diagnose_failure();
                let body = match hint {
                    Some(hint) => format!("{message}\n\n{hint}"),
                    None => message.clone(),
                };
                self.view.result_dialog = Some(ResultDialog {
                    title: "Format extraction failed".to_string(),
                    message: body,
                    fix_for: None,
                });
                self.set_status(format!("Format extraction failed: {message}"));
                self.show_toast(
                    "Format extraction failed - see the error dialog.",
                    theme::ERROR,
                );
            }
        }
    }

    /// Clears metadata when the URL changes so a stale preview is never shown.
    pub fn reset_media_preview(&mut self) {
        self.state.media_title.clear();
        self.state.media_id.clear();
        self.state.thumbnail_url.clear();
        self.state.media_uploader.clear();
        self.state.media_duration = None;
        self.state.estimated_size_text.clear();
        self.state.quality = "best".to_string();
        self.media.is_playlist = false;
        self.media.quality_options = vec![QualityOption::best(), QualityOption::worst()];
        self.request_thumbnail(String::new());
    }

    // -------------------------------------------------------------- thumbnail

    /// Loads the preview image on a worker thread; the UI drains the result as a texture.
    pub fn request_thumbnail(&mut self, url: String) {
        self.thumbnail.texture = None;
        self.thumbnail.bytes = None;
        self.thumbnail.error = None;
        self.thumbnail.url = url.clone();
        self.thumbnail.loading = !url.is_empty();
        if url.is_empty() {
            return;
        }

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = thumbnail::load(&url);
            let _ = tx.send(AppEvent::Thumbnail { url, result });
        });
    }

    /// Saves the original preview bytes next to the downloaded media.
    pub fn save_thumbnail(&mut self) {
        let Some(bytes) = self.thumbnail.bytes.clone() else {
            self.show_toast("No thumbnail is available to save yet.", theme::WARNING);
            return;
        };

        let directory = ensure_download_directory(Some(self.state.save_directory.as_str()));
        // Same Unicode-safe stem as the download's `--output`: the thumbnail sits next to the
        // video under the title, with the media id as fallback for unusable titles.
        let fallback = if self.state.media_id.is_empty() {
            "streamnest-thumbnail"
        } else {
            self.state.media_id.as_str()
        };
        let stem = filenames::title_stem(&self.state.media_title, Some(fallback));
        let extension = thumbnail::extension(&bytes);
        let target = directory.join(format!("{stem}.{extension}"));

        match std::fs::write(&target, &bytes) {
            Ok(()) => {
                let message = format!("Thumbnail saved to {}", target.display());
                self.set_status(message);
                self.show_toast("Thumbnail saved.", theme::SUCCESS);
            }
            Err(error) => {
                let message = format!("Could not save thumbnail: {error}");
                self.set_status(message.clone());
                self.show_toast(message, theme::ERROR);
            }
        }
    }

    pub fn open_thumbnail_in_browser(&mut self) {
        let url = self.thumbnail.url.clone();
        if url.is_empty() {
            return;
        }
        open_url_logged(self, &url);
    }

    // --------------------------------------------------------------- playlist

    pub fn request_playlist(&mut self) {
        if !self.ensure_runtime_ready(DownloadContext::Playlist) {
            return;
        }
        let url = self.playlist.url.trim().to_string();
        if !is_valid_url(&url) {
            self.set_playlist_status("Invalid playlist URL.");
            self.show_toast("Invalid playlist URL.", theme::ERROR);
            return;
        }
        let range = match FormatExtractor::normalize_playlist_range(&self.playlist.range) {
            Ok(range) => range,
            Err(message) => {
                self.set_playlist_status(message.clone());
                self.show_toast(message, theme::ERROR);
                return;
            }
        };
        if self.playlist.loading {
            return;
        }

        self.playlist.loading = true;
        self.set_playlist_status("Loading playlist and formats...");
        self.show_toast("Loading playlist...", theme::INFO);

        let extractor = self.extractor.clone();
        let tx = self.tx.clone();
        let items = if range.is_empty() { None } else { Some(range) };
        std::thread::spawn(move || {
            let result = extractor.extract_playlist(&url, items.as_deref());
            let _ = tx.send(AppEvent::Playlist(result));
        });
    }

    pub fn handle_playlist(&mut self, result: Result<PlaylistInfo, String>) {
        self.playlist.loading = false;
        match result {
            Ok(info) => {
                if let Some(notice) = &info.notice {
                    self.push_ytdlp_log(format!("COOKIES: {notice}"));
                    self.show_toast(
                        "Browser cookies were unavailable; playlist loaded without them.",
                        theme::WARNING,
                    );
                }
                self.playlist.selected = info.entries.iter().map(|entry| entry.index).collect();
                self.playlist.entries = info.entries;
                if !info.options.is_empty() {
                    self.playlist.quality_options = info.options;
                }
                if !self
                    .playlist
                    .quality_options
                    .iter()
                    .any(|option| option.value == self.playlist.quality)
                {
                    self.playlist.quality = "best".to_string();
                }
                self.set_playlist_status(format!(
                    "Loaded {} item(s) from '{}'.",
                    self.playlist.entries.len(),
                    info.title
                ));
                self.show_toast(
                    format!("Playlist loaded: {} item(s).", self.playlist.entries.len()),
                    theme::SUCCESS,
                );
            }
            Err(message) => {
                self.set_playlist_status(format!("Playlist load failed: {message}"));
                self.show_toast("Playlist load failed.", theme::ERROR);
            }
        }
    }

    pub fn select_all_playlist_items(&mut self) {
        self.playlist.selected = self
            .playlist
            .entries
            .iter()
            .map(|entry| entry.index)
            .collect();
        let count = self.playlist.selected.len();
        self.set_playlist_status(format!("Selected {count} item(s)."));
    }

    pub fn clear_playlist_selection(&mut self) {
        self.playlist.selected.clear();
        self.set_playlist_status("Selection cleared.");
    }

    // -------------------------------------------------------------- downloads

    fn build_request(
        &self,
        url: String,
        mode: DownloadMode,
        quality: String,
        save_dir: PathBuf,
        playlist_items: Option<String>,
    ) -> DownloadRequest {
        let settings = &self.state.settings;
        DownloadRequest {
            url,
            mode,
            quality,
            save_dir,
            playlist_items,
            subtitles: settings.subtitles_enabled,
            embed_subtitles: settings.embed_subtitles,
            subtitles_langs: non_empty(&settings.subtitles_langs),
            convert_subs: non_empty(&settings.convert_subs),
            cookies_from_browser: runtime::cookie_setup(settings).browser,
            cookies_file: non_empty(&settings.cookies_file),
            proxy: non_empty(&settings.proxy),
            thumbnails: settings.thumbnails_enabled,
            embed_thumbnail: settings.embed_thumbnail,
            convert_thumbnails: non_empty(&settings.convert_thumbnails),
            playlist_start: settings.playlist_start,
            playlist_end: settings.playlist_end,
            skip_unavailable: settings.skip_unavailable,
            no_abort_on_error: settings.no_abort_on_error,
            rate_limit: non_empty(&settings.rate_limit),
            sleep_interval: settings.sleep_interval,
            sleep_requests: settings.sleep_requests,
            download_archive: non_empty(&settings.download_archive),
            format_sort: non_empty(&settings.format_sort),
            verbose: settings.verbose,
            no_warnings: settings.no_warnings,
            geobypass: settings.geobypass,
            max_downloads: settings.max_downloads,
            playlist_reverse: settings.playlist_reverse,
            embed_chapters: settings.embed_chapters,
            split_chapters: settings.split_chapters,
            write_info_json: settings.write_info_json,
            write_description: settings.write_description,
            write_annotations: settings.write_annotations,
            add_metadata: settings.add_metadata,
            playlist_random: settings.playlist_random,
            js_runtimes: non_empty(
                &runtime::js_runtime_values(settings, &self.environment).join(", "),
            ),
            remote_components: non_empty(&settings.remote_components),
            user_agent: non_empty(&settings.user_agent),
            referer: non_empty(&settings.referer),
            socket_timeout: settings.socket_timeout,
            no_overwrites: settings.no_overwrites,
            force_overwrites: settings.force_overwrites,
            no_part: settings.no_part,
            output_stem: (!self.state.media_title.is_empty()).then(|| {
                filenames::title_stem(&self.state.media_title, Some(self.state.media_id.as_str()))
            }),
            // Old Windows PATH installs reject the EJS-era flags; keep downloads working there
            // exactly as the metadata extraction compatibility retry does.
            supports_ejs_flags: runtime::supports_ejs_flags(&self.ytdlp_version),
        }
    }

    pub fn start_single_download(&mut self) {
        if !self.ensure_runtime_ready(DownloadContext::Single) {
            return;
        }
        self.launch_single_download();
    }

    fn launch_single_download(&mut self) {
        self.state.url = self.text.media_url.trim().to_string();
        if !is_valid_url(&self.state.url) {
            self.set_status("Invalid URL. Please enter a valid link.");
            self.show_toast("Invalid URL.", theme::ERROR);
            return;
        }
        let save_dir = ensure_download_directory(Some(self.state.save_directory.as_str()));
        self.state.save_directory = save_dir.to_string_lossy().to_string();
        self.text.save_dir = self.state.save_directory.clone();

        let request = self.build_request(
            self.state.url.clone(),
            self.state.mode,
            self.state.quality.clone(),
            save_dir,
            None,
        );

        let was_busy = self.downloader.is_busy();
        self.state.progress = 0.0;
        self.state.speed_text.clear();
        self.state.eta_text.clear();
        self.state.is_downloading = true;
        self.logs.ytdlp.clear();
        self.push_ytdlp_log(format!("Starting single download: {}", request.url));

        if was_busy {
            self.set_status("Queued behind the running download.");
            self.show_toast("Queued behind the running download.", theme::INFO);
        } else {
            self.set_status("Starting download...");
        }

        let started = self.downloader.start(Job {
            request,
            context: DownloadContext::Single,
        });

        if !started {
            self.state.is_downloading = false;
            self.set_status("Unable to start download. Another task is active.");
        }
    }

    pub fn start_playlist_download(&mut self) {
        if !self.ensure_runtime_ready(DownloadContext::Playlist) {
            return;
        }
        self.launch_playlist_download();
    }

    fn launch_playlist_download(&mut self) {
        let url = self.playlist.url.trim().to_string();
        if !is_valid_url(&url) {
            self.set_playlist_status("Invalid playlist URL.");
            return;
        }
        if self.playlist.entries.is_empty() {
            self.set_playlist_status("Load playlist first.");
            return;
        }
        if self.playlist.selected.is_empty() {
            self.set_playlist_status("Select at least one playlist item.");
            return;
        }
        if let (Some(start), Some(end)) = (
            self.state.settings.playlist_start,
            self.state.settings.playlist_end,
        ) {
            if start > end {
                self.set_playlist_status("Playlist start index must be <= end index.");
                return;
            }
        }

        let selected_expr = self
            .playlist
            .selected
            .iter()
            .map(|index| index.to_string())
            .collect::<Vec<_>>()
            .join(",");

        let save_dir = ensure_download_directory(Some(self.state.playlist_save_directory.as_str()));
        self.state.playlist_save_directory = save_dir.to_string_lossy().to_string();
        self.text.playlist_save_dir = self.state.playlist_save_directory.clone();

        let request = self.build_request(
            url.clone(),
            DownloadMode::Playlist,
            self.playlist.quality.clone(),
            save_dir,
            Some(selected_expr.clone()),
        );

        let was_busy = self.downloader.is_busy();
        self.playlist.progress = 0.0;
        self.playlist.speed.clear();
        self.playlist.eta.clear();
        self.playlist.current_file = "-".to_string();
        self.state.is_downloading = true;
        self.logs.ytdlp.clear();
        self.push_ytdlp_log(format!("Starting playlist download: {url}"));
        self.push_ytdlp_log(format!("Selected playlist entries: {selected_expr}"));

        if was_busy {
            self.set_playlist_status("Queued behind the running download.");
        } else {
            self.playlist.live_status = "Starting playlist download...".to_string();
            self.set_playlist_status(format!(
                "Downloading {} selected item(s)...",
                self.playlist.selected.len()
            ));
        }

        let started = self.downloader.start(Job {
            request,
            context: DownloadContext::Playlist,
        });

        if !started {
            self.state.is_downloading = false;
            self.set_playlist_status("Unable to start download. Another task is active.");
        }
    }

    pub fn cancel_download(&mut self) {
        self.downloader.cancel();
        self.state.is_downloading = false;
        self.state.speed_text.clear();
        self.state.eta_text.clear();
        self.playlist.speed.clear();
        self.playlist.eta.clear();
        self.set_status("Canceling download...");
        self.show_toast("Canceling download...", theme::WARNING);
    }

    pub fn handle_download_event(&mut self, event: DownloadEvent) {
        match event {
            DownloadEvent::Log(line) => self.push_ytdlp_log(line),
            DownloadEvent::Progress { context, info } => self.handle_progress(context, info),
            DownloadEvent::Done { context, result } => self.handle_done(context, result),
            DownloadEvent::Error { context, message } => self.handle_error(context, message),
        }
        self.state.is_downloading = self.downloader.is_busy() || self.downloader.queue_size() > 0;
    }

    fn handle_progress(&mut self, context: DownloadContext, info: ProgressInfo) {
        let status_text = match info.status {
            ProgressStatus::Downloading => {
                format!("Downloading... {}%", (info.percent * 100.0) as i32)
            }
            ProgressStatus::Finished => "Processing downloaded media...".to_string(),
            ProgressStatus::Postprocessing => "Post-processing with FFmpeg...".to_string(),
        };
        let filename = info.filename.as_ref().map(|path| {
            Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone())
        });

        match context {
            DownloadContext::Playlist => {
                if let Some(name) = filename {
                    self.playlist.current_file = name;
                }
                self.playlist.progress = info.percent;
                self.playlist.live_status = status_text;
                self.playlist.speed = format_speed(info.speed);
                self.playlist.eta = format_eta(info.eta);
            }
            DownloadContext::Single => {
                self.state.progress = info.percent;
                self.state.status_text = status_text;
                self.state.speed_text = format_speed(info.speed);
                self.state.eta_text = format_eta(info.eta);
            }
        }
    }

    fn handle_done(&mut self, context: DownloadContext, result: DownloadResult) {
        self.push_ytdlp_log(format!("Result: {}", result.message));

        match context {
            DownloadContext::Playlist => {
                if result.success {
                    self.playlist.progress = 1.0;
                }
                self.playlist.speed.clear();
                self.playlist.eta.clear();
                self.playlist.live_status = result.message.clone();
                self.playlist.current_file = "-".to_string();
                self.set_playlist_status(result.message.clone());
            }
            DownloadContext::Single => {
                if result.success {
                    self.state.progress = 1.0;
                }
                self.state.speed_text.clear();
                self.state.eta_text.clear();
                self.state.status_text = result.message.clone();
            }
        }

        if result.success {
            self.append_history(context, &result.message);
            self.show_toast("Download completed.", theme::SUCCESS);
            self.view.result_dialog = Some(ResultDialog {
                title: "Download Completed".to_string(),
                message: result.message,
                fix_for: None,
            });
        } else {
            self.view.result_dialog = Some(ResultDialog {
                title: "Download Failed".to_string(),
                message: result.message,
                fix_for: None,
            });
        }
    }

    /// Maps well-known yt-dlp failures to an actionable hint for the user.
    fn diagnose_failure(&self) -> Option<String> {
        let tail: Vec<String> = self
            .logs
            .ytdlp
            .iter()
            .rev()
            .take(120)
            .map(|line| line.to_lowercase())
            .collect();
        let has = |needle: &str| tail.iter().any(|line| line.contains(needle));

        if cookie_failure_in_log(&self.logs.ytdlp) {
            return Some(
                "Chromium cookies on Linux need a keyring. Per the yt-dlp docs, use \
                 --cookies-from-browser BROWSER[+KEYRING] with basictext, gnomekeyring, kwallet, \
                 kwallet5 or kwallet6; the GNOME keyring needs Python's secretstorage module. \
                 Press \"Fix automatically\" to install secretstorage system-wide (a Linux sudo \
                 password dialog appears if needed), or disable browser cookies and retry with \
                 --no-cookies-from-browser / --no-cookies. Choose a keyring in Quick setup."
                    .to_string(),
            );
        }
        if has("has already been downloaded")
            || has("error: postprocessing")
            || (has("[metadata]") && has("yt-dlp exited with status"))
        {
            return Some(
                "yt-dlp found an existing output file or failed while adding metadata to it. \
                 StreamNest now names files with the documented --output template (title + id) \
                 and only uses --embed-metadata when \"Add metadata\" is enabled. Press \
                 \"Fix automatically\" to retry, or remove the stale file from your download folder."
                    .to_string(),
            );
        }
        if has("http error 403") || has("403: forbidden") {
            return Some(
                "The site rejected the media request (HTTP 403). YouTube needs a current yt-dlp \
                 build, a JavaScript runtime and sometimes a signed-in session. Press \
                 \"Fix automatically\" to update yt-dlp, enable the detected JS runtime and use \
                 cookies from your detected browser, or open Settings -> Quick setup to choose \
                 them yourself."
                    .to_string(),
            );
        }
        if has("sign in to confirm") || has("please sign in") || has("confirm your age") {
            return Some(
                "This video needs a signed-in session. Press \"Fix automatically\" to use cookies \
                 from your detected browser, or open Settings -> Quick setup to pick a browser \
                 (brave, chrome, chromium, edge, firefox, opera, safari, vivaldi, whale) or an \
                 exported cookies.txt file."
                    .to_string(),
            );
        }
        if has("no supported javascript runtime")
            || has("js runtime")
            || has("yt-dlp-ejs")
            || has("challenge solver script")
            || has("signature solving failed")
            || has("n challenge solving failed")
        {
            return Some(
                "Per the yt-dlp EJS wiki, YouTube needs the yt-dlp-ejs solver scripts and a \
                 supported JS runtime: Deno 2.3+ (recommended), node 22+, QuickJS 2023-12-9+ \
                 (any QuickJS-ng); yt-dlp deprecates bun, so StreamNest no longer detects or \
                 offers it and installs/updates Deno automatically. StreamNest enables \
                 --remote-components ejs:github for installs that do not bundle the scripts. \
                 Press \"Fix automatically\" to install/apply Deno, or choose a runtime and EJS \
                 mode in Settings -> Quick setup."
                    .to_string(),
            );
        }
        if has("no such option: --js-runtimes") || has("no such option: --remote-components") {
            return Some(
                "This yt-dlp build is too old for external JavaScript runtimes (added in \
                 2025.11.12). Press \"Fix automatically\" or \"Install / update yt-dlp\" in \
                 Settings -> Quick setup to get the official standalone build."
                    .to_string(),
            );
        }
        if has("older than 90 days") || has("unsupported url") {
            return Some(
                "Your yt-dlp build looks stale. Press \"Fix automatically\" or \
                 \"Install / update yt-dlp\" in Settings -> Quick setup to fetch the current \
                 official standalone binary (apt builds are often months behind)."
                    .to_string(),
            );
        }
        if has("ffmpeg") && (has("not found") || has("is not installed")) {
            return Some(
                "FFmpeg is missing, so merging/extraction cannot run. Use the FFmpeg panel to \
                 install it, then press \"Re-check FFmpeg\"."
                    .to_string(),
            );
        }
        None
    }

    fn handle_error(&mut self, context: DownloadContext, message: String) {
        self.push_ytdlp_log(format!("ERROR: {message}"));
        match context {
            DownloadContext::Playlist => {
                self.playlist.live_status = format!("Error: {message}");
                self.playlist.speed.clear();
                self.playlist.eta.clear();
                self.playlist.current_file = "-".to_string();
                self.set_playlist_status(format!("Error: {message}"));
            }
            DownloadContext::Single => {
                self.state.reset_progress(&format!("Error: {message}"));
            }
        }
        let hint = self.diagnose_failure();
        if let Some(hint) = &hint {
            self.push_ytdlp_log(format!("HINT: {hint}"));
            self.show_toast("Download failed - see the hint in the log.", theme::WARNING);
        }
        let fix_for = hint.is_some().then_some(context);
        let body = match hint {
            Some(hint) => format!("{message}\n\n{hint}"),
            None => message,
        };
        self.view.result_dialog = Some(ResultDialog {
            title: "Download Error".to_string(),
            message: body,
            fix_for,
        });
    }

    fn append_history(&mut self, context: DownloadContext, message: &str) {
        let is_playlist = context == DownloadContext::Playlist;
        let url = if is_playlist {
            self.playlist.url.trim().to_string()
        } else {
            self.state.url.clone()
        };
        let title = if is_playlist {
            format!(
                "Playlist download ({} item(s))",
                self.playlist.selected.len()
            )
        } else if self.state.media_title.is_empty() {
            if url.is_empty() {
                "Download".to_string()
            } else {
                url.clone()
            }
        } else {
            self.state.media_title.clone()
        };

        let entry = HistoryEntry {
            id: new_entry_id(),
            timestamp: utc_timestamp(),
            title,
            platform: detect_platform_label(&url),
            url,
            mode: if is_playlist {
                "playlist".to_string()
            } else {
                self.state.mode.as_str().to_string()
            },
            quality: if is_playlist {
                self.playlist.quality.clone()
            } else {
                self.state.quality.clone()
            },
            save_directory: if is_playlist {
                self.state.playlist_save_directory.clone()
            } else {
                self.state.save_directory.clone()
            },
            context: context.as_str().to_string(),
            status: "success".to_string(),
            message: message.to_string(),
        };

        self.state.push_history(entry);
        self.save_history();
    }

    // ---------------------------------------------------------------- history

    pub fn erase_history(&mut self) {
        self.state.clear_history();
        if let Err(error) = self.history_store.clear() {
            self.set_status(format!("Failed to erase encrypted history: {error}"));
        }
        self.view.confirm_erase = false;
        self.show_toast("History erased.", theme::INFO);
        self.set_status("History erased.");
    }

    // ----------------------------------------------------------------- ffmpeg

    pub fn refresh_ffmpeg_state(&mut self) {
        let info = ffmpeg::detect();
        let version = info.version.as_ref().map(|version| version.to_string());
        self.ffmpeg.missing = !info.found;
        self.ffmpeg.version = version.clone();
        self.ffmpeg.hint = if info.found {
            match version {
                Some(version) => format!("FFmpeg {version} detected."),
                None => "FFmpeg detected (version unknown).".to_string(),
            }
        } else {
            ffmpeg::install_hint()
        };
        self.downloader.set_ffmpeg_dir(
            info.bin_path
                .as_ref()
                .and_then(|path| path.parent().map(PathBuf::from)),
        );
    }

    pub fn recheck_ffmpeg(&mut self) {
        self.refresh_ffmpeg_state();
        let status = if self.ffmpeg.missing {
            "FFmpeg still not detected in PATH.".to_string()
        } else {
            "FFmpeg detected.".to_string()
        };
        let color = theme::success_or_error(self.ffmpeg.missing);
        self.set_status(status.clone());
        self.show_toast(status, color);
    }

    pub fn request_ffmpeg_install(&mut self) {
        if self.ffmpeg.running {
            self.set_status("FFmpeg installation is already running.");
            return;
        }
        if !self.ffmpeg.missing {
            self.set_status("FFmpeg is already installed.");
            return;
        }
        if !self.ffmpeg.supported {
            self.show_toast(
                "Automatic FFmpeg installation is not available on this platform.",
                theme::ERROR,
            );
            return;
        }

        match ffmpeg::install_plan() {
            Ok(plan) => self.view.ffmpeg_confirm = Some(plan),
            Err(message) => {
                self.show_toast(message.clone(), theme::ERROR);
                self.set_status(message);
            }
        }
    }

    pub fn confirm_ffmpeg_install(&mut self) {
        let Some(plan) = self.view.ffmpeg_confirm.take() else {
            return;
        };

        if ffmpeg::plan_requires_password(&plan) {
            self.pending_install_plan = Some(plan);
            self.view.ffmpeg_password = Some(String::new());
            self.view.password_error = None;
            return;
        }

        self.start_ffmpeg_worker(plan, None);
    }

    pub fn submit_ffmpeg_password(&mut self) {
        let password = self.view.ffmpeg_password.clone().unwrap_or_default();
        if let Err(error) = ffmpeg::validate_password(&password) {
            self.view.password_error = Some(error);
            return;
        }

        self.view.ffmpeg_password = None;
        self.view.password_error = None;
        if let Some(plan) = self.pending_install_plan.take() {
            self.start_ffmpeg_worker(plan, Some(password));
        }
    }

    pub fn cancel_ffmpeg_password(&mut self) {
        self.view.ffmpeg_password = None;
        self.view.password_error = None;
        self.pending_install_plan = None;
        self.set_status("Installation canceled.");
    }

    fn start_ffmpeg_worker(&mut self, plan: Vec<InstallStep>, password: Option<String>) {
        self.ffmpeg.running = true;
        self.logs.ffmpeg_install.clear();
        self.push_ffmpeg_log("Starting FFmpeg installation...");
        self.view.log_window = Some(LogKind::Ffmpeg);
        self.set_status("Installing FFmpeg...");

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let total = plan.len();
            for (index, step) in plan.iter().enumerate() {
                let _ = tx.send(AppEvent::FfmpegLog(format!(
                    "Installing FFmpeg ({}/{total})...",
                    index + 1
                )));
                let _ = tx.send(AppEvent::FfmpegLog(format!("$ {}", step.display())));

                let log_tx = tx.clone();
                let result = ffmpeg::run_step(step, password.as_deref(), move |line| {
                    let _ = log_tx.send(AppEvent::FfmpegLog(line));
                });

                if let Err(error) = result {
                    let _ = tx.send(AppEvent::FfmpegLog(format!("ERROR: {error}")));
                    let _ = tx.send(AppEvent::FfmpegFinished(Err(error)));
                    return;
                }
                let _ = tx.send(AppEvent::FfmpegLog(
                    "Command finished successfully.".to_string(),
                ));
            }

            let _ = tx.send(AppEvent::FfmpegFinished(Ok(
                "Install commands finished.".to_string()
            )));
        });
    }

    pub fn handle_ffmpeg_finished(&mut self, result: Result<String, String>) {
        self.ffmpeg.running = false;
        self.pending_install_plan = None;
        self.refresh_ffmpeg_state();

        match result {
            Ok(_) if !self.ffmpeg.missing => {
                self.push_ffmpeg_log("FFmpeg installed and detected in PATH.");
                self.set_status("FFmpeg installed and detected.");
                self.show_toast("FFmpeg installed successfully.", theme::SUCCESS);
            }
            Ok(_) => {
                self.push_ffmpeg_log("Install completed, but ffmpeg was not detected in PATH.");
                self.set_status("Install command completed, but ffmpeg is still not in PATH. Restart the app or add FFmpeg to PATH.");
                self.show_toast("FFmpeg not yet detected in PATH.", theme::ERROR);
            }
            Err(error) => {
                self.push_ffmpeg_log(format!("ERROR: {error}"));
                self.set_status(format!("FFmpeg install failed: {error}"));
                self.show_toast(format!("FFmpeg install failed: {error}"), theme::ERROR);
            }
        }
    }

    // ----------------------------------------------------------------- yt-dlp

    pub fn update_ytdlp(&mut self) {
        self.set_status("Installing or updating yt-dlp...");
        let ytdlp = self.ytdlp.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = ytdlp.update();
            let _ = tx.send(AppEvent::YtdlpUpdated(result));
        });
    }

    /// Re-locates yt-dlp after an install/update and hands it to every worker.
    pub fn reload_ytdlp(&mut self) {
        let located = YtDlp::locate();
        if !located.is_available() {
            return;
        }
        let version = located.version().unwrap_or_default();
        self.ytdlp_version = version;
        self.downloader.set_ytdlp(located.clone());
        self.extractor.set_ytdlp(located.clone());
        self.ytdlp = located;
        self.refresh_extractor_options();
    }

    // ------------------------------------------------------------ auto setup

    /// Every yt-dlp invocation needs a usable JS runtime. If none is available yet, defer the
    /// request instead of starting a download that will fail with EJS/403 errors, and retry it
    /// automatically when the background setup finishes.
    fn ensure_runtime_ready(&mut self, context: DownloadContext) -> bool {
        if self.environment.best_runtime().is_some()
            && runtime::supports_ejs_flags(&self.ytdlp_version)
        {
            return true;
        }
        self.setup.retry = Some(context);
        if !self.setup.running {
            self.start_auto_setup();
        }
        self.set_status("Installing the JavaScript runtime yt-dlp needs (Deno)...");
        self.show_toast(
            "Setting up the JavaScript runtime; your request will start automatically.",
            theme::INFO,
        );
        false
    }

    /// Runs the official-docs-compliant bootstrap on a worker thread.
    pub fn start_auto_setup(&mut self) {
        if self.setup.running {
            return;
        }
        self.setup.running = true;
        self.setup.status =
            "Checking yt-dlp, JavaScript runtimes and installed browsers...".to_string();
        let tx = self.tx.clone();
        let cookie_spec = self.state.settings.cookies_from_browser.clone();
        std::thread::spawn(move || {
            let report = runtime::auto_setup(&cookie_spec);
            let _ = tx.send(AppEvent::AutoSetup(report));
        });
    }

    /// Triggered by "Fix automatically" in a failure dialog: setup, then retry the download.
    pub fn fix_automatically(&mut self, context: DownloadContext) {
        self.view.result_dialog = None;
        self.setup.retry = Some(context);
        if cookie_failure_in_log(&self.logs.ytdlp) {
            self.setup.repair_cookies = true;
        }
        self.start_auto_setup();
        self.show_toast("Detecting and installing what is missing...", theme::INFO);
    }

    pub fn open_settings(&mut self) {
        self.view.result_dialog = None;
        self.view.show_welcome = false;
        self.view.tab = Tab::Settings;
    }

    pub fn handle_auto_setup(&mut self, report: SetupReport) {
        self.setup.running = false;
        self.setup.actions = report.actions.clone();
        self.setup.errors = report.errors.clone();
        self.environment = report.environment.clone();
        if !report.ytdlp_version.is_empty() {
            self.ytdlp_version = report.ytdlp_version.clone();
        }
        self.reload_ytdlp();

        let mut applied: Vec<String> = Vec::new();
        // Drop explicit runtime values that cannot run (e.g. a saved "node" when node is not
        // installed). Detection supplies the rest via the union in js_runtime_values().
        let configured = runtime::split_runtime_values(&self.state.settings.js_runtimes);
        let detected = self.environment.runtime_values();
        let kept: Vec<String> = configured
            .iter()
            .filter(|value| detected.contains(value) || runtime::is_runtime_value_usable(value))
            .cloned()
            .collect();
        if kept.len() != configured.len() || configured.is_empty() {
            self.state.settings.js_runtimes = kept.join(", ");
            self.text.js_runtimes = self.state.settings.js_runtimes.clone();
            if !detected.is_empty() {
                applied.push("JS runtime (automatic detection)".to_string());
            }
        }
        self.apply_cookie_setup(&mut applied);
        if self.setup.repair_cookies {
            self.setup.repair_cookies = false;
            let python_failed = report
                .errors
                .iter()
                .any(|error| error.to_ascii_lowercase().contains("secretstorage"));
            self.repair_cookies(python_failed, &mut applied);
        }
        // Only turn on browser cookies when a 403 / sign-in failure asked for the fix, and
        // prefer a browser that needs no OS keyring.
        if self.setup.retry.is_some()
            && self.state.settings.cookies_from_browser.trim().is_empty()
            && self.state.settings.cookies_file.trim().is_empty()
        {
            if let Some(browser) = self.environment.best_cookie_browser() {
                self.state.settings.cookies_from_browser = browser.key.clone();
                applied.push(format!("{} cookies", browser.label));
            }
        }
        self.setup.status = if self.environment.best_runtime().is_none() {
            "No usable JavaScript runtime yet - Deno install failed. See the warnings below."
                .to_string()
        } else if applied.is_empty() {
            "Everything needed is ready.".to_string()
        } else {
            format!("Applied automatically: {}.", applied.join(", "))
        };

        for action in &report.actions {
            self.push_ytdlp_log(format!("SETUP: {action}"));
        }
        for error in &report.errors {
            self.push_ytdlp_log(format!("SETUP WARNING: {error}"));
        }
        self.refresh_extractor_options();
        self.save_settings();
        self.show_toast(
            if report.errors.is_empty() {
                "StreamNest is ready to use.".to_string()
            } else {
                "Setup finished with warnings - check the yt-dlp log.".to_string()
            },
            if report.errors.is_empty() {
                theme::SUCCESS
            } else {
                theme::WARNING
            },
        );

        if report.needs_password {
            self.view.sudo_password = Some(String::new());
            self.view.password_error = None;
            self.set_status("Administrator password needed to install Python secretstorage.");
        } else if let Some(context) = self.setup.retry.take() {
            self.retry_download(context);
        }
    }

    /// Normalises the saved browser value into the documented
    /// BROWSER[+KEYRING][:PROFILE][::CONTAINER] syntax before any yt-dlp invocation.
    fn apply_cookie_setup(&mut self, applied: &mut Vec<String>) {
        let cookie = runtime::cookie_setup(&self.state.settings);
        if let Some(value) = &cookie.browser {
            let normalized = value.clone();
            if normalized != self.state.settings.cookies_from_browser.trim() {
                self.state.settings.cookies_from_browser = normalized.clone();
                applied.push(format!("browser cookie keyring ({normalized})"));
            }
        } else if !self.state.settings.cookies_from_browser.trim().is_empty() {
            self.state.settings.cookies_from_browser.clear();
            applied.push("unsupported browser cookies disabled".to_string());
        }
        if !cookie.note.is_empty() {
            self.push_ytdlp_log(format!("COOKIES: {}", cookie.note));
        }
    }

    /// Disables browser cookies when the keyring cannot be repaired; otherwise keeps the
    /// automatically normalised (possibly system-secretstorage-backed) value.
    fn repair_cookies(&mut self, python_failed: bool, applied: &mut Vec<String>) {
        if python_failed && !self.state.settings.cookies_from_browser.trim().is_empty() {
            self.state.settings.cookies_from_browser.clear();
            applied.push("browser cookies disabled (keyring unavailable)".to_string());
            self.push_ytdlp_log(
                "COOKIES: disabled browser cookies after the keyring failure; retrying with \
                 --no-cookies-from-browser.",
            );
        } else if runtime::secretstorage_available() {
            applied.push("Python secretstorage (GNOME keyring)".to_string());
        }
    }

    /// Runs the system-wide secretstorage install with the sudo password the user entered.
    pub fn submit_sudo_password(&mut self) {
        let password = self.view.sudo_password.clone().unwrap_or_default();
        if let Err(error) = ffmpeg::validate_password(&password) {
            self.view.password_error = Some(error);
            return;
        }
        self.view.sudo_password = None;
        self.view.password_error = None;
        self.setup.running = true;
        self.setup.status = "Installing Python secretstorage system-wide...".to_string();
        self.push_ytdlp_log("SETUP: Installing Python secretstorage with administrator rights.");
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = runtime::install_secretstorage_with_password(&password);
            let _ = tx.send(AppEvent::SecretstorageInstalled(result));
        });
    }

    /// Skipping the privileged install still works: +basictext or no browser cookies.
    pub fn cancel_sudo_password(&mut self) {
        self.view.sudo_password = None;
        self.view.password_error = None;
        self.push_ytdlp_log(
            "COOKIES: system install skipped; continuing with the +basictext keyring or without \
             browser cookies.",
        );
        let mut applied = Vec::new();
        self.apply_cookie_setup(&mut applied);
        self.refresh_extractor_options();
        self.save_settings();
        if let Some(context) = self.setup.retry.take() {
            self.retry_download(context);
        }
    }

    pub fn handle_secretstorage_installed(&mut self, result: Result<String, String>) {
        self.setup.running = false;
        match &result {
            Ok(message) => {
                self.push_ytdlp_log(format!("SETUP: {message}"));
                self.setup.actions.push(message.clone());
                self.setup.status =
                    "Python secretstorage installed for GNOME-keyring cookies.".to_string();
            }
            Err(error) => {
                self.push_ytdlp_log(format!("SETUP WARNING: {error}"));
                self.setup.errors.push(error.clone());
                self.setup.status =
                    "System install failed; using the basictext keyring or no browser cookies."
                        .to_string();
            }
        }
        let mut applied = Vec::new();
        self.apply_cookie_setup(&mut applied);
        self.repair_cookies(result.is_err(), &mut applied);
        self.refresh_extractor_options();
        self.save_settings();
        self.show_toast(
            if result.is_ok() {
                "secretstorage installed; browser cookies are ready."
            } else {
                "System install failed - downloads will continue without keyring cookies."
            },
            if result.is_ok() {
                theme::SUCCESS
            } else {
                theme::WARNING
            },
        );
        if let Some(context) = self.setup.retry.take() {
            self.retry_download(context);
        }
    }

    fn retry_download(&mut self, context: DownloadContext) {
        if self.environment.best_runtime().is_none()
            || !runtime::supports_ejs_flags(&self.ytdlp_version)
        {
            let message = "yt-dlp or its JavaScript runtime is still unavailable. Update yt-dlp from Quick setup.";
            self.set_status(message);
            self.show_toast(message, theme::ERROR);
            return;
        }
        match context {
            DownloadContext::Single => {
                self.request_formats();
                self.launch_single_download();
            }
            DownloadContext::Playlist => self.launch_playlist_download(),
        }
    }

    /// Keeps metadata extraction in sync with the same environment flags as downloads.
    pub fn refresh_extractor_options(&mut self) {
        // Older yt-dlp builds (common on Windows PATH installs) reject --js-runtimes /
        // --remote-components; gating them keeps --dump-single-json working. The version is
        // loaded asynchronously, so the event handler refreshes these flags again.
        self.extractor.set_env_args(runtime::extractor_args_with(
            &self.state.settings,
            &self.environment,
            runtime::supports_ejs_flags(&self.ytdlp_version),
        ));
    }

    // ----------------------------------------------------- companion extension

    pub fn handle_extension_request(&mut self, request: bridge::ExtensionRequest) {
        if !is_valid_url(&request.url) {
            self.show_toast("Browser extension sent an invalid URL.", theme::ERROR);
            return;
        }
        self.view.show_welcome = false;
        self.view.tab = Tab::Single;
        self.view.result_dialog = None;
        self.text.media_url = request.url.clone();
        self.state.url = request.url;
        self.state.mode = DownloadMode::from_str(&request.mode);
        self.request_formats();
        if request.autostart {
            self.start_single_download();
        }
        self.show_toast("Link received from the browser extension.", theme::INFO);
    }

    pub fn open_extension_folder(&mut self, firefox: bool) {
        let _ = bridge::install_files();
        let dir = if firefox {
            bridge::firefox_dir()
        } else {
            bridge::chromium_dir()
        };
        match crate::platform::open_in_file_manager(&dir) {
            Ok(()) => self.set_status(format!("Opening extension folder: {}", dir.display())),
            Err(error) => {
                self.set_status(format!("Extension folder: {} ({error})", dir.display()));
                self.show_toast(error, theme::WARNING);
            }
        }
    }

    // --------------------------------------------------------------- settings

    pub fn sync_settings_from_buffers(&mut self) {
        let buffer = &self.text;
        let settings = &mut self.state.settings;
        settings.subtitles_langs = buffer.subtitles_langs.trim().to_string();
        settings.cookies_file = buffer.cookies_file.trim().to_string();
        settings.proxy = buffer.proxy.trim().to_string();
        settings.playlist_start = parse_positive_int(&buffer.playlist_start);
        settings.playlist_end = parse_positive_int(&buffer.playlist_end);
        settings.rate_limit = buffer.rate_limit.trim().to_string();
        settings.sleep_interval = parse_optional_float(&buffer.sleep_interval);
        settings.sleep_requests = parse_optional_float(&buffer.sleep_requests);
        settings.download_archive = buffer.download_archive.trim().to_string();
        settings.format_sort = buffer.format_sort.trim().to_string();
        settings.max_downloads = parse_positive_int(&buffer.max_downloads);
        settings.js_runtimes = buffer.js_runtimes.trim().to_string();
        settings.user_agent = buffer.user_agent.trim().to_string();
        settings.referer = buffer.referer.trim().to_string();
        settings.socket_timeout = parse_optional_float(&buffer.socket_timeout);
        self.refresh_extractor_options();
    }

    pub fn reset_settings(&mut self) {
        self.state.settings = Settings::default();
        self.reload_settings_buffers();
        self.refresh_extractor_options();
        self.save_settings();
        self.set_status("Settings reset to defaults.");
        self.show_toast("Settings reset to defaults.", theme::INFO);
    }

    // ---------------------------------------------------------------- folders

    pub fn open_save_folder(&mut self, for_playlist: bool) {
        let configured = if for_playlist {
            self.state.playlist_save_directory.clone()
        } else {
            self.state.save_directory.clone()
        };
        let folder = ensure_download_directory(Some(configured.as_str()));

        match crate::platform::open_in_file_manager(&folder) {
            Ok(()) => {
                let message = format!("Opening folder: {}", folder.display());
                if for_playlist {
                    self.set_playlist_status(message);
                } else {
                    self.set_status(message);
                }
            }
            Err(error) => {
                let message = format!("Open folder failed: {error}");
                if for_playlist {
                    self.set_playlist_status(message.clone());
                } else {
                    self.set_status(message.clone());
                }
                self.show_toast(message, theme::ERROR);
            }
        }
    }

    pub fn open_folder_picker(&mut self, for_playlist: bool) {
        let current = if for_playlist {
            self.state.playlist_save_directory.clone()
        } else {
            self.state.save_directory.clone()
        };
        let current = PathBuf::from(current);

        self.view.folder_picker = Some(FolderPicker {
            for_playlist,
            input: current.to_string_lossy().to_string(),
            current,
            entries: Vec::new(),
            error: None,
        });
        self.refresh_folder_picker();
    }

    pub fn refresh_folder_picker(&mut self) {
        let Some(picker) = self.view.folder_picker.as_mut() else {
            return;
        };

        match std::fs::read_dir(&picker.current) {
            Ok(read_dir) => {
                let mut entries: Vec<PathBuf> = read_dir
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir())
                    .collect();
                entries.sort();
                picker.entries = entries;
                picker.error = None;
            }
            Err(error) => {
                picker.entries.clear();
                picker.error = Some(error.to_string());
            }
        }
    }

    pub fn navigate_folder_picker(&mut self, target: PathBuf) {
        if let Some(picker) = self.view.folder_picker.as_mut() {
            picker.current = target;
            picker.input = picker.current.to_string_lossy().to_string();
        }
        self.refresh_folder_picker();
    }

    pub fn close_folder_picker(&mut self) {
        self.view.folder_picker = None;
    }

    pub fn apply_picked_folder(&mut self) {
        let Some(picker) = self.view.folder_picker.take() else {
            return;
        };

        let requested = picker.input.clone();
        let (normalized, used_fallback) = resolve_download_directory(Some(requested.as_str()));
        let path_text = normalized.to_string_lossy().to_string();

        if picker.for_playlist {
            self.state.playlist_save_directory = path_text.clone();
            self.text.playlist_save_dir = path_text;
            let message = if used_fallback {
                format!(
                    "Cannot use '{requested}'. Using folder: {}",
                    normalized.display()
                )
            } else {
                "Playlist save folder updated.".to_string()
            };
            self.set_playlist_status(message);
        } else {
            self.state.save_directory = path_text.clone();
            self.text.save_dir = path_text;
            let message = if used_fallback {
                format!(
                    "Cannot use '{requested}'. Using folder: {}",
                    normalized.display()
                )
            } else {
                "Save folder updated.".to_string()
            };
            self.set_status(message);
        }
    }
}

pub fn open_url_logged(app: &mut StreamNestApp, url: &str) {
    if let Err(error) = crate::platform::open_url(url) {
        app.show_toast(format!("Unable to open browser: {error}"), theme::ERROR);
    }
}
