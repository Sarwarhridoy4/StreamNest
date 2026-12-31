//! Automatic environment setup for yt-dlp.
//!
//! The flags and runtime names below follow the official yt-dlp documentation and EJS wiki
//! (https://github.com/yt-dlp/yt-dlp/wiki/EJS):
//! * `--js-runtimes RUNTIME[:PATH]` is repeatable; supported runtimes in priority order are
//!   `deno`, `node`, `quickjs`, `bun`, only `deno` is enabled by default, and
//!   `--no-js-runtimes` must be passed before enabling a lower-priority runtime.
//! * Deno 2.3.0+ (recommended, restricted permissions), node 22.0.0+, QuickJS 2023-12-9+
//!   (any QuickJS-ng), bun 1.2.11–1.3.14 (**deprecated**, newer bun versions are unsupported).
//! * The runtime must be on PATH (or next to `yt-dlp.exe` on Windows), otherwise a path is
//!   required; the official standalone/zipimport binaries bundle `yt-dlp-ejs`, other installs
//!   need `--remote-components ejs:github` (or `ejs:npm` with deno/bun).
//! * `--cookies-from-browser` supports `brave, chrome, chromium, edge, firefox, opera, safari,
//!   vivaldi, whale`.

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
    /// Last version yt-dlp accepts (bun is capped at 1.3.14 by the EJS wiki).
    max: Option<Version>,
    deprecated: bool,
}

/// In yt-dlp's priority order (highest first).
const RUNTIME_SPECS: [RuntimeSpec; 4] = [
    RuntimeSpec {
        name: "deno",
        bins: &["deno", "deno.exe"],
        min: (2, 3, 0),
        max: None,
        deprecated: false,
    },
    RuntimeSpec {
        name: "node",
        bins: &["node", "node.exe"],
        min: (22, 0, 0),
        max: None,
        deprecated: false,
    },
    RuntimeSpec {
        name: "quickjs",
        bins: &["qjs", "qjs.exe"],
        min: (2023, 12, 9),
        max: None,
        deprecated: false,
    },
    RuntimeSpec {
        name: "bun",
        bins: &["bun", "bun.exe"],
        min: (1, 2, 11),
        max: Some((1, 3, 14)),
        deprecated: true,
    },
];

pub const RUNTIME_NAMES: [&str; 4] = ["deno", "node", "quickjs", "bun"];
pub const MIN_DENO_VERSION: Version = (2, 3, 0);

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
        win_paths: &["Google/Chrome/Application/chrome.exe"],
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
    pub deprecated: bool,
    pub unsupported_reason: Option<String>,
}

impl JsRuntime {
    /// Value for yt-dlp's `--js-runtimes RUNTIME[:PATH]`.
    ///
    /// yt-dlp splits on the first `:`, so Windows drive-letter paths cannot be used here;
    /// on Windows the plain runtime name is passed and yt-dlp resolves it from PATH/its folder.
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

    pub fn is_usable(&self) -> bool {
        self.supported && !self.deprecated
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

    /// Highest-priority runtime yt-dlp can actually use.
    pub fn best_runtime(&self) -> Option<&JsRuntime> {
        self.runtimes.iter().find(|runtime| runtime.is_usable())
    }

    pub fn recommended_runtime_value(&self) -> Option<String> {
        self.best_runtime().map(JsRuntime::yt_dlp_value)
    }

    /// One `--js-runtimes` value per usable runtime, highest priority first.
    pub fn runtime_values(&self) -> Vec<String> {
        self.runtimes
            .iter()
            .filter(|runtime| runtime.is_usable())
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
        // nvm / fnm / volta / mise keep node in versioned folders.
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
        let Some(output) = probe_runtime(spec.name, &path) else {
            continue;
        };
        let version = extract_version(&output).unwrap_or_default();
        let is_ng = spec.name == "quickjs" && output.contains("QuickJS-ng");
        let tuple = version_tuple(&version);
        let (supported, reason) = if spec.deprecated {
            (
                false,
                Some(format!("yt-dlp deprecates {}; use Deno instead", spec.name)),
            )
        } else if is_ng {
            (
                tuple.map(|version| version > (0, 0, 0)).unwrap_or(true),
                None,
            )
        } else {
            match tuple {
                Some(version) if version < spec.min => (
                    false,
                    Some(format!(
                        "{} needs {} or newer",
                        spec.name,
                        format_version(spec.min)
                    )),
                ),
                Some(version) if spec.max.map(|maximum| version > maximum).unwrap_or(false) => (
                    false,
                    Some(format!(
                        "{} is newer than yt-dlp's last supported version ({})",
                        spec.name,
                        format_version(spec.max.unwrap_or((0, 0, 0)))
                    )),
                ),
                _ => (true, None),
            }
        };
        let runtime = JsRuntime {
            name: spec.name.to_string(),
            path,
            version,
            supported,
            deprecated: spec.deprecated,
            unsupported_reason: reason,
        };
        if runtime.is_usable() {
            return Some(runtime);
        }
        if fallback.is_none() {
            fallback = Some(runtime);
        }
    }
    fallback
}

fn format_version(version: Version) -> String {
    format!("{}.{}.{}", version.0, version.1, version.2)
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

/// Pulls the first dotted/dashed numeric token out of a `--version` line.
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

/// Effective runtime values: explicit settings plus everything detected and usable.
///
/// yt-dlp picks the highest-priority available runtime itself, so appending detected values
/// makes a stale custom value (e.g. `node` when node is not installed) harmless.
pub fn js_runtime_values(settings: &Settings, environment: &Environment) -> Vec<String> {
    let mut values = split_runtime_values(&settings.js_runtimes);
    for detected in environment.runtime_values() {
        if !values.contains(&detected) {
            values.push(detected);
        }
    }
    values
}

/// Whether a custom `--js-runtimes` value points at something that can actually run.
pub fn is_runtime_value_usable(value: &str) -> bool {
    let (name, path) = value.split_once(':').unwrap_or((value, ""));
    if !RUNTIME_NAMES.contains(&name.to_ascii_lowercase().as_str()) {
        return false;
    }
    if !path.is_empty() {
        return Path::new(path).is_file();
    }
    platform::which(name).is_some() || platform::which(&format!("{name}.exe")).is_some()
}

/// yt-dlp 2025.11.12 introduced external JS runtimes; older builds reject the EJS flags.
pub fn supports_ejs_flags(version: &str) -> bool {
    let Ok(date) = chrono::NaiveDate::parse_from_str(version.trim(), "%Y.%m.%d") else {
        // Unknown/nightly tags are assumed current; an empty version is still being detected.
        return !version.trim().is_empty();
    };
    date >= chrono::NaiveDate::from_ymd_opt(2025, 11, 12).unwrap_or(date)
}

/// `--remote-components` flags from the EJS wiki. Official yt-dlp binaries bundle the scripts,
/// so this only matters for PyPI/distro builds, where `ejs:github` is the documented fix.
pub fn remote_component_args(value: &str) -> Vec<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "none" | "off" => vec!["--no-remote-components".to_string()],
        "npm" | "ejs:npm" => vec!["--remote-components".to_string(), "ejs:npm".to_string()],
        _ => vec!["--remote-components".to_string(), "ejs:github".to_string()],
    }
}

/// Flags shared by metadata extraction, where `DownloadRequest` is not available.
/// Mirrors the official `--js-runtimes` / `--no-js-runtimes` / `--remote-components` semantics.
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
    args.extend(remote_component_args(&settings.remote_components));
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

/// Official Deno release zip for this platform (`deno`, never `denort`, per the EJS wiki).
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
    let banner = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let version = extract_version(&banner)
        .ok_or_else(|| format!("installed Deno did not report a version ({banner})"))?;
    if version_tuple(&version).unwrap_or((0, 0, 0)) < MIN_DENO_VERSION {
        return Err(format!(
            "Deno {version} is older than the {} required by yt-dlp",
            format_version(MIN_DENO_VERSION)
        ));
    }
    Ok(banner)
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
                    "Installed {version} (yt-dlp's recommended JS runtime); deprecated/unsupported runtimes are ignored."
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
    report.actions.push(
        "EJS solver scripts enabled with --remote-components ejs:github (official EJS wiki)."
            .to_string(),
    );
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

    fn runtime(name: &str, version: &str, supported: bool) -> JsRuntime {
        JsRuntime {
            name: name.to_string(),
            path: PathBuf::from(format!("/bin/{name}")),
            version: version.to_string(),
            supported,
            deprecated: name == "bun",
            unsupported_reason: None,
        }
    }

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
    fn minimum_and_maximum_versions_match_the_ejs_wiki() {
        assert!(version_tuple("2.3.0").unwrap() >= RUNTIME_SPECS[0].min);
        assert!(version_tuple("2.2.9").unwrap() < RUNTIME_SPECS[0].min);
        assert!(version_tuple("v22.0.0").unwrap() >= RUNTIME_SPECS[1].min);
        assert!(version_tuple("20.1.0").unwrap() < RUNTIME_SPECS[1].min);
        assert_eq!(RUNTIME_SPECS[3].max, Some((1, 3, 14)));
        assert!(RUNTIME_SPECS[3].deprecated);
        assert!(version_tuple("1.4.2").unwrap() > RUNTIME_SPECS[3].max.unwrap());
        assert_eq!(version_tuple("unknown"), None);
    }

    #[test]
    fn newer_bun_and_deprecated_runtimes_are_not_usable() {
        let environment = Environment {
            runtimes: vec![
                runtime("bun", "1.4.2", false),
                runtime("node", "20.0.0", false),
            ],
            browsers: Vec::new(),
        };
        assert!(environment.best_runtime().is_none());
        assert!(environment.runtime_values().is_empty());
    }

    #[test]
    fn runtime_values_follow_yt_dlp_syntax() {
        let item = runtime("deno", "2.9.10", true);
        assert_eq!(item.yt_dlp_value(), "deno:/bin/deno".to_string());
        assert_eq!(item.display(), "deno 2.9.10");
        assert!(item.is_usable());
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
    fn detected_runtimes_are_added_even_with_a_stale_custom_value() {
        let environment = Environment {
            runtimes: vec![runtime("deno", "2.9.10", true)],
            browsers: Vec::new(),
        };
        let settings = Settings {
            js_runtimes: "node".to_string(),
            ..Default::default()
        };
        assert_eq!(
            js_runtime_values(&settings, &environment),
            vec!["node", "deno:/bin/deno"]
        );
    }

    #[test]
    fn ejs_flags_require_a_recent_yt_dlp() {
        assert!(!supports_ejs_flags(""));
        assert!(!supports_ejs_flags("2024.08.06"));
        assert!(supports_ejs_flags("2025.11.12"));
        assert!(supports_ejs_flags("2026.12.12"));
        assert!(supports_ejs_flags("nightly"));
    }

    #[test]
    fn remote_component_args_follow_the_ejs_wiki() {
        assert_eq!(
            remote_component_args(""),
            vec!["--remote-components", "ejs:github"]
        );
        assert_eq!(
            remote_component_args("auto"),
            vec!["--remote-components", "ejs:github"]
        );
        assert_eq!(
            remote_component_args("npm"),
            vec!["--remote-components", "ejs:npm"]
        );
        assert_eq!(
            remote_component_args("none"),
            vec!["--no-remote-components"]
        );
    }

    #[test]
    fn custom_runtime_values_must_resolve() {
        assert!(!is_runtime_value_usable("streamnest-fake-runtime"));
        assert!(!is_runtime_value_usable("node:/definitely/missing/node"));
        #[cfg(unix)]
        assert!(is_runtime_value_usable("deno:/bin/sh"));
    }

    #[test]
    fn extractor_args_follow_the_official_flag_order() {
        let environment = Environment {
            runtimes: vec![runtime("deno", "2.9.10", true)],
            browsers: Vec::new(),
        };
        let mut settings = Settings::default();
        let args = extractor_args(&settings, &environment);
        assert_eq!(args[0], "--no-js-runtimes");
        assert_eq!(args[1], "--js-runtimes");
        assert_eq!(args[2], "deno:/bin/deno");
        assert!(args.contains(&"--remote-components".to_string()));
        assert!(args.contains(&"ejs:github".to_string()));

        settings.js_runtimes = "node".to_string();
        settings.cookies_from_browser = "firefox".to_string();
        settings.remote_components = "none".to_string();
        let args = extractor_args(&settings, &environment);
        assert_eq!(args[0], "--no-js-runtimes");
        assert!(args.contains(&"node".to_string()));
        assert!(args.contains(&"deno:/bin/deno".to_string()));
        assert!(args.contains(&"--no-remote-components".to_string()));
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
            assert!(!url.contains("denort"));
        }
    }
}
