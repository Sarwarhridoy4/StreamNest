use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::services::format_extractor::FormatExtractor;
use crate::services::runtime;
use crate::services::ytdlp::YtDlp;
use crate::state::{DownloadContext, DownloadMode};
use crate::utils::file_manager::{is_download_size_allowed, MAX_DOWNLOAD_SIZE};
use crate::utils::filenames;

/// Official output-template syntax: the media **title** is the file name, with `id` as an
/// alternate field and a literal default so it never collapses to `_.mp4`. `--windows-filenames`
/// and `--trim-filenames` sanitize it while **keeping Unicode scripts**; `--restrict-filenames`
/// is deliberately NOT used (it turns a Bengali/Arabic/CJK title into `_`). No `[id]` suffix is
/// appended, so `Save thumbnail` can use exactly the same stem.
///
/// yt-dlp's `.Ns` precision and `--trim-filenames N` both count Unicode **characters**, not
/// UTF-8 bytes: 120 Bengali characters are 360 bytes and ext4/APFS/NTFS cap a path component at
/// 255 bytes, causing `Errno 36 File name too long` on the `.part` file. 60 characters is the
/// largest value that is byte-safe even for 4-byte glyphs (60 × 4 = 240 bytes) once the
/// extension, `.part` suffix and autonumber guard are added.
pub const TEMPLATE_TITLE_CHARS: &str = "60";
pub const OUTPUT_TEMPLATE: &str = "%(title,id|streamnest-video).60s.%(ext)s";
/// Playlist items get an official `%(autonumber)s` guard so repeated titles never collide.
pub const PLAYLIST_OUTPUT_TEMPLATE: &str =
    "%(title,id|streamnest-video).60s-%(autonumber)s.%(ext)s";
pub const DOWNLOAD_TEMPLATE: &str = "download:STREAMNEST-DL|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(progress._percent_str)s|%(info.filename)s";
pub const POSTPROCESS_TEMPLATE: &str = "postprocess:STREAMNEST-PP|%(progress.status)s";

const DOWNLOAD_PREFIX: &str = "STREAMNEST-DL|";
const POSTPROCESS_PREFIX: &str = "STREAMNEST-PP|";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressStatus {
    Downloading,
    Finished,
    Postprocessing,
}

#[derive(Clone, Debug)]
pub struct ProgressInfo {
    pub status: ProgressStatus,
    pub percent: f32,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub speed: Option<f64>,
    pub eta: Option<u64>,
    pub filename: Option<String>,
}

impl ProgressInfo {
    pub fn postprocessing() -> Self {
        Self {
            status: ProgressStatus::Postprocessing,
            percent: 0.99,
            downloaded_bytes: None,
            total_bytes: None,
            speed: None,
            eta: None,
            filename: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DownloadResult {
    pub success: bool,
    pub message: String,
}

#[derive(Debug)]
pub enum DownloadEvent {
    Progress {
        context: DownloadContext,
        info: ProgressInfo,
    },
    Log(String),
    Done {
        context: DownloadContext,
        result: DownloadResult,
    },
    Error {
        context: DownloadContext,
        message: String,
    },
}

/// Everything the UI can configure for a single yt-dlp invocation.
#[derive(Clone, Debug)]
pub struct DownloadRequest {
    pub url: String,
    pub mode: DownloadMode,
    pub quality: String,
    pub save_dir: PathBuf,
    pub playlist_items: Option<String>,
    pub subtitles: bool,
    pub embed_subtitles: bool,
    pub subtitles_langs: Option<String>,
    pub convert_subs: Option<String>,
    pub cookies_from_browser: Option<String>,
    pub cookies_file: Option<String>,
    pub proxy: Option<String>,
    pub thumbnails: bool,
    pub embed_thumbnail: bool,
    pub convert_thumbnails: Option<String>,
    pub playlist_start: Option<u32>,
    pub playlist_end: Option<u32>,
    pub skip_unavailable: bool,
    pub no_abort_on_error: bool,
    pub rate_limit: Option<String>,
    pub sleep_interval: Option<f64>,
    pub sleep_requests: Option<f64>,
    pub download_archive: Option<String>,
    pub format_sort: Option<String>,
    pub verbose: bool,
    pub no_warnings: bool,
    pub geobypass: bool,
    pub max_downloads: Option<u32>,
    pub playlist_reverse: bool,
    pub embed_chapters: bool,
    pub split_chapters: bool,
    pub write_info_json: bool,
    pub write_description: bool,
    pub write_annotations: bool,
    pub add_metadata: bool,
    pub playlist_random: bool,
    pub js_runtimes: Option<String>,
    pub remote_components: Option<String>,
    pub user_agent: Option<String>,
    pub referer: Option<String>,
    pub socket_timeout: Option<f64>,
    pub no_overwrites: bool,
    pub force_overwrites: bool,
    pub no_part: bool,
    /// Unicode-safe title stem resolved from the loaded metadata (single downloads only).
    pub output_stem: Option<String>,
    /// False for yt-dlp builds older than 2025.11.12 (common on Windows PATH installs), which
    /// reject `--js-runtimes`, `--remote-components` and `--no-cookies-from-browser`.
    pub supports_ejs_flags: bool,
}

impl Default for DownloadRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            mode: DownloadMode::Video,
            quality: "best".to_string(),
            save_dir: PathBuf::new(),
            playlist_items: None,
            subtitles: false,
            embed_subtitles: false,
            subtitles_langs: None,
            convert_subs: None,
            cookies_from_browser: None,
            cookies_file: None,
            proxy: None,
            thumbnails: false,
            embed_thumbnail: false,
            convert_thumbnails: None,
            playlist_start: None,
            playlist_end: None,
            skip_unavailable: false,
            no_abort_on_error: false,
            rate_limit: None,
            sleep_interval: None,
            sleep_requests: None,
            download_archive: None,
            format_sort: None,
            verbose: false,
            no_warnings: false,
            geobypass: false,
            max_downloads: None,
            playlist_reverse: false,
            embed_chapters: false,
            split_chapters: false,
            write_info_json: false,
            write_description: false,
            write_annotations: false,
            add_metadata: false,
            playlist_random: false,
            js_runtimes: None,
            remote_components: None,
            user_agent: None,
            referer: None,
            socket_timeout: None,
            no_overwrites: false,
            force_overwrites: false,
            no_part: false,
            output_stem: None,
            supports_ejs_flags: true,
        }
    }
}

fn push_flag(args: &mut Vec<String>, flag: &str) {
    args.push(flag.to_string());
}

fn push_value(args: &mut Vec<String>, flag: &str, value: &str) {
    args.push(flag.to_string());
    args.push(value.to_string());
}

fn push_opt(args: &mut Vec<String>, flag: &str, value: Option<&str>) {
    if let Some(value) = value {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            push_value(args, flag, trimmed);
        }
    }
}

fn trimmed_option(value: &Option<String>) -> Option<&str> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

impl DownloadRequest {
    /// Translates the request into yt-dlp CLI arguments (URL excluded).
    pub fn build_args(&self, ffmpeg_dir: Option<&Path>) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();

        push_flag(&mut args, "--no-color");
        push_flag(&mut args, "--newline");
        push_flag(&mut args, "--progress");
        push_value(&mut args, "--progress-template", DOWNLOAD_TEMPLATE);
        push_value(&mut args, "--progress-template", POSTPROCESS_TEMPLATE);

        // Single downloads with loaded metadata use the same Unicode-safe stem as
        // `Save thumbnail`, made unique against existing files. Playlists keep yt-dlp's
        // template (each item has its own title) plus an official autonumber guard.
        let (template, trim_chars) = if self.mode == DownloadMode::Playlist {
            (PLAYLIST_OUTPUT_TEMPLATE.to_string(), TEMPLATE_TITLE_CHARS)
        } else if let Some(stem) = self
            .output_stem
            .as_deref()
            .map(str::trim)
            .filter(|stem| !stem.is_empty())
        {
            // The Rust stem is already capped by MAX_STEM_BYTES (UTF-8 bytes), so a 120-char
            // trim never shortens it and ASCII titles keep their full length.
            (
                format!("{}.%(ext)s", filenames::unique_stem(&self.save_dir, stem)),
                "120",
            )
        } else {
            (OUTPUT_TEMPLATE.to_string(), TEMPLATE_TITLE_CHARS)
        };
        let output_template = self.save_dir.join(&template).to_string_lossy().to_string();
        push_value(&mut args, "--output", &output_template);
        push_value(&mut args, "--output-na-placeholder", "streamnest");

        push_value(&mut args, "--retries", "5");
        push_flag(&mut args, "--continue");
        // Unicode titles must stay readable; --windows-filenames only replaces reserved chars.
        // Template-driven titles (playlists / no metadata) need the byte-safe 60-char trim.
        push_flag(&mut args, "--windows-filenames");
        push_value(&mut args, "--trim-filenames", trim_chars);

        if let Some(dir) = ffmpeg_dir {
            push_value(&mut args, "--ffmpeg-location", &dir.to_string_lossy());
        }

        if self.mode != DownloadMode::Playlist {
            push_flag(&mut args, "--no-playlist");
        }

        if self.subtitles {
            push_flag(&mut args, "--write-subs");
            push_opt(
                &mut args,
                "--sub-langs",
                trimmed_option(&self.subtitles_langs),
            );
            push_opt(
                &mut args,
                "--convert-subs",
                trimmed_option(&self.convert_subs),
            );
        }

        // Official flags: a normalised BROWSER[+KEYRING][:PROFILE][::CONTAINER] value, or an
        // explicit --no-cookies-from-browser / --no-cookies when no source is configured.
        // Legacy builds only understand --no-cookies (and --cookies-from-browser itself).
        match trimmed_option(&self.cookies_from_browser) {
            Some(value) => push_value(&mut args, "--cookies-from-browser", value),
            None if self.supports_ejs_flags => push_flag(&mut args, "--no-cookies-from-browser"),
            None => {}
        }
        match trimmed_option(&self.cookies_file) {
            Some(value) => push_value(&mut args, "--cookies", value),
            None => push_flag(&mut args, "--no-cookies"),
        }
        push_opt(&mut args, "--proxy", trimmed_option(&self.proxy));

        if self.thumbnails {
            push_flag(&mut args, "--write-thumbnail");
            push_opt(
                &mut args,
                "--convert-thumbnails",
                trimmed_option(&self.convert_thumbnails),
            );
        }

        if self.mode == DownloadMode::Playlist {
            // %(autonumber)s appends 1, 2, 3 ... instead of a zero-padded 00001.
            push_value(&mut args, "--autonumber-size", "1");
            push_opt(
                &mut args,
                "--playlist-items",
                trimmed_option(&self.playlist_items),
            );
            if let Some(start) = self.playlist_start {
                push_value(&mut args, "--playlist-start", &start.to_string());
            }
            if let Some(end) = self.playlist_end {
                push_value(&mut args, "--playlist-end", &end.to_string());
            }
            if self.skip_unavailable {
                push_flag(&mut args, "--ignore-errors");
                push_flag(&mut args, "--skip-unavailable");
            }
            if self.no_abort_on_error {
                push_flag(&mut args, "--no-abort-on-error");
            }
            if self.playlist_random {
                push_flag(&mut args, "--playlist-random");
            }
            if self.playlist_reverse {
                push_flag(&mut args, "--playlist-reverse");
            }
        }

        push_opt(&mut args, "--limit-rate", trimmed_option(&self.rate_limit));
        if let Some(value) = self.sleep_interval {
            push_value(&mut args, "--sleep-interval", &value.to_string());
        }
        if let Some(value) = self.sleep_requests {
            push_value(&mut args, "--sleep-requests", &value.to_string());
        }
        push_opt(
            &mut args,
            "--download-archive",
            trimmed_option(&self.download_archive),
        );
        push_opt(
            &mut args,
            "--format-sort",
            trimmed_option(&self.format_sort),
        );
        // Official docs: --js-runtimes RUNTIME[:PATH] is repeatable, and --no-js-runtimes
        // must come first so a detected lower-priority runtime is actually used.
        if self.supports_ejs_flags {
            let runtimes = runtime::split_runtime_values(self.js_runtimes.as_deref().unwrap_or(""));
            if !runtimes.is_empty() {
                push_flag(&mut args, "--no-js-runtimes");
                for value in runtimes {
                    push_value(&mut args, "--js-runtimes", &value);
                }
            }
            // The EJS wiki: non-bundled yt-dlp installs need --remote-components ejs:github.
            for arg in
                runtime::remote_component_args(self.remote_components.as_deref().unwrap_or(""))
            {
                args.push(arg);
            }
        }
        push_opt(&mut args, "--user-agent", trimmed_option(&self.user_agent));
        push_opt(&mut args, "--referer", trimmed_option(&self.referer));
        if let Some(value) = self.socket_timeout {
            push_value(&mut args, "--socket-timeout", &value.to_string());
        }
        if self.verbose {
            push_flag(&mut args, "--verbose");
        }
        if self.no_warnings {
            push_flag(&mut args, "--no-warnings");
        }
        if self.geobypass {
            push_flag(&mut args, "--geo-bypass");
        }
        if let Some(max) = self.max_downloads {
            push_value(&mut args, "--max-downloads", &max.to_string());
        }
        if self.no_overwrites {
            push_flag(&mut args, "--no-overwrites");
        }
        if self.force_overwrites {
            push_flag(&mut args, "--force-overwrites");
        }
        if self.no_part {
            push_flag(&mut args, "--no-part");
        }

        if self.mode.is_audio() {
            push_flag(&mut args, "--extract-audio");
            push_value(&mut args, "--audio-format", "mp3");
            push_value(&mut args, "--audio-quality", "192K");
            push_value(&mut args, "--format", "bestaudio/best");
            if self.embed_thumbnail {
                push_flag(&mut args, "--embed-thumbnail");
            }
        } else {
            let selector = FormatExtractor::resolve_format_selector(&self.quality, self.mode);
            push_value(&mut args, "--format", &selector);
            push_value(&mut args, "--merge-output-format", "mp4");
            push_value(&mut args, "--remux-video", "mp4");
            // Official default is --no-embed-metadata. Only post-process existing/stale files
            // with ffmpeg when the user explicitly enables the "Add metadata" setting.
            if self.embed_subtitles {
                push_flag(&mut args, "--embed-subs");
            }
            if self.embed_thumbnail {
                push_flag(&mut args, "--embed-thumbnail");
            }
            if self.embed_chapters {
                push_flag(&mut args, "--embed-chapters");
            }
            if self.split_chapters {
                push_flag(&mut args, "--split-chapters");
            }
            if self.write_info_json {
                push_flag(&mut args, "--write-info-json");
            }
            if self.write_description {
                push_flag(&mut args, "--write-description");
            }
            if self.write_annotations {
                push_flag(&mut args, "--write-annotations");
            }
            if self.add_metadata {
                push_flag(&mut args, "--embed-metadata");
            }
        }

        args.push(self.url.clone());
        args
    }
}

/// The actual yt-dlp ERROR line (or cookie warning), so failures are actionable.
fn last_error_line(lines: &[String]) -> Option<String> {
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
        .cloned()
}

fn parse_number(value: &str) -> Option<f64> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("na")
        || trimmed.eq_ignore_ascii_case("none")
        || trimmed == "N/A"
    {
        return None;
    }
    trimmed
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite() && *number >= 0.0)
}

fn parse_percent_str(value: &str) -> Option<f32> {
    let numeric = value.trim().trim_end_matches('%').trim();
    parse_number(numeric).map(|value| (value / 100.0).clamp(0.0, 1.0) as f32)
}

/// Parses one yt-dlp progress-template line.
pub fn parse_progress_line(line: &str) -> Option<ProgressInfo> {
    let line = line.trim();

    if let Some(rest) = line.strip_prefix(POSTPROCESS_PREFIX) {
        let status = rest.split('|').next().unwrap_or("").trim();
        return match status {
            "started" | "processing" | "finished" => Some(ProgressInfo::postprocessing()),
            _ => None,
        };
    }

    let rest = line.strip_prefix(DOWNLOAD_PREFIX)?;
    let fields: Vec<&str> = rest.splitn(8, '|').collect();
    if fields.len() < 7 {
        return None;
    }

    let state = fields[0].trim();
    let downloaded = parse_number(fields[1]).map(|value| value as u64);
    let total = parse_number(fields[2])
        .or_else(|| parse_number(fields[3]))
        .map(|value| value as u64);
    let speed = parse_number(fields[4]);
    let eta = parse_number(fields[5]).map(|value| value as u64);
    let percent_hint = parse_percent_str(fields[6]);
    let filename = fields
        .get(7)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("na"));

    if state == "finished" {
        return Some(ProgressInfo {
            status: ProgressStatus::Finished,
            percent: 1.0,
            downloaded_bytes: downloaded,
            total_bytes: total,
            speed: None,
            eta: None,
            filename,
        });
    }
    if state != "downloading" {
        return None;
    }

    let percent = match (downloaded, total) {
        (Some(downloaded), Some(total)) if total > 0 => {
            (downloaded as f32 / total as f32).clamp(0.0, 1.0)
        }
        _ => percent_hint.unwrap_or(0.0),
    };

    Some(ProgressInfo {
        status: ProgressStatus::Downloading,
        percent,
        downloaded_bytes: downloaded,
        total_bytes: total,
        speed,
        eta,
        filename,
    })
}

/// Derives speed/ETA when yt-dlp reports them as unavailable.
struct SpeedTracker {
    last_downloaded: Option<u64>,
    last_instant: Instant,
}

impl SpeedTracker {
    fn new() -> Self {
        Self {
            last_downloaded: None,
            last_instant: Instant::now(),
        }
    }

    fn enrich(&mut self, mut info: ProgressInfo) -> ProgressInfo {
        if info.status != ProgressStatus::Downloading {
            return info;
        }

        if info.speed.is_none() {
            if let (Some(downloaded), Some(previous)) =
                (info.downloaded_bytes, self.last_downloaded)
            {
                let elapsed = self.last_instant.elapsed().as_secs_f64();
                if elapsed > 0.0 && downloaded > previous {
                    info.speed = Some((downloaded - previous) as f64 / elapsed);
                }
            }
        }

        if info.eta.is_none() {
            if let (Some(speed), Some(total), Some(downloaded)) =
                (info.speed, info.total_bytes, info.downloaded_bytes)
            {
                if speed > 0.0 && total > downloaded {
                    info.eta = Some(((total - downloaded) as f64 / speed).round() as u64);
                }
            }
        }

        if let Some(downloaded) = info.downloaded_bytes {
            self.last_downloaded = Some(downloaded);
            self.last_instant = Instant::now();
        }

        info
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub request: DownloadRequest,
    pub context: DownloadContext,
}

struct Inner {
    busy: bool,
    child: Option<Child>,
    queue: VecDeque<Job>,
}

struct Shared {
    tx: Sender<DownloadEvent>,
    inner: Mutex<Inner>,
    ytdlp: Mutex<YtDlp>,
    ffmpeg_dir: Mutex<Option<PathBuf>>,
    cancel: AtomicBool,
}

/// Threaded yt-dlp runner with cancel and sequential queue support.
pub struct DownloaderService {
    shared: Arc<Shared>,
}

impl DownloaderService {
    /// Creates the service plus the receiver that every event is delivered on.
    pub fn new(ytdlp: YtDlp, ffmpeg_dir: Option<PathBuf>) -> (Self, Receiver<DownloadEvent>) {
        let (tx, rx) = channel();
        let service = Self {
            shared: Arc::new(Shared {
                tx,
                inner: Mutex::new(Inner {
                    busy: false,
                    child: None,
                    queue: VecDeque::new(),
                }),
                ytdlp: Mutex::new(ytdlp),
                ffmpeg_dir: Mutex::new(ffmpeg_dir),
                cancel: AtomicBool::new(false),
            }),
        };
        (service, rx)
    }

    pub fn is_busy(&self) -> bool {
        self.shared
            .inner
            .lock()
            .map(|inner| inner.busy)
            .unwrap_or(false)
    }

    pub fn queue_size(&self) -> usize {
        self.shared
            .inner
            .lock()
            .map(|inner| inner.queue.len())
            .unwrap_or(0)
    }

    /// Points the queue at a freshly located yt-dlp binary.
    pub fn set_ytdlp(&self, ytdlp: YtDlp) {
        if let Ok(mut slot) = self.shared.ytdlp.lock() {
            *slot = ytdlp;
        }
    }

    pub fn set_ffmpeg_dir(&self, dir: Option<PathBuf>) {
        if let Ok(mut slot) = self.shared.ffmpeg_dir.lock() {
            *slot = dir;
        }
    }

    /// Starts a job, or queues it when a download is already running.
    pub fn start(&self, job: Job) -> bool {
        {
            let Ok(mut inner) = self.shared.inner.lock() else {
                return false;
            };
            if inner.busy {
                inner.queue.push_back(job);
                return true;
            }
            inner.busy = true;
        }

        self.shared.cancel.store(false, Ordering::SeqCst);
        spawn_job(Arc::clone(&self.shared), job);
        true
    }

    /// Cancels the running download, kills yt-dlp, and drops queued jobs.
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::SeqCst);
        if let Ok(mut inner) = self.shared.inner.lock() {
            inner.queue.clear();
            if let Some(child) = inner.child.as_mut() {
                let _ = child.kill();
            }
        }
    }
}

fn spawn_job(shared: Arc<Shared>, job: Job) {
    std::thread::spawn(move || {
        let context = job.context;
        match execute_job(&shared, &job, context) {
            Err(message) => {
                let _ = shared.tx.send(DownloadEvent::Error { context, message });
            }
            Ok(()) => {
                let cancelled = shared.cancel.load(Ordering::SeqCst);
                let result = if cancelled {
                    DownloadResult {
                        success: false,
                        message: "Download canceled".to_string(),
                    }
                } else {
                    let _ = shared
                        .tx
                        .send(DownloadEvent::Log("Download completed.".to_string()));
                    DownloadResult {
                        success: true,
                        message: "Download completed".to_string(),
                    }
                };
                let _ = shared.tx.send(DownloadEvent::Done { context, result });
            }
        }
        finalize(&shared);
    });
}

fn finalize(shared: &Arc<Shared>) {
    let next = {
        let Ok(mut inner) = shared.inner.lock() else {
            return;
        };
        inner.child = None;
        inner.busy = false;
        if shared.cancel.load(Ordering::SeqCst) {
            inner.queue.clear();
        }
        inner.queue.pop_front()
    };

    if let Some(job) = next {
        shared.cancel.store(false, Ordering::SeqCst);
        if let Ok(mut inner) = shared.inner.lock() {
            inner.busy = true;
        }
        spawn_job(Arc::clone(shared), job);
    }
}

fn kill_tracked_child(shared: &Arc<Shared>) {
    if let Ok(mut inner) = shared.inner.lock() {
        if let Some(child) = inner.child.as_mut() {
            let _ = child.kill();
        }
    }
}

fn execute_job(shared: &Arc<Shared>, job: &Job, context: DownloadContext) -> Result<(), String> {
    let tx = shared.tx.clone();
    let _ = tx.send(DownloadEvent::Log(format!(
        "Starting yt-dlp for URL: {}",
        job.request.url
    )));

    let ytdlp = match shared.ytdlp.lock() {
        Ok(slot) => slot.clone(),
        Err(_) => return Err("yt-dlp configuration was poisoned".to_string()),
    };
    if !ytdlp.is_available() {
        return Err(ytdlp.missing_message());
    }

    let ffmpeg_dir = shared.ffmpeg_dir.lock().ok().and_then(|slot| slot.clone());
    let mut args = job.request.build_args(ffmpeg_dir.as_deref());
    match run_ytdlp(shared, &ytdlp, &args, context, &tx) {
        Ok(()) => Ok(()),
        Err(message) if runtime::is_cookie_failure(&message) => {
            // yt-dlp sets exit code 1 for a non-fatal keyring ERROR even when the media was
            // downloaded. Retry once with the documented --no-* cookie overrides appended last.
            let _ = tx.send(DownloadEvent::Log(
                "COOKIES: keyring failed; retrying without browser cookies (--no-cookies-from-browser / --no-cookies)."
                    .to_string(),
            ));
            args = cookie_retry_args(&args, &job.request.url);
            run_ytdlp(shared, &ytdlp, &args, context, &tx)
        }
        Err(message) => Err(message),
    }
}

/// Official `--no-*` overrides appended last (before the URL) for a cookie-failure retry.
fn cookie_retry_args(args: &[String], url: &str) -> Vec<String> {
    let mut retry = args.to_vec();
    if retry.last().map(String::as_str) == Some(url) {
        retry.pop();
    }
    retry.push("--no-cookies-from-browser".to_string());
    retry.push("--no-cookies".to_string());
    retry.push(url.to_string());
    retry
}

/// One yt-dlp invocation: streams stdout/stderr to the UI and returns the real failure reason.
fn run_ytdlp(
    shared: &Arc<Shared>,
    ytdlp: &YtDlp,
    args: &[String],
    context: DownloadContext,
    tx: &Sender<DownloadEvent>,
) -> Result<(), String> {
    let mut command = ytdlp.command();
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|err| format!("Unable to start yt-dlp: {err}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "yt-dlp stdout was unavailable".to_string())?;
    let stderr = child.stderr.take();

    if let Ok(mut inner) = shared.inner.lock() {
        inner.child = Some(child);
    }

    let stderr_lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let stderr_handle = stderr.map(|handle| {
        let stderr_tx = tx.clone();
        let lines = Arc::clone(&stderr_lines);
        std::thread::spawn(move || {
            for line in BufReader::new(handle).lines().map_while(Result::ok) {
                let trimmed = line.trim_end();
                if !trimmed.is_empty() {
                    let _ = stderr_tx.send(DownloadEvent::Log(trimmed.to_string()));
                    if let Ok(mut guard) = lines.lock() {
                        guard.push(trimmed.to_string());
                        if guard.len() > 80 {
                            guard.remove(0);
                        }
                    }
                }
            }
        })
    });

    let mut tracker = SpeedTracker::new();
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if shared.cancel.load(Ordering::SeqCst) {
            break;
        }
        if let Some(info) = parse_progress_line(&line) {
            if let Some(total) = info.total_bytes {
                if !is_download_size_allowed(Some(total)) {
                    let message = format!(
                        "Download size exceeds maximum allowed ({} GB).",
                        MAX_DOWNLOAD_SIZE / (1024 * 1024 * 1024)
                    );
                    let _ = tx.send(DownloadEvent::Log(message.clone()));
                    kill_tracked_child(shared);
                    return Err(message);
                }
            }
            let info = tracker.enrich(info);
            let _ = tx.send(DownloadEvent::Progress { context, info });
        } else {
            let trimmed = line.trim_end();
            if !trimmed.is_empty() {
                let _ = tx.send(DownloadEvent::Log(trimmed.to_string()));
            }
        }
    }

    if let Some(handle) = stderr_handle {
        let _ = handle.join();
    }

    let exit = {
        let mut inner = match shared.inner.lock() {
            Ok(inner) => inner,
            Err(_) => return Err("download state was poisoned".to_string()),
        };
        inner.child.take().map(|mut child| child.wait())
    };

    if shared.cancel.load(Ordering::SeqCst) {
        return Ok(());
    }

    match exit {
        Some(Ok(status)) if status.success() => Ok(()),
        Some(Ok(status)) => {
            let code = status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "unknown".to_string());
            let message = format!("yt-dlp exited with status {code}");
            let detail = stderr_lines
                .lock()
                .ok()
                .and_then(|guard| last_error_line(&guard));
            Err(match detail {
                Some(detail) => format!("{message}: {detail}"),
                None => message,
            })
        }
        Some(Err(err)) => Err(format!("Unable to wait for yt-dlp: {err}")),
        None => Err("yt-dlp process was not tracked".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_request(mode: DownloadMode) -> DownloadRequest {
        DownloadRequest {
            url: "https://example.com/video".to_string(),
            mode,
            save_dir: PathBuf::from("/tmp/downloads"),
            ..Default::default()
        }
    }

    fn has_pair(args: &[String], flag: &str, value: &str) -> bool {
        args.windows(2)
            .any(|pair| pair[0] == flag && pair[1] == value)
    }

    /// Path separators differ between Windows and Unix; build expectations the same way
    /// `build_args` does so these tests validate arguments on every platform.
    fn output_in(dir: &Path, template: &str) -> String {
        dir.join(template).to_string_lossy().to_string()
    }

    #[test]
    fn builds_video_arguments() {
        let args = base_request(DownloadMode::Video).build_args(Some(Path::new("/usr/bin")));
        assert!(args.contains(&"--no-playlist".to_string()));
        assert!(has_pair(&args, "--format", "bestvideo*+bestaudio/best"));
        assert!(has_pair(&args, "--merge-output-format", "mp4"));
        assert!(has_pair(&args, "--ffmpeg-location", "/usr/bin"));
        assert!(!args.contains(&"--embed-metadata".to_string()));
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://example.com/video")
        );
        assert!(args.iter().any(|arg| arg.contains("STREAMNEST-DL")));
    }

    #[test]
    fn uses_documented_output_template_and_explicit_cookie_flags() {
        let args = base_request(DownloadMode::Video).build_args(None);
        assert!(has_pair(
            &args,
            "--output",
            &output_in(&PathBuf::from("/tmp/downloads"), OUTPUT_TEMPLATE)
        ));
        // "Use Title as file name": no [%(id)s] suffix. The template precision matches the
        // trim so a long Unicode title never exceeds the filesystem's byte limit.
        let template = args
            .iter()
            .skip_while(|arg| arg.as_str() != "--output")
            .nth(1)
            .expect("output template");
        assert!(!template.contains("[%(id)s]"));
        assert!(template.contains(".60s"));
        assert!(args.contains(&"--windows-filenames".to_string()));
        // Restricted filenames would reduce a Bengali/Arabic/CJK title to "_".
        assert!(!args.contains(&"--restrict-filenames".to_string()));
        assert!(has_pair(&args, "--trim-filenames", TEMPLATE_TITLE_CHARS));
        assert!(has_pair(&args, "--output-na-placeholder", "streamnest"));
        assert!(args.contains(&"--no-cookies-from-browser".to_string()));
        assert!(args.contains(&"--no-cookies".to_string()));

        let mut request = base_request(DownloadMode::Video);
        request.cookies_from_browser = Some("chrome+basictext".to_string());
        request.cookies_file = Some("/tmp/cookies.txt".to_string());
        request.add_metadata = true;
        let args = request.build_args(None);
        assert!(has_pair(
            &args,
            "--cookies-from-browser",
            "chrome+basictext"
        ));
        assert!(has_pair(&args, "--cookies", "/tmp/cookies.txt"));
        assert!(args.contains(&"--embed-metadata".to_string()));
        assert!(!args.contains(&"--no-cookies-from-browser".to_string()));
    }

    #[test]
    fn cookie_retry_appends_official_overrides_before_the_url() {
        let args = base_request(DownloadMode::Video).build_args(None);
        let url = "https://example.com/video";
        let retry = cookie_retry_args(&args, url);
        let url_pos = retry.iter().rposition(|arg| arg == url).expect("url last");
        assert!(retry[..url_pos].contains(&"--no-cookies-from-browser".to_string()));
        assert!(retry[..url_pos].contains(&"--no-cookies".to_string()));
        assert!(!retry[url_pos..].contains(&"--no-cookies-from-browser".to_string()));
        assert_eq!(retry.iter().filter(|arg| *arg == url).count(), 1);
        // Original --cookies-from-browser (if any) stays earlier so the --no-* flag wins.
        let overrides = retry
            .iter()
            .position(|arg| arg == "--no-cookies-from-browser")
            .unwrap();
        if let Some(original) = retry.iter().position(|arg| arg == "--cookies-from-browser") {
            assert!(original < overrides);
        }
    }

    #[test]
    fn reports_the_real_stderr_error_line() {
        let lines = vec![
            "[youtube] Extracting URL".to_string(),
            "ERROR: Postprocessing: ffmpeg failed".to_string(),
            "[Metadata] Adding metadata".to_string(),
        ];
        assert_eq!(
            last_error_line(&lines).as_deref(),
            Some("ERROR: Postprocessing: ffmpeg failed")
        );
        let cookie = vec![
            "ERROR: secretstorage not available as the `secretstorage` module is not installed"
                .to_string(),
        ];
        assert!(last_error_line(&cookie).is_some());
        assert_eq!(last_error_line(&[]), None);
    }

    #[test]
    fn builds_audio_arguments() {
        let mut request = base_request(DownloadMode::Audio);
        request.embed_thumbnail = true;
        let args = request.build_args(None);
        assert!(args.contains(&"--extract-audio".to_string()));
        assert!(has_pair(&args, "--audio-format", "mp3"));
        assert!(has_pair(&args, "--format", "bestaudio/best"));
        assert!(args.contains(&"--embed-thumbnail".to_string()));
        assert!(!args.contains(&"--merge-output-format".to_string()));
    }

    #[test]
    fn legacy_ytdlp_requests_only_use_supported_flags() {
        let mut request = base_request(DownloadMode::Video);
        request.supports_ejs_flags = false;
        request.js_runtimes = Some("deno:/bin/deno".to_string());
        request.remote_components = Some("ejs:github".to_string());
        request.subtitles = true;
        request.thumbnails = true;
        let args = request.build_args(None);
        for unsupported in [
            "--no-js-runtimes",
            "--js-runtimes",
            "--remote-components",
            "--no-remote-components",
            "--no-cookies-from-browser",
        ] {
            assert!(
                !args.iter().any(|arg| arg == unsupported),
                "legacy build would reject {unsupported}"
            );
        }
        // Downloads still work: title-based output, cookies disabled and all classic features.
        assert!(has_pair(
            &args,
            "--output",
            &output_in(&PathBuf::from("/tmp/downloads"), OUTPUT_TEMPLATE)
        ));
        assert!(args.contains(&"--no-cookies".to_string()));
        assert!(args.contains(&"--windows-filenames".to_string()));
        assert!(args.contains(&"--write-subs".to_string()));
        assert!(args.contains(&"--write-thumbnail".to_string()));
        assert!(has_pair(&args, "--format", "bestvideo*+bestaudio/best"));
    }

    #[test]
    fn builds_playlist_arguments() {
        let mut request = base_request(DownloadMode::Playlist);
        request.playlist_items = Some("1,3,7-10".to_string());
        request.playlist_start = Some(2);
        request.playlist_end = Some(9);
        request.skip_unavailable = true;
        request.no_abort_on_error = true;
        request.playlist_reverse = true;
        let args = request.build_args(None);
        assert!(!args.contains(&"--no-playlist".to_string()));
        assert!(has_pair(&args, "--playlist-items", "1,3,7-10"));
        assert!(has_pair(&args, "--playlist-start", "2"));
        assert!(has_pair(&args, "--playlist-end", "9"));
        assert!(args.contains(&"--ignore-errors".to_string()));
        assert!(args.contains(&"--skip-unavailable".to_string()));
        assert!(args.contains(&"--no-abort-on-error".to_string()));
        assert!(args.contains(&"--playlist-reverse".to_string()));
    }

    #[test]
    fn passes_every_detected_js_runtime_in_documented_order() {
        let mut request = base_request(DownloadMode::Video);
        request.js_runtimes = Some("deno:/bin/deno, node".to_string());
        let args = request.build_args(None);
        let no_js = args
            .iter()
            .position(|arg| arg == "--no-js-runtimes")
            .expect("no-js-runtimes");
        let first = args
            .iter()
            .position(|arg| arg == "--js-runtimes")
            .expect("js-runtimes");
        assert!(no_js < first);
        assert!(has_pair(&args, "--js-runtimes", "deno:/bin/deno"));
        assert!(has_pair(&args, "--js-runtimes", "node"));
        assert!(args.iter().filter(|arg| *arg == "--js-runtimes").count() == 2);
    }

    #[test]
    fn enables_documented_ejs_remote_components() {
        let args = base_request(DownloadMode::Video).build_args(None);
        assert!(has_pair(&args, "--remote-components", "ejs:github"));

        let mut request = base_request(DownloadMode::Video);
        request.remote_components = Some("none".to_string());
        let args = request.build_args(None);
        assert!(args.contains(&"--no-remote-components".to_string()));
        assert!(!args.contains(&"--remote-components".to_string()));
    }

    #[test]
    fn does_not_add_runtime_flags_when_none_configured() {
        let args = base_request(DownloadMode::Video).build_args(None);
        assert!(!args.contains(&"--js-runtimes".to_string()));
        assert!(!args.contains(&"--no-js-runtimes".to_string()));
    }

    #[test]
    fn ignores_empty_optional_values() {
        let mut request = base_request(DownloadMode::Video);
        request.proxy = Some("   ".to_string());
        request.rate_limit = Some(String::new());
        let args = request.build_args(None);
        assert!(!args.contains(&"--proxy".to_string()));
        assert!(!args.contains(&"--limit-rate".to_string()));
    }

    #[test]
    fn parses_download_progress() {
        let line = "STREAMNEST-DL|downloading|1048576|4194304|NA|524288.0|6|25.0%|/tmp/clip.mp4";
        let info = parse_progress_line(line).expect("progress should parse");
        assert_eq!(info.status, ProgressStatus::Downloading);
        assert_eq!(info.downloaded_bytes, Some(1048576));
        assert_eq!(info.total_bytes, Some(4194304));
        assert_eq!(info.speed, Some(524288.0));
        assert_eq!(info.eta, Some(6));
        assert!((info.percent - 0.25).abs() < 0.001);
        assert_eq!(info.filename.as_deref(), Some("/tmp/clip.mp4"));
    }

    #[test]
    fn uses_estimate_when_total_missing() {
        let line = "STREAMNEST-DL|downloading|2048|NA|4096|NA|NA|50.0%|NA";
        let info = parse_progress_line(line).expect("progress should parse");
        assert_eq!(info.total_bytes, Some(4096));
        assert!((info.percent - 0.5).abs() < 0.001);
        assert!(info.filename.is_none());
    }

    #[test]
    fn parses_finished_and_postprocessing() {
        let finished =
            parse_progress_line("STREAMNEST-DL|finished|500|500|NA|NA|NA|100.0%|/tmp/a.mp4")
                .expect("finished");
        assert_eq!(finished.status, ProgressStatus::Finished);
        assert!((finished.percent - 1.0).abs() < f32::EPSILON);

        let post = parse_progress_line("STREAMNEST-PP|started").expect("postprocess");
        assert_eq!(post.status, ProgressStatus::Postprocessing);
    }

    #[test]
    fn ignores_non_progress_lines() {
        assert!(parse_progress_line("[youtube] Extracting URL").is_none());
        assert!(parse_progress_line("").is_none());
    }

    #[test]
    fn derives_speed_when_missing() {
        let mut tracker = SpeedTracker::new();
        let first = tracker.enrich(
            parse_progress_line("STREAMNEST-DL|downloading|0|1000|NA|NA|NA|0%|NA").unwrap(),
        );
        assert_eq!(first.speed, None);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let second = tracker.enrich(
            parse_progress_line("STREAMNEST-DL|downloading|500|1000|NA|NA|NA|50%|NA").unwrap(),
        );
        assert!(second.speed.unwrap_or(0.0) > 0.0);
    }

    #[test]
    fn unicode_title_stem_is_used_as_the_output_name() {
        let dir = std::env::temp_dir().join(format!("streamnest-args-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut request = base_request(DownloadMode::Video);
        request.save_dir = dir.clone();
        request.output_stem = Some("আর কোনো ছাড় নয়".to_string());
        let args = request.build_args(None);
        let expected = output_in(&dir, "আর কোনো ছাড় নয়.%(ext)s");
        assert!(has_pair(&args, "--output", &expected));
        assert!(!args.iter().any(|arg| arg.contains("--restrict-filenames")));
        // Explicit stems are byte-capped in Rust; the 120-char trim must not shorten them.
        assert!(has_pair(&args, "--trim-filenames", "120"));

        std::fs::write(dir.join("আর কোনো ছাড় নয়.mp4"), b"video").unwrap();
        let args = request.build_args(None);
        let expected = output_in(&dir, "আর কোনো ছাড় নয়-2.%(ext)s");
        assert!(has_pair(&args, "--output", &expected));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn playlists_get_the_official_autonumber_collision_guard() {
        let mut request = base_request(DownloadMode::Playlist);
        request.output_stem = Some("Ignored for playlists".to_string());
        let args = request.build_args(None);
        assert!(has_pair(&args, "--autonumber-size", "1"));
        assert!(has_pair(
            &args,
            "--output",
            &output_in(&PathBuf::from("/tmp/downloads"), PLAYLIST_OUTPUT_TEMPLATE)
        ));
        assert!(has_pair(&args, "--trim-filenames", TEMPLATE_TITLE_CHARS));
    }

    #[test]
    fn template_titles_fit_the_filesystem_byte_limit() {
        let limit: usize = TEMPLATE_TITLE_CHARS.parse().unwrap();
        // yt-dlp truncates by characters; 4-byte UTF-8 glyphs are the worst case.
        let worst_case = "😀".repeat(limit);
        // Playlist guard + audio extension + .part resume suffix.
        let filename = format!("{worst_case}-1.m4a.part");
        assert!(filename.len() < 255, "{} bytes is too long", filename.len());
        assert!(OUTPUT_TEMPLATE.contains(".60s"));
        assert!(PLAYLIST_OUTPUT_TEMPLATE.contains(".60s"));
        assert!(filenames::MAX_STEM_BYTES + "-999.m4a.part".len() < 255);
    }
}
