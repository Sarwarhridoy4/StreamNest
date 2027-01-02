pub mod actions;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};

use crate::services::bridge;
use crate::services::downloader::{DownloadEvent, DownloaderService};
use crate::services::ffmpeg::{self, FfmpegInfo, InstallStep};
use crate::services::format_extractor::{
    FormatExtractor, MediaInfo, PlaylistEntry, PlaylistInfo, QualityOption,
};
use crate::services::runtime::{self, Environment, SetupReport};
use crate::services::thumbnail::ThumbnailData;
use crate::services::ytdlp::YtDlp;
use crate::state::{AppState, DownloadContext, HistoryEntry, ThemeMode};
use crate::theme;
use crate::ui;
use crate::utils::history_store::HistoryStore;
use crate::utils::settings_store::SettingsStore;
use std::sync::mpsc::Receiver as DownloadReceiver;

pub const SPLASH_DURATION: Duration = Duration::from_millis(1500);
pub const SETTINGS_DEBOUNCE_SECONDS: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Single,
    Playlist,
    History,
    About,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Single,
        Tab::Playlist,
        Tab::History,
        Tab::About,
        Tab::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Single => "Single",
            Tab::Playlist => "Playlist",
            Tab::History => "History",
            Tab::About => "About",
            Tab::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogKind {
    Ffmpeg,
    Ytdlp,
}

pub enum AppEvent {
    Formats(Result<MediaInfo, String>),
    Playlist(Result<PlaylistInfo, String>),
    Thumbnail {
        url: String,
        result: Result<ThumbnailData, String>,
    },
    FfmpegLog(String),
    FfmpegFinished(Result<String, String>),
    YtdlpVersion(Option<String>),
    YtdlpUpdated(Result<String, String>),
    AutoSetup(SetupReport),
    SecretstorageInstalled(Result<String, String>),
    Extension(bridge::ExtensionRequest),
}

pub struct MediaUi {
    pub quality_options: Vec<QualityOption>,
    pub is_playlist: bool,
}

pub struct PlaylistUi {
    pub url: String,
    pub range: String,
    pub entries: Vec<PlaylistEntry>,
    pub selected: BTreeSet<u32>,
    pub quality: String,
    pub quality_options: Vec<QualityOption>,
    pub status: String,
    pub progress: f32,
    pub live_status: String,
    pub current_file: String,
    pub speed: String,
    pub eta: String,
    pub loading: bool,
}

impl PlaylistUi {
    fn new() -> Self {
        Self {
            url: String::new(),
            range: String::new(),
            entries: Vec::new(),
            selected: BTreeSet::new(),
            quality: "best".to_string(),
            quality_options: vec![QualityOption::best(), QualityOption::worst()],
            status: "Load playlist to choose items.".to_string(),
            progress: 0.0,
            live_status: "Idle".to_string(),
            current_file: "-".to_string(),
            speed: String::new(),
            eta: String::new(),
            loading: false,
        }
    }
}

#[derive(Default)]
pub struct Logs {
    pub ffmpeg_install: Vec<String>,
    pub ytdlp: Vec<String>,
}

impl Logs {
    fn push_ffmpeg(&mut self, line: &str) {
        push_bounded(&mut self.ffmpeg_install, line, 600);
    }

    fn push_ytdlp(&mut self, line: &str) {
        push_bounded(&mut self.ytdlp, line, 1200);
    }
}

fn push_bounded(target: &mut Vec<String>, line: &str, limit: usize) {
    let trimmed = line.trim_end();
    if trimmed.is_empty() {
        return;
    }
    target.push(trimmed.to_string());
    if target.len() > limit {
        let excess = target.len() - limit;
        target.drain(0..excess);
    }
}

pub struct FfmpegUi {
    pub missing: bool,
    pub hint: String,
    pub supported: bool,
    pub running: bool,
    pub version: Option<String>,
    pub notice_shown: bool,
}

pub struct TextBuffers {
    pub media_url: String,
    pub save_dir: String,
    pub playlist_save_dir: String,
    pub subtitles_langs: String,
    pub cookies_file: String,
    pub proxy: String,
    pub playlist_start: String,
    pub playlist_end: String,
    pub rate_limit: String,
    pub sleep_interval: String,
    pub sleep_requests: String,
    pub download_archive: String,
    pub format_sort: String,
    pub max_downloads: String,
    pub js_runtimes: String,
    pub user_agent: String,
    pub referer: String,
    pub socket_timeout: String,
}

impl TextBuffers {
    fn from_state(state: &AppState) -> Self {
        let settings = &state.settings;
        Self {
            media_url: state.url.clone(),
            save_dir: state.save_directory.clone(),
            playlist_save_dir: state.playlist_save_directory.clone(),
            subtitles_langs: settings.subtitles_langs.clone(),
            cookies_file: settings.cookies_file.clone(),
            proxy: settings.proxy.clone(),
            playlist_start: optional_int_to_text(settings.playlist_start),
            playlist_end: optional_int_to_text(settings.playlist_end),
            rate_limit: settings.rate_limit.clone(),
            sleep_interval: optional_float_to_text(settings.sleep_interval),
            sleep_requests: optional_float_to_text(settings.sleep_requests),
            download_archive: settings.download_archive.clone(),
            format_sort: settings.format_sort.clone(),
            max_downloads: optional_int_to_text(settings.max_downloads),
            js_runtimes: settings.js_runtimes.clone(),
            user_agent: settings.user_agent.clone(),
            referer: settings.referer.clone(),
            socket_timeout: optional_float_to_text(settings.socket_timeout),
        }
    }
}

pub struct Toast {
    pub text: String,
    pub color: egui::Color32,
    pub until: f64,
}

/// GPU texture plus the original image bytes for the previewed thumbnail.
pub struct ThumbnailPreview {
    pub texture: Option<egui::TextureHandle>,
    pub url: String,
    pub bytes: Option<Vec<u8>>,
    pub loading: bool,
    pub error: Option<String>,
}

impl ThumbnailPreview {
    fn new() -> Self {
        Self {
            texture: None,
            url: String::new(),
            bytes: None,
            loading: false,
            error: None,
        }
    }
}

pub struct FolderPicker {
    pub for_playlist: bool,
    pub current: PathBuf,
    pub entries: Vec<PathBuf>,
    pub input: String,
    pub error: Option<String>,
}

/// Status of the automatic environment setup ("ready to use" bootstrap).
#[derive(Clone, Debug, Default)]
pub struct SetupState {
    pub running: bool,
    pub status: String,
    pub actions: Vec<String>,
    pub errors: Vec<String>,
    pub retry: Option<DownloadContext>,
    /// A cookie/keyring failure asked for "Fix automatically"; repair cookies before retrying.
    pub repair_cookies: bool,
}

#[derive(Clone, Debug)]
pub struct ResultDialog {
    pub title: String,
    pub message: String,
    /// When set, the dialog offers "Fix automatically" and "Open settings" for this context.
    pub fix_for: Option<DownloadContext>,
}

pub struct ViewState {
    pub show_welcome: bool,
    pub tab: Tab,
    pub result_dialog: Option<ResultDialog>,
    pub history_details: Option<HistoryEntry>,
    pub confirm_erase: bool,
    pub log_window: Option<LogKind>,
    pub ffmpeg_confirm: Option<Vec<InstallStep>>,
    pub ffmpeg_password: Option<String>,
    /// Password for a Linux system-wide secretstorage install (`sudo -S`).
    pub sudo_password: Option<String>,
    pub password_error: Option<String>,
    pub folder_picker: Option<FolderPicker>,
}

impl ViewState {
    fn new() -> Self {
        Self {
            show_welcome: true,
            tab: Tab::Single,
            result_dialog: None,
            history_details: None,
            confirm_erase: false,
            log_window: None,
            ffmpeg_confirm: None,
            ffmpeg_password: None,
            sudo_password: None,
            password_error: None,
            folder_picker: None,
        }
    }
}

pub struct StreamNestApp {
    pub state: AppState,
    pub view: ViewState,
    pub text: TextBuffers,
    pub media: MediaUi,
    pub playlist: PlaylistUi,
    pub logs: Logs,
    pub ffmpeg: FfmpegUi,
    pub theme_mode: ThemeMode,
    pub system_dark: bool,
    pub applied_dark: Option<bool>,
    pub downloader: DownloaderService,
    pub extractor: FormatExtractor,
    pub ytdlp: YtDlp,
    pub ytdlp_version: String,
    pub history_store: HistoryStore,
    pub settings_store: SettingsStore,
    pub tx: Sender<AppEvent>,
    pub rx: Receiver<AppEvent>,
    pub download_rx: DownloadReceiver<DownloadEvent>,
    pub toasts: Vec<Toast>,
    pub settings_dirty_at: Option<f64>,
    pub pending_install_plan: Option<Vec<InstallStep>>,
    pub splash_started: Instant,
    pub splash_done: bool,
    pub logo: Option<egui::TextureHandle>,
    pub thumbnail: ThumbnailPreview,
    pub environment: Environment,
    pub setup: SetupState,
}

impl StreamNestApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Install Inter before any text is laid out in the first frame.
        theme::install_fonts(&cc.egui_ctx);
        let ytdlp = YtDlp::locate();
        let ffmpeg_info: FfmpegInfo = ffmpeg::detect();
        let ffmpeg_dir = ffmpeg_info
            .bin_path
            .as_ref()
            .and_then(|path| path.parent().map(PathBuf::from));

        let (tx, rx) = channel();
        let history_store = HistoryStore::new();
        let settings_store = SettingsStore::new();

        let mut state = AppState::new();
        if let Some(settings) = settings_store.load() {
            state.settings = settings;
        }
        state.history = history_store.load();
        state.status_text = if ffmpeg_info.found {
            "Ready.".to_string()
        } else {
            "FFmpeg not found. Install it to ensure merge/extract features work.".to_string()
        };

        let text = TextBuffers::from_state(&state);
        let hint = if ffmpeg_info.found {
            match &ffmpeg_info.version {
                Some(version) => format!("FFmpeg {version} detected."),
                None => "FFmpeg detected (version unknown).".to_string(),
            }
        } else {
            ffmpeg::install_hint()
        };

        let logo = image::load_from_memory(include_bytes!("../../assets/icon.png"))
            .ok()
            .map(|loaded| {
                let rgba = loaded.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let pixels = rgba.into_raw();
                cc.egui_ctx.load_texture(
                    "streamnest-logo",
                    egui::ColorImage::from_rgba_unmultiplied(size, &pixels),
                    egui::TextureOptions::LINEAR,
                )
            });

        {
            let tx = tx.clone();
            let ytdlp = ytdlp.clone();
            std::thread::spawn(move || {
                let version = ytdlp.version();
                let _ = tx.send(AppEvent::YtdlpVersion(version));
            });
        }

        let (downloader, download_rx) = DownloaderService::new(ytdlp.clone(), ffmpeg_dir);

        // Fast synchronous detection so downloads/extension links have runtime and EJS flags
        // from the very first frame; the slower install/update runs in start_auto_setup().
        let environment = runtime::Environment::detect();

        let mut app = Self {
            state,
            view: ViewState::new(),
            text,
            media: MediaUi {
                quality_options: vec![QualityOption::best(), QualityOption::worst()],
                is_playlist: false,
            },
            playlist: PlaylistUi::new(),
            logs: Logs::default(),
            ffmpeg: FfmpegUi {
                missing: !ffmpeg_info.found,
                hint,
                supported: ffmpeg::supports_auto_install(),
                running: false,
                version: ffmpeg_info
                    .version
                    .as_ref()
                    .map(|version| version.to_string()),
                notice_shown: false,
            },
            theme_mode: ThemeMode::System,
            system_dark: cc.egui_ctx.style_of(cc.egui_ctx.theme()).visuals.dark_mode,
            applied_dark: None,
            downloader,
            extractor: FormatExtractor::new(ytdlp.clone()),
            ytdlp,
            ytdlp_version: String::new(),
            history_store,
            settings_store,
            tx,
            rx,
            download_rx,
            toasts: Vec::new(),
            settings_dirty_at: None,
            pending_install_plan: None,
            splash_started: Instant::now(),
            splash_done: false,
            logo,
            thumbnail: ThumbnailPreview::new(),
            environment,
            setup: SetupState::default(),
        };

        // Ship the companion extension with the app and accept links from major browsers.
        bridge::install_files();
        let (bridge_tx, bridge_rx) = channel();
        bridge::start(bridge_tx);
        {
            let tx = app.tx.clone();
            std::thread::spawn(move || {
                while let Ok(request) = bridge_rx.recv() {
                    if tx.send(AppEvent::Extension(request)).is_err() {
                        break;
                    }
                }
            });
        }
        app.refresh_extractor_options();
        app.start_auto_setup();
        app
    }

    fn dark_mode(&self, _ctx: &egui::Context) -> bool {
        match self.theme_mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => self.system_dark,
        }
    }

    pub fn set_status(&mut self, message: impl Into<String>) {
        self.state.status_text = message.into();
    }

    pub fn set_playlist_status(&mut self, message: impl Into<String>) {
        self.playlist.status = message.into();
    }

    pub fn show_toast(&mut self, message: impl Into<String>, color: egui::Color32) {
        self.toasts.push(Toast {
            text: message.into(),
            color,
            until: 0.0,
        });
    }

    pub fn push_ytdlp_log(&mut self, line: impl AsRef<str>) {
        self.logs.push_ytdlp(line.as_ref());
    }

    pub fn push_ffmpeg_log(&mut self, line: impl AsRef<str>) {
        self.logs.push_ffmpeg(line.as_ref());
    }

    pub fn mark_settings_dirty(&mut self, ctx: &egui::Context) {
        self.settings_dirty_at = Some(ctx.input(|input| input.time));
    }

    pub fn save_settings(&mut self) {
        self.settings_dirty_at = None;
        if let Err(error) = self.settings_store.save(&self.state.settings) {
            self.state.status_text = format!("Failed to persist encrypted settings: {error}");
        }
    }

    fn flush_settings_if_due(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        if let Some(since) = self.settings_dirty_at {
            if now - since >= SETTINGS_DEBOUNCE_SECONDS {
                self.save_settings();
            }
        }
    }

    pub fn reload_settings_buffers(&mut self) {
        self.text = TextBuffers::from_state(&self.state);
    }

    pub fn save_history(&mut self) {
        if let Err(error) = self.history_store.save(&self.state.history) {
            self.set_status(format!("Failed to persist encrypted history: {error}"));
        }
    }

    pub fn update_estimated_size(&mut self) {
        let selected = self
            .media
            .quality_options
            .iter()
            .find(|option| option.value == self.state.quality);
        self.state.estimated_size_text = match selected.and_then(|option| option.filesize) {
            Some(size) => format!(
                "Estimated size: {}",
                crate::utils::file_manager::format_bytes(Some(size as f64))
            ),
            None => "Estimated size: Unknown".to_string(),
        };
    }

    fn pump_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                AppEvent::Formats(result) => self.handle_formats(result),
                AppEvent::Playlist(result) => self.handle_playlist(result),
                AppEvent::Thumbnail { url, result } => self.handle_thumbnail(url, result, ctx),
                AppEvent::FfmpegLog(line) => self.push_ffmpeg_log(line),
                AppEvent::FfmpegFinished(result) => self.handle_ffmpeg_finished(result),
                AppEvent::YtdlpVersion(version) => {
                    self.ytdlp_version = version.clone().unwrap_or_default();
                    // EJS flags depend on the yt-dlp version; keep metadata dumps working on
                    // older Windows/PATH builds that reject --js-runtimes.
                    self.refresh_extractor_options();
                    match version {
                        Some(version) => {
                            self.push_ytdlp_log(format!(
                                "yt-dlp version {version} loaded successfully."
                            ));
                            if let Some(age) = crate::services::ytdlp::YtDlp::version_age_days(&version)
                            {
                                if age > 90 {
                                    self.push_ytdlp_log(format!(
                                        "WARNING: Your yt-dlp version is {age} days old. HTTP 403 errors are usually fixed by updating: Settings -> Install / update yt-dlp."
                                    ));
                                    self.show_toast(
                                        "yt-dlp is out of date - update it from Settings for reliable downloads.",
                                        theme::WARNING,
                                    );
                                }
                            }
                        }
                        None => self.push_ytdlp_log(format!(
                            "yt-dlp was not found. Download the standalone binary from {} or use Settings -> Install / update yt-dlp.",
                            crate::services::ytdlp::YtDlp::download_url()
                        )),
                    }
                }
                AppEvent::YtdlpUpdated(result) => {
                    match result {
                        Ok(message) => {
                            self.reload_ytdlp();
                            self.set_status(message);
                            self.show_toast("yt-dlp updated successfully.", theme::SUCCESS);
                        }
                        Err(message) => {
                            self.set_status(message.clone());
                            self.show_toast(message, theme::ERROR);
                        }
                    }
                    self.save_settings();
                }
                AppEvent::AutoSetup(report) => self.handle_auto_setup(report),
                AppEvent::SecretstorageInstalled(result) => {
                    self.handle_secretstorage_installed(result)
                }
                AppEvent::Extension(request) => self.handle_extension_request(request),
            }
            ctx.request_repaint();
        }

        while let Ok(event) = self.download_rx.try_recv() {
            self.handle_download_event(event);
            ctx.request_repaint();
        }
    }

    /// Turns a worker result into an egui texture; ignores results for an outdated URL.
    fn handle_thumbnail(
        &mut self,
        url: String,
        result: Result<ThumbnailData, String>,
        ctx: &egui::Context,
    ) {
        if url != self.state.thumbnail_url {
            return;
        }
        self.thumbnail.loading = false;
        match result {
            Ok(data) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [data.width as usize, data.height as usize],
                    &data.pixels,
                );
                self.thumbnail.texture = Some(ctx.load_texture(
                    "streamnest-thumbnail",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
                self.thumbnail.bytes = Some(data.bytes);
                self.thumbnail.error = None;
            }
            Err(message) => {
                self.thumbnail.texture = None;
                self.thumbnail.bytes = None;
                self.thumbnail.error = Some(message);
            }
        }
    }

    fn draw_top_bar(&mut self, root: &mut egui::Ui) {
        let dark = root.style().visuals.dark_mode;
        let theme_label = self.theme_mode.label().to_string();
        let show_back = !self.view.show_welcome;
        let mut toggle_theme = false;
        let mut back_to_welcome = false;

        egui::Panel::top("streamnest-header")
            .frame(
                egui::Frame::NONE
                    .fill(theme::card(dark))
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui::play_badge(ui, 26.0);
                    ui.add_space(4.0);
                    ui.allocate_ui(egui::vec2(180.0, 36.0), |ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("StreamNest").strong().size(18.0));
                            ui.label(
                                RichText::new("VIDEO · AUDIO · PLAYLISTS")
                                    .size(9.5)
                                    .color(theme::text_muted(dark)),
                            );
                        });
                    });
                    let mut draw_actions = |ui: &mut egui::Ui| {
                        if ui::secondary_button(ui, &theme_label, true) {
                            toggle_theme = true;
                        }
                        if show_back && ui::secondary_button(ui, "Home", true) {
                            back_to_welcome = true;
                        }
                    };
                    if ui.available_width() >= 260.0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            draw_actions(ui);
                        });
                    } else {
                        draw_actions(ui);
                    }
                });
            });

        if toggle_theme {
            self.theme_mode = self.theme_mode.next();
        }
        if back_to_welcome {
            self.view.show_welcome = true;
            self.view.tab = Tab::Single;
        }
    }

    fn draw_bottom_nav(&mut self, root: &mut egui::Ui) {
        let dark = root.style().visuals.dark_mode;
        let current = self.view.tab;
        let version_text = if self.ytdlp_version.is_empty() {
            "yt-dlp version unknown".to_string()
        } else {
            format!("yt-dlp v{}", self.ytdlp_version)
        };
        let mut requested: Option<Tab> = None;

        egui::Panel::bottom("streamnest-nav")
            .frame(
                egui::Frame::NONE
                    .fill(theme::card(dark))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for tab in Tab::ALL {
                        let selected = current == tab;
                        if ui::nav_item(ui, tab.label(), selected) {
                            requested = Some(tab);
                        }
                    }
                    if ui.available_width() > 190.0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(&version_text)
                                    .size(11.0)
                                    .color(theme::text_muted(dark)),
                            );
                        });
                    }
                });
            });

        if let Some(tab) = requested {
            self.view.tab = tab;
        }
    }

    fn draw_splash(&mut self, root: &mut egui::Ui) {
        let dark = root.style().visuals.dark_mode;
        let ctx = root.ctx().clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::background(dark)))
            .show(root, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.32).max(40.0));
                    ui::logo(ui, self.logo.as_ref(), 96.0);
                    ui.add_space(14.0);
                    ui.label(RichText::new("StreamNest").size(34.0).strong());
                    ui.label(
                        RichText::new("Preparing StreamNest...")
                            .size(14.0)
                            .color(theme::text_muted(dark)),
                    );
                    ui.add_space(20.0);
                    ui.add(egui::Spinner::new().size(26.0));
                });
            });

        if self.splash_started.elapsed() >= SPLASH_DURATION {
            self.splash_done = true;
        }
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn draw_toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        for toast in &mut self.toasts {
            if toast.until <= 0.0 {
                toast.until = now + 3.2;
            }
        }
        self.toasts.retain(|toast| toast.until > now);
        if self.toasts.is_empty() {
            return;
        }

        egui::Area::new(egui::Id::unique("streamnest-toasts"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -18.0))
            .show(ctx, |ui| {
                for toast in &self.toasts {
                    egui::Frame::NONE
                        .fill(toast.color)
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&toast.text)
                                    .color(egui::Color32::WHITE)
                                    .size(13.0),
                            );
                        });
                    ui.add_space(4.0);
                }
            });
        ctx.request_repaint_after(Duration::from_millis(120));
    }
}

impl eframe::App for StreamNestApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump_events(ctx);
        self.flush_settings_if_due(ctx);

        let dark = self.dark_mode(ctx);
        if self.applied_dark != Some(dark) {
            theme::apply(ctx, dark);
            self.applied_dark = Some(dark);
        }
    }

    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let dark = root.style().visuals.dark_mode;

        if !self.splash_done {
            self.draw_splash(root);
            return;
        }

        self.draw_top_bar(root);
        if !self.view.show_welcome {
            self.draw_bottom_nav(root);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::background(dark)))
            .show(root, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.view.show_welcome {
                            ui::welcome::draw(self, ui);
                        } else {
                            match self.view.tab {
                                Tab::Single => ui::single::draw(self, ui),
                                Tab::Playlist => ui::playlist::draw(self, ui),
                                Tab::History => ui::history::draw(self, ui),
                                Tab::About => ui::about::draw(self, ui),
                                Tab::Settings => ui::settings::draw(self, ui),
                            }
                        }
                    });
            });

        ui::dialogs::draw(self, &ctx);
        self.draw_toasts(&ctx);

        if self.state.is_downloading
            || self.playlist.loading
            || self.ffmpeg.running
            || self.thumbnail.loading
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

pub fn parse_optional_float(value: &str) -> Option<f64> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

pub fn parse_positive_int(value: &str) -> Option<u32> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<u32>().ok().filter(|number| *number > 0)
}

pub fn optional_float_to_text(value: Option<f64>) -> String {
    match value {
        Some(number) if number.fract() == 0.0 => format!("{}", number as i64),
        Some(number) => number.to_string(),
        None => String::new(),
    }
}

pub fn optional_int_to_text(value: Option<u32>) -> String {
    value.map(|number| number.to_string()).unwrap_or_default()
}
