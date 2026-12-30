use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::utils::file_manager::ensure_download_directory;
use crate::utils::validators::parse_url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadMode {
    Video,
    Audio,
    Playlist,
}

impl DownloadMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Playlist => "playlist",
        }
    }

    #[allow(dead_code)]
    pub fn from_str(value: &str) -> Self {
        match value {
            "audio" => Self::Audio,
            "playlist" => Self::Playlist,
            _ => Self::Video,
        }
    }

    pub fn is_audio(self) -> bool {
        matches!(self, Self::Audio)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadContext {
    Single,
    Playlist,
}

impl DownloadContext {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Playlist => "playlist",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

impl ThemeMode {
    /// Cycles System → Dark → Light → System, matching the original theme button.
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Theme: System",
            Self::Dark => "Theme: Dark",
            Self::Light => "Theme: Light",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub title: String,
    pub url: String,
    pub platform: String,
    pub mode: String,
    pub quality: String,
    pub save_directory: String,
    pub context: String,
    pub status: String,
    pub message: String,
}

impl HistoryEntry {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self {
            platform: "Unknown".to_string(),
            context: "single".to_string(),
            status: "success".to_string(),
            ..Default::default()
        }
    }

    pub fn is_playlist(&self) -> bool {
        self.context == "playlist"
    }

    pub fn platform_label(&self) -> &str {
        if self.platform.is_empty() {
            "Unknown"
        } else {
            &self.platform
        }
    }
}

/// Maps a URL host to a friendly platform label.
pub fn detect_platform_label(url: &str) -> String {
    let Some(parts) = parse_url(url) else {
        return "Unknown".to_string();
    };
    let host = parts.host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();

    if host.contains("youtube.com") || host.contains("youtu.be") {
        return "YouTube".to_string();
    }
    if host.contains("facebook.com") || host.contains("fb.watch") {
        return "Facebook".to_string();
    }
    if host.contains("instagram.com") {
        return "Instagram".to_string();
    }
    if host.contains("tiktok.com") {
        return "TikTok".to_string();
    }
    if host.contains("twitter.com") || host.contains("x.com") {
        return "X/Twitter".to_string();
    }
    if host.is_empty() {
        return "Unknown".to_string();
    }

    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() >= 2 {
        parts[parts.len() - 2].to_ascii_uppercase()
    } else {
        host.to_ascii_uppercase()
    }
}

pub fn utc_timestamp() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn new_entry_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        "{:x}{:04x}{:04x}",
        nanos,
        std::process::id() & 0xffff,
        sequence & 0xffff
    )
}

/// Every persistable yt-dlp option, encrypted at rest.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub subtitles_enabled: bool,
    pub embed_subtitles: bool,
    pub subtitles_langs: String,
    pub convert_subs: String,
    pub cookies_from_browser: String,
    pub cookies_file: String,
    pub proxy: String,
    pub thumbnails_enabled: bool,
    pub embed_thumbnail: bool,
    pub convert_thumbnails: String,
    pub playlist_start: Option<u32>,
    pub playlist_end: Option<u32>,
    pub skip_unavailable: bool,
    pub no_abort_on_error: bool,
    pub rate_limit: String,
    pub sleep_interval: Option<f64>,
    pub sleep_requests: Option<f64>,
    pub download_archive: String,
    pub format_sort: String,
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
    pub user_agent: String,
    pub referer: String,
    pub socket_timeout: Option<f64>,
    pub no_overwrites: bool,
    pub force_overwrites: bool,
    pub no_part: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            subtitles_enabled: false,
            embed_subtitles: false,
            subtitles_langs: String::new(),
            convert_subs: String::new(),
            cookies_from_browser: String::new(),
            cookies_file: String::new(),
            proxy: String::new(),
            thumbnails_enabled: false,
            embed_thumbnail: false,
            convert_thumbnails: String::new(),
            playlist_start: None,
            playlist_end: None,
            skip_unavailable: false,
            no_abort_on_error: false,
            rate_limit: String::new(),
            sleep_interval: None,
            sleep_requests: None,
            download_archive: String::new(),
            format_sort: String::new(),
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
            user_agent: String::new(),
            referer: String::new(),
            socket_timeout: None,
            no_overwrites: false,
            force_overwrites: false,
            no_part: false,
        }
    }
}

/// Shared application state: runtime status plus persisted settings.
pub struct AppState {
    pub url: String,
    pub mode: DownloadMode,
    pub quality: String,
    pub save_directory: String,
    pub playlist_save_directory: String,
    pub is_downloading: bool,
    pub is_fetching_formats: bool,
    pub progress: f32,
    pub status_text: String,
    pub speed_text: String,
    pub eta_text: String,
    pub estimated_size_text: String,
    pub media_title: String,
    pub thumbnail_url: String,
    pub history: Vec<HistoryEntry>,
    pub settings: Settings,
}

impl AppState {
    pub fn new() -> Self {
        let default_dir = ensure_download_directory(None)
            .to_string_lossy()
            .to_string();
        Self {
            url: String::new(),
            mode: DownloadMode::Video,
            quality: "best".to_string(),
            save_directory: default_dir.clone(),
            playlist_save_directory: default_dir,
            is_downloading: false,
            is_fetching_formats: false,
            progress: 0.0,
            status_text: "Idle".to_string(),
            speed_text: String::new(),
            eta_text: String::new(),
            estimated_size_text: String::new(),
            media_title: String::new(),
            thumbnail_url: String::new(),
            history: Vec::new(),
            settings: Settings::default(),
        }
    }

    pub fn push_history(&mut self, entry: HistoryEntry) {
        self.history.insert(0, entry);
        self.history.truncate(50);
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    pub fn reset_progress(&mut self, label: &str) {
        self.progress = 0.0;
        self.status_text = label.to_string();
        self.speed_text.clear();
        self.eta_text.clear();
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_cycles_through_three_states() {
        assert_eq!(ThemeMode::System.next(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.next(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.next(), ThemeMode::System);
    }

    #[test]
    fn detects_platform_labels() {
        assert_eq!(
            detect_platform_label("https://www.youtube.com/watch?v=1"),
            "YouTube"
        );
        assert_eq!(detect_platform_label("https://youtu.be/abc"), "YouTube");
        assert_eq!(
            detect_platform_label("https://www.instagram.com/reel/abc"),
            "Instagram"
        );
        assert_eq!(detect_platform_label("https://vimeo.com/123"), "VIMEO");
        assert_eq!(detect_platform_label("not a url"), "Unknown");
    }

    #[test]
    fn history_is_bounded_to_fifty_entries() {
        let mut state = AppState::new();
        for index in 0..60 {
            let mut entry = HistoryEntry::new();
            entry.title = format!("entry {index}");
            state.push_history(entry);
        }
        assert_eq!(state.history.len(), 50);
        assert_eq!(state.history[0].title, "entry 59");
    }

    #[test]
    fn entry_ids_are_unique() {
        let first = new_entry_id();
        let second = new_entry_id();
        assert_ne!(first, second);
    }
}
