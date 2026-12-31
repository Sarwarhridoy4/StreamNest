//! Automatic environment setup for yt-dlp.
//!
//! The flags and runtime names below follow the official yt-dlp documentation:
//! * `--js-runtimes RUNTIME[:PATH]` is repeatable; supported runtimes in priority order are
//!   `deno`, `node`, `quickjs`, `bun`, only `deno` is enabled by default, and
//!   `--no-js-runtimes` must be passed before enabling a lower-priority runtime.
//! * `--cookies-from-browser` supports `brave, chrome, chromium, edge, firefox, opera, safari,
//!   vivaldi, whale`.
//! * The official standalone yt-dlp executable bundles `yt-dlp-ejs`, so no
//!   `--remote-components` flag is needed; an installed JS runtime is what makes EJS usable.
//! * Minimum runtime versions come from `yt_dlp/utils/_jsruntime.py`: deno 2.3.0,
//!   node 22.0.0, quickjs 2023.12.9, bun 1.2.11.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::platform;
use crate::services::ytdlp::YtDlp;
use crate::state::Settings;

type Version = (u32, u32, u32);

struct RuntimeSpec {
    name: &'static str,
    bins: &'static [&'static str],
    min: Version,
}

/// In yt-dlp's priority order (highest first).
const RUNTIME_SPECS: [RuntimeSpec; 4] = [
    RuntimeSpec {
        name: "deno",
        bins: &["deno", "deno.exe"],
        min: (2, 3, 0),
    },
    RuntimeSpec {
        name: "node",
        bins: &["node", "node.exe"],
        min: (22, 0, 0),
    },
    RuntimeSpec {
        name: "quickjs",
        bins: &["qjs", "qjs.exe"],
        min: (2023, 12, 9),
    },
    RuntimeSpec {
        name: "bun",
        bins: &["bun", "bun.exe"],
        min: (1, 2, 11),
    },
];

/// Browsers accepted by `--cookies-from-browser`, with the locations used for detection.
struct BrowserSpec {
    key: &'static str,
    label: &'static str,
    bins: &'static [&'static str],
    unix_profiles: &'static [&'static str],
    unix_bins: &'static [&'static str],
    mac_apps: &'static [&'static str],
    win_paths: &'static [&'static str],
}

const BROWSER_SPECS: [BrowserSpec; 9] = [
    BrowserSpec {
        key: "chrome",
        label: "Chrome",
        bins: &[
            "google-chrome",
            "google-chrome-stable",
            "chrome",
            "chrome.exe",
        ],
        unix_profiles: &[
            ".config/google-chrome",
            "snap/chromium/common/chrome",
            ".var/app/com.google.Chrome/config/google-chrome",
        ],
        unix_bins: &["/opt/google/chrome/chrome", "/usr/bin/google-chrome-stable"],
        mac_apps: &["/Applications/Google Chrome.app"],
        win_paths: &[
            "Google/Chrome/Application/chrome.exe",
            "Google/Chrome/Application/chrome.exe",
        ],
    },
    BrowserSpec {
        key: "brave",
        label: "Brave",
        bins: &["brave-browser", "brave", "brave.exe"],
        unix_profiles: &[
            ".config/BraveSoftware/Brave-Browser",
            ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser",
        ],
        unix_bins: &["/opt/brave.com/brave/brave", "/usr/bin/brave-browser"],
        mac_apps: &["/Applications/Brave Browser.app"],
        win_paths: &["BraveSoftware/Brave-Browser/Application/brave.exe"],
    },
    BrowserSpec {
        key: "chromium",
        label: "Chromium",
        bins: &["chromium", "chromium-browser", "chromium.exe"],
        unix_profiles: &[
            ".config/chromium",
            "snap/chromium/common/chromium",
            ".var/app/org.chromium.Chromium/config/chromium",
        ],
        unix_bins: &["/usr/lib/chromium/chromium", "/snap/bin/chromium"],
        mac_apps: &["/Applications/Chromium.app"],
        win_paths: &["Chromium/Application/chrome.exe"],
    },
    BrowserSpec {
        key: "firefox",
        label: "Firefox",
        bins: &["firefox", "firefox.exe", "firefox-esr"],
        unix_profiles: &[
            ".mozilla/firefox",
            "snap/firefox/common/.mozilla/firefox",
            ".var/app/org.mozilla.firefox/.mozilla/firefox",
        ],
        unix_bins: &["/usr/lib/firefox/firefox", "/snap/bin/firefox"],
        mac_apps: &["/Applications/Firefox.app"],
        win_paths: &["Mozilla Firefox/firefox.exe"],
    },
    BrowserSpec {
        key: "edge",
        label: "Edge",
        bins: &["microsoft-edge", "microsoft-edge-stable", "msedge.exe"],
        unix_profiles: &[".config/microsoft-edge"],
        unix_bins: &["/opt/microsoft/msedge/msedge", "/usr/bin/microsoft-edge"],
        mac_apps: &["/Applications/Microsoft Edge.app"],
        win_paths: &["Microsoft/Edge/Application/msedge.exe"],
    },
    BrowserSpec {
        key: "opera",
        label: "Opera",
        bins: &["opera", "opera.exe"],
        unix_profiles: &[".config/opera"],
        unix_bins: &["/usr/lib/x86_64-linux-gnu/opera/opera"],
        mac_apps: &["/Applications/Opera.app"],
        win_paths: &["Opera Software/Opera Stable/opera.exe"],
    },
    BrowserSpec {
        key: "vivaldi",
        label: "Vivaldi",
        bins: &["vivaldi", "vivaldi.exe"],
        unix_profiles: &[".config/vivaldi"],
        unix_bins: &["/opt/vivaldi/vivaldi"],
        mac_apps: &["/Applications/Vivaldi.app"],
        win_paths: &["Vivaldi/Application/vivaldi.exe"],
    },
    BrowserSpec {
        key: "safari",
        label: "Safari",
        bins: &["safari"],
        unix_profiles: &[],
        unix_bins: &[],
        mac_apps: &["/Applications/Safari.app"],
        win_paths: &[],
    },
    BrowserSpec {
        key: "whale",
        label: "Whale",
        bins: &["whale", "naver-whale"],
        unix_profiles: &[".config/naver-whale"],
        unix_bins: &[],
        mac_apps: &["/Applications/Whale.app"],
        win_paths: &["Naver/Whale/Application/whale.exe"],
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsRuntime {
    pub name: String,
    pub path: PathBuf,
    pub version: String,
    pub supported: bool,
}

impl JsRuntime {
    /// Value for yt-dlp's `--js-runtimes RUNTIME[:PATH]`.
    ///
    /// yt-dlp splits on the first `:`, so Windows drive-letter paths cannot be used here;
    /// on Windows the plain runtime name is passed and yt-dlp resolves it from PATH.
    pub fn yt_dlp_value(&self) -> String {
        let path = self.path.to_string_lossy();
        if cfg!(windows) || path.contains(':') || path.is_empty() {
            self.name.clone()
        } else {
            format!("{}:{path}", self.name)
        }
    }

    pub fn display(&self) -> String {
        if self.version.is_empty() {
            self.name.clone()
        } else {
            format!("{} {}", self.name, self.version)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Browser {
    pub key: String,
    pub label: String,
    pub location: String,
}

/// Browsers accepted by `--cookies-from-browser` (official docs).
pub const SUPPORTED_BROWSERS: [&str; 9] = [
    "brave", "chrome", "chromium", "edge", "firefox", "opera", "safari", "vivaldi", "whale",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    pub runtimes: Vec<JsRuntime>,
    pub browsers: Vec<Browser>,
}

impl Environment {
    /// Scans PATH, common install locations and browser profiles without blocking the UI
    /// for more than a handful of fast `--version` probes.
    pub fn detect() -> Self {
        let mut env = Self::default();
        for spec in &RUNTIME_SPECS {
            if let Some(runtime) = detect_runtime(spec) {
                env.runtimes.push(runtime);
            }
        }
        for spec in &BROWSER_SPECS {
            if let Some(browser) = detect_browser(spec) {
                env.browsers.push(browser);
            }
        }
        env
    }

    pub fn best_runtime(&self) -> Option<&JsRuntime> {
        self.runtimes.iter().find(|runtime| runtime.supported)
    }

    pub fn recommended_runtime_value(&self) -> Option<String> {
        self.best_runtime().map(JsRuntime::yt_dlp_value)
    }

    /// One `--js-runtimes` value per supported runtime, highest priority first.
    pub fn runtime_values(&self) -> Vec<String> {
        self.runtimes
            .iter()
            .filter(|runtime| runtime.supported)
            .map(JsRuntime::yt_dlp_value)
            .collect()
    }

    pub fn first_browser(&self) -> Option<&Browser> {
        self.browsers.first()
    }
}

fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

fn runtime_candidates(spec: &RuntimeSpec) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    let tools = YtDlp::managed_dir();
    let home = home_dir();

    // Binaries installed by StreamNest itself take priority.
    for bin in spec.bins {
        paths.push(tools.join(bin));
    }
    for bin in spec.bins {
        if let Some(path) = platform::which(bin) {
            paths.push(path);
        }
    }
    if let Some(home) = &home {
        let dirs: &[&str] = &[
            ".deno/bin",
            ".local/bin",
            ".bun/bin",
            ".cargo/bin",
            "bin",
            ".nvm/versions/node/current/bin",
        ];
        for dir in dirs {
            for bin in spec.bins {
                paths.push(home.join(dir).join(bin));
            }
        }
        // nvm / fnm / volta installs keep node in versioned folders.
        for root in [
            "nvm/versions/node",
            ".volta/tools/image/node",
            ".local/share/mise/installs/node",
        ] {
            let root = home.join(root);
            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries.flatten() {
                    for bin in spec.bins {
                        paths.push(entry.path().join("bin").join(bin));
                    }
                }
            }
        }
    }
    for dir in [
        "/usr/local/bin",
        "/usr/bin",
        "/opt/homebrew/bin",
        "/snap/bin",
    ] {
        for bin in spec.bins {
            paths.push(Path::new(dir).join(bin));
        }
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        for bin in spec.bins {
            paths.push(PathBuf::from(&program_files).join("nodejs").join(bin));
        }
    }
    paths
}

fn detect_runtime(spec: &RuntimeSpec) -> Option<JsRuntime> {
    let mut seen = std::collections::BTreeSet::new();
    let mut fallback: Option<JsRuntime> = None;
    for path in runtime_candidates(spec) {
        if !path.is_file() || !seen.insert(path.clone()) {
            continue;
        }
        let output = probe_runtime(spec.name, &path);
        let version = output
            .as_deref()
            .and_then(extract_version)
            .unwrap_or_default();
        if output.is_none() {
            continue;
        }
        let supported = version_tuple(&version)
            .map(|version| version >= spec.min)
            .unwrap_or(true);
        let runtime = JsRuntime {
            name: spec.name.to_string(),
            path,
            version,
            supported,
        };
        if supported {
            return Some(runtime);
        }
        if fallback.is_none() {
            fallback = Some(runtime);
        }
    }
    fallback
}

fn probe_runtime(name: &str, path: &Path) -> Option<String> {
    let args: &[&str] = if name == "quickjs" {
        &["--help"]
    } else {
        &["--version"]
    };
    let output = Command::new(path)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let text = if text.trim().is_empty() {
        String::from_utf8_lossy(&output.stderr).to_string()
    } else {
        text.to_string()
    };
    let line = text.lines().next()?.trim().to_string();
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

/// Pulls the first dotted numeric token out of a `--version` line.
fn extract_version(line: &str) -> Option<String> {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        .map(|token| token.trim_start_matches('v'))
        .find(|token| {
            token.starts_with(|c: char| c.is_ascii_digit())
                && (token.contains('.') || token.contains('-'))
        })
        .map(str::to_string)
}

fn version_tuple(version: &str) -> Option<Version> {
    let mut numbers = [0u32; 3];
    let mut count = 0;
    for part in version.split(|c: char| !c.is_ascii_digit()) {
        if part.is_empty() || count >= 3 {
            continue;
        }
        numbers[count] = part.parse().ok()?;
        count += 1;
    }
    if count == 0 {
        None
    } else {
        Some((numbers[0], numbers[1], numbers[2]))
    }
}

fn browser_candidates(spec: &BrowserSpec) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for bin in spec.bins {
        if let Some(path) = platform::which(bin) {
            paths.push(path);
        }
    }
    let family = platform::os_family();
    if family != platform::OsFamily::Windows {
        for path in spec.unix_bins {
            paths.push(PathBuf::from(path));
        }
        for app in spec.mac_apps {
            paths.push(PathBuf::from(app));
        }
        if let Some(home) = home_dir() {
            for relative in spec.unix_profiles {
                paths.push(home.join(relative));
            }
            if family == platform::OsFamily::MacOs {
                paths.push(home.join("Library/Application Support").join(spec.label));
            }
        }
    }
    if family == platform::OsFamily::Windows {
        for base in [
            std::env::var_os("ProgramFiles"),
            std::env::var_os("ProgramFiles(x86)"),
            std::env::var_os("LOCALAPPDATA"),
        ]
        .into_iter()
        .flatten()
        {
            for relative in spec.win_paths {
                paths.push(PathBuf::from(&base).join(relative));
            }
        }
    }
    paths
}

fn detect_browser(spec: &BrowserSpec) -> Option<Browser> {
    let location = browser_candidates(spec)
        .into_iter()
        .find(|path| path.exists())?;
    Some(Browser {
        key: spec.key.to_string(),
        label: spec.label.to_string(),
        location: location.to_string_lossy().to_string(),
    })
}

/// Splits a saved JS runtime setting into `--js-runtimes` values.
pub fn split_runtime_values(value: &str) -> Vec<String> {
    let mut values: Vec<String> = Vec::new();
    for part in value.split([',', ';', '\n', '\t', ' ']) {
        let part = part.trim();
        if !part.is_empty() && !values.iter().any(|saved| saved == part) {
            values.push(part.to_string());
        }
    }
    values
}

/// Effective runtime values: explicit settings win, otherwise use what was detected.
pub fn js_runtime_values(settings: &Settings, environment: &Environment) -> Vec<String> {
    let values = split_runtime_values(&settings.js_runtimes);
    if values.is_empty() {
        environment.runtime_values()
    } else {
        values
    }
}

/// Flags shared by metadata extraction, where `DownloadRequest` is not available.
/// Mirrors the official `--js-runtimes` / `--no-js-runtimes` semantics.
pub fn extractor_args(settings: &Settings, environment: &Environment) -> Vec<String> {
    let mut args = Vec::new();
    let runtimes = js_runtime_values(settings, environment);
    if !runtimes.is_empty() {
        args.push("--no-js-runtimes".to_string());
        for runtime in runtimes {
            args.push("--js-runtimes".to_string());
            args.push(runtime);
        }
    }
    if !settings.cookies_from_browser.trim().is_empty() {
        args.push("--cookies-from-browser".to_string());
        args.push(settings.cookies_from_browser.trim().to_string());
    }
    if !settings.cookies_file.trim().is_empty() {
        args.push("--cookies".to_string());
        args.push(settings.cookies_file.trim().to_string());
    }
    if !settings.proxy.trim().is_empty() {
        args.push("--proxy".to_string());
        args.push(settings.proxy.trim().to_string());
    }
    args
}

// ------------------------------------------------------------------ auto setup

#[derive(Clone, Debug, Default)]
pub struct SetupReport {
    pub environment: Environment,
    pub ytdlp_version: String,
    pub actions: Vec<String>,
    pub errors: Vec<String>,
}

/// StreamNest-managed Deno binary (installed into the same tools dir as yt-dlp).
pub fn managed_deno() -> PathBuf {
    YtDlp::managed_dir().join(if cfg!(windows) { "deno.exe" } else { "deno" })
}

/// Official Deno release zip for this platform.
pub fn deno_download_url() -> Option<&'static str> {
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("windows", "aarch64") => "aarch64-pc-windows-msvc",
        _ => return None,
    };
    match target {
        "x86_64-unknown-linux-gnu" => {
            Some("https://github.com/denoland/deno/releases/latest/download/deno-x86_64-unknown-linux-gnu.zip")
        }
        "aarch64-unknown-linux-gnu" => {
            Some("https://github.com/denoland/deno/releases/latest/download/deno-aarch64-unknown-linux-gnu.zip")
        }
        "x86_64-apple-darwin" => {
            Some("https://github.com/denoland/deno/releases/latest/download/deno-x86_64-apple-darwin.zip")
        }
        "aarch64-apple-darwin" => {
            Some("https://github.com/denoland/deno/releases/latest/download/deno-aarch64-apple-darwin.zip")
        }
        "x86_64-pc-windows-msvc" => {
            Some("https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip")
        }
        "aarch64-pc-windows-msvc" => {
            Some("https://github.com/denoland/deno/releases/latest/download/deno-aarch64-pc-windows-msvc.zip")
        }
        _ => None,
    }
}

pub fn install_deno() -> Result<String, String> {
    if let Ok(version) = validate_deno(&managed_deno()) {
        return Ok(version);
    }
    let url = deno_download_url().ok_or_else(|| {
        "Deno has no official build for this platform; install Node.js 22+ or Deno 2.3+ manually."
            .to_string()
    })?;
    let dir = YtDlp::managed_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("could not create {}: {err}", dir.display()))?;
    let archive = dir.join("deno-download.zip");

    let result = if let Some(curl) = platform::which("curl") {
        Command::new(curl)
            .args(["-fL", "--retry", "2", "--max-time", "180", "-o"])
            .arg(&archive)
            .arg(url)
            .stdin(Stdio::null())
            .output()
    } else if let Some(wget) = platform::which("wget") {
        Command::new(wget)
            .args(["-T", "180", "-O"])
            .arg(&archive)
            .arg(url)
            .stdin(Stdio::null())
            .output()
    } else {
        return Err("neither curl nor wget is available to install Deno".to_string());
    };
    let output = result.map_err(|err| format!("Deno download failed: {err}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if detail.is_empty() {
            "Deno download failed".to_string()
        } else {
            detail
        });
    }

    extract_zip(&archive, &dir)?;
    let _ = std::fs::remove_file(&archive);
    validate_deno(&managed_deno())
}

fn validate_deno(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("Deno binary missing at {}", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
    }
    let output = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("Deno is not runnable: {err}"))?;
    let version = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if version.is_empty() {
        Err("installed Deno did not report a version".to_string())
    } else {
        Ok(version)
    }
}

fn extract_zip(archive: &Path, dir: &Path) -> Result<(), String> {
    let mut errors: Vec<String> = Vec::new();
    if cfg!(windows) {
        let command = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            archive.display(),
            dir.display()
        );
        let result = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &command])
            .stdin(Stdio::null())
            .output();
        match result {
            Ok(output) if output.status.success() => return Ok(()),
            Ok(output) => errors.push(String::from_utf8_lossy(&output.stderr).trim().to_string()),
            Err(err) => errors.push(err.to_string()),
        }
    } else {
        let attempts: &[&[&str]] = &[
            &["unzip", "-o", "-q"],
            &["bsdtar", "-xf"],
            &["python3", "-m", "zipfile", "-e"],
        ];
        for attempt in attempts {
            let Some(program) = platform::which(attempt[0]) else {
                continue;
            };
            let mut command = Command::new(program);
            command.args(&attempt[1..]).arg(archive);
            if attempt[0] == "unzip" || attempt[0] == "bsdtar" {
                command.arg(if attempt[0] == "unzip" { "-d" } else { "-C" });
            }
            command.arg(dir).stdin(Stdio::null());
            match command.output() {
                Ok(output) if output.status.success() => return Ok(()),
                Ok(output) => {
                    errors.push(String::from_utf8_lossy(&output.stderr).trim().to_string())
                }
                Err(err) => errors.push(err.to_string()),
            }
        }
    }
    Err(errors
        .into_iter()
        .find(|message| !message.is_empty())
        .unwrap_or_else(|| "no zip extractor (unzip, bsdtar, python3) is available".to_string()))
}

/// Installs/updates what is needed for a ready-to-use app, then re-detects everything.
/// Runs on a worker thread; never touches egui state.
pub fn auto_setup() -> SetupReport {
    let mut report = SetupReport::default();

    let located = YtDlp::locate();
    let version = located.version();
    let stale = version
        .as_deref()
        .and_then(YtDlp::version_age_days)
        .map(|age| age > 30)
        .unwrap_or(false);
    if !located.is_available() {
        report.actions.push(
            "yt-dlp was missing; installing the official standalone build (bundles yt-dlp-ejs)."
                .to_string(),
        );
        install_ytdlp(&mut report);
    } else if stale {
        report.actions.push(
            "yt-dlp was older than 30 days; updating it as recommended by the official docs."
                .to_string(),
        );
        install_ytdlp(&mut report);
    } else if let Some(version) = &version {
        report.actions.push(format!("yt-dlp {version} is current."));
    }

    let after = YtDlp::locate();
    report.ytdlp_version = after.version().or(version).unwrap_or_default();

    let mut environment = Environment::detect();
    if environment.best_runtime().is_none() {
        match install_deno() {
            Ok(version) => {
                report.actions.push(format!(
                    "Installed {version} for yt-dlp's JavaScript runtime (yt-dlp-ejs)."
                ));
                environment = Environment::detect();
            }
            Err(error) => report
                .errors
                .push(format!("Could not install Deno: {error}")),
        }
    }
    if let Some(runtime) = environment.best_runtime() {
        report
            .actions
            .push(format!("JavaScript runtime ready: {}", runtime.display()));
    }
    if environment.browsers.is_empty() {
        report
            .errors
            .push("No supported browser detected for cookies-from-browser.".to_string());
    }
    report.environment = environment;
    report
}

fn install_ytdlp(report: &mut SetupReport) {
    match YtDlp::locate().update() {
        Ok(message) => report.actions.push(message),
        Err(error) => report.errors.push(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_strings_from_runtime_banners() {
        assert_eq!(extract_version("deno 2.9.10").as_deref(), Some("2.9.10"));
        assert_eq!(extract_version("v22.11.0").as_deref(), Some("22.11.0"));
        assert_eq!(
            extract_version("QuickJS version 2025-04-26").as_deref(),
            Some("2025-04-26")
        );
        assert_eq!(extract_version("1.3.2").as_deref(), Some("1.3.2"));
    }

    #[test]
    fn minimum_versions_match_yt_dlp() {
        assert!(version_tuple("2.3.0").unwrap() >= RUNTIME_SPECS[0].min);
        assert!(version_tuple("2.2.9").unwrap() < RUNTIME_SPECS[0].min);
        assert!(version_tuple("v22.0.0").unwrap() >= RUNTIME_SPECS[1].min);
        assert!(version_tuple("20.1.0").unwrap() < RUNTIME_SPECS[1].min);
        assert_eq!(version_tuple("unknown"), None);
    }

    #[test]
    fn runtime_values_follow_yt_dlp_syntax() {
        let runtime = JsRuntime {
            name: "deno".to_string(),
            path: PathBuf::from("/home/me/.deno/bin/deno"),
            version: "2.9.10".to_string(),
            supported: true,
        };
        assert_eq!(
            runtime.yt_dlp_value(),
            "deno:/home/me/.deno/bin/deno".to_string()
        );
        assert_eq!(runtime.display(), "deno 2.9.10");
    }

    #[test]
    fn splits_saved_runtime_values() {
        assert_eq!(
            split_runtime_values("deno:/bin/deno, node\nnode"),
            vec!["deno:/bin/deno", "node"]
        );
        assert!(split_runtime_values("  , ; ").is_empty());
    }

    #[test]
    fn extractor_args_follow_the_official_flag_order() {
        let environment = Environment {
            runtimes: vec![JsRuntime {
                name: "deno".to_string(),
                path: PathBuf::from("/bin/deno"),
                version: "2.9.10".to_string(),
                supported: true,
            }],
            browsers: Vec::new(),
        };
        let mut settings = Settings::default();
        let args = extractor_args(&settings, &environment);
        assert_eq!(args[0], "--no-js-runtimes");
        assert_eq!(args[1], "--js-runtimes");
        assert_eq!(args[2], "deno:/bin/deno");

        settings.js_runtimes = "node".to_string();
        settings.cookies_from_browser = "firefox".to_string();
        let args = extractor_args(&settings, &environment);
        assert_eq!(args[0], "--no-js-runtimes");
        assert_eq!(args[2], "node");
        assert!(args.contains(&"--cookies-from-browser".to_string()));
        assert!(args.contains(&"firefox".to_string()));
    }

    #[test]
    fn browser_keys_are_the_documented_ones() {
        assert_eq!(SUPPORTED_BROWSERS.len(), BROWSER_SPECS.len());
        for spec in &BROWSER_SPECS {
            assert!(SUPPORTED_BROWSERS.contains(&spec.key));
        }
    }

    #[test]
    fn deno_download_url_is_the_official_release_asset() {
        let url = deno_download_url();
        if let Some(url) = url {
            assert!(
                url.starts_with("https://github.com/denoland/deno/releases/latest/download/deno-")
            );
            assert!(url.ends_with(".zip"));
        }
    }
}
