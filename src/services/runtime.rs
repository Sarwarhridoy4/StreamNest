//! Automatic environment setup for yt-dlp.
//!
//! The flags and runtime names below follow the official yt-dlp documentation and EJS wiki
//! (https://github.com/yt-dlp/yt-dlp/wiki/EJS):
//! * `--js-runtimes RUNTIME[:PATH]` is repeatable; supported runtimes in priority order are
//!   `deno`, `node`, `quickjs`, `bun`, only `deno` is enabled by default, and
//!   `--no-js-runtimes` must be passed before enabling a lower-priority runtime.
//! * Deno 2.3.0+ (recommended, restricted permissions), node 22.0.0+, QuickJS 2023-12-9+
//!   (any QuickJS-ng). yt-dlp deprecates bun (1.2.11–1.3.14 only), so StreamNest does not
//!   detect, offer or forward it; Deno is installed/updated automatically instead.
//! * The runtime must be on PATH (or next to `yt-dlp.exe` on Windows), otherwise a path is
//!   required; the official standalone/zipimport binaries bundle `yt-dlp-ejs`, other installs
//!   need `--remote-components ejs:github` (or `ejs:npm` with deno/bun).
//! * `--cookies-from-browser BROWSER[+KEYRING][:PROFILE][::CONTAINER]` supports
//!   `brave, chrome, chromium, edge, firefox, opera, safari, vivaldi, whale` and the Linux
//!   keyrings `basictext, gnomekeyring, kwallet, kwallet5, kwallet6`. Chromium cookies on GNOME
//!   need the Python `secretstorage` module (bundled in official standalone builds); StreamNest
//!   installs it system-wide (`apt-get install python3-secretstorage` or pip
//!   `--break-system-packages`, asking for the sudo password when needed) when a PyPI/distro
//!   build needs it, and otherwise uses the
//!   documented `+basictext` keyring or `--no-cookies-from-browser` / `--no-cookies` fallback.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::platform;
use crate::services::ytdlp::YtDlp;
use crate::state::Settings;

type Version = (u32, u32, u32);

struct RuntimeSpec {
    name: &'static str,
    bins: &'static [&'static str],
    min: Version,
}

/// In yt-dlp's priority order (highest first), excluding runtimes yt-dlp deprecates.
const RUNTIME_SPECS: [RuntimeSpec; 3] = [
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
];

pub const RUNTIME_NAMES: [&str; 3] = ["deno", "node", "quickjs"];

/// Runtimes yt-dlp no longer recommends; never detected, offered or forwarded to yt-dlp.
const DEPRECATED_RUNTIMES: [&str; 1] = ["bun"];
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

/// Linux keyrings accepted by `--cookies-from-browser` (official README/options.py).
pub const SUPPORTED_KEYRINGS: [&str; 5] = [
    "basictext",
    "gnomekeyring",
    "kwallet",
    "kwallet5",
    "kwallet6",
];

/// Browsers whose Linux cookies are encrypted with an OS keyring.
const CHROMIUM_COOKIE_BROWSERS: [&str; 7] = [
    "brave", "chrome", "chromium", "edge", "opera", "vivaldi", "whale",
];

/// Result of normalizing the saved browser-cookie setting into an official yt-dlp flag value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CookieSetup {
    /// `BROWSER[+KEYRING][:PROFILE][::CONTAINER]`, or `None` to use `--no-cookies-from-browser`.
    pub browser: Option<String>,
    /// Why the value was adjusted (shown in Quick setup and the yt-dlp log).
    pub note: String,
}

/// True when a yt-dlp stderr line describes a browser-cookie/keyring failure.
pub fn is_cookie_failure(text: &str) -> bool {
    let value = text.to_ascii_lowercase();
    [
        "secretstorage",
        "failed to load cookies",
        "failed to decrypt cookie",
        "cannot decrypt v11 cookies",
        "kwallet-query",
        "cookies-from-browser",
        "cookies from browser",
        "could not find cookies",
        // yt-dlp: `ERROR: could not find chrome cookies database in "..."`
        "cookies database",
        "no key found",
    ]
    .iter()
    .any(|needle| value.contains(needle))
}

/// Mirrors yt-dlp's `_choose_linux_keyring` (yt_dlp/cookies.py) for the detected desktop.
fn keyring_for_desktop(
    desktop: &str,
    session: &str,
    kde_version: &str,
    gnome_session: bool,
) -> &'static str {
    let kde_keyring = |version: &str| match version {
        "5" => "kwallet5",
        "6" => "kwallet6",
        _ => "kwallet",
    };
    for part in desktop.split(':').map(str::trim) {
        match part {
            "Unity" | "GNOME" | "X-Cinnamon" | "Deepin" | "Pantheon" | "UKUI" | "XFCE" => {
                return "gnomekeyring"
            }
            "KDE" => return kde_keyring(kde_version),
            "LXQt" => return "basictext",
            _ => {}
        }
    }
    if session == "deepin" || session == "mate" || session == "gnome" {
        return "gnomekeyring";
    }
    if session == "kde4" || session == "kde-plasma" || session == "kde" {
        return kde_keyring(if kde_version.is_empty() {
            "4"
        } else {
            kde_version
        });
    }
    if session == "xfce" || session == "xubuntu" || session == "ukui" {
        return "gnomekeyring";
    }
    if gnome_session {
        return "gnomekeyring";
    }
    // Unknown desktops use Chromium's basic-text backend, like yt-dlp.
    "basictext"
}

fn linux_keyring() -> &'static str {
    keyring_for_desktop(
        &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        &std::env::var("DESKTOP_SESSION").unwrap_or_default(),
        &std::env::var("KDE_SESSION_VERSION").unwrap_or_default(),
        std::env::var_os("GNOME_DESKTOP_SESSION_ID").is_some(),
    )
}

/// 0 = not checked, 1 = available, 2 = unavailable.
static SECRETSTORAGE_CACHE: AtomicU8 = AtomicU8::new(0);

fn python_program() -> Option<PathBuf> {
    ["python3", "python", "python3.exe", "python.exe"]
        .iter()
        .find_map(|name| platform::which(name))
}

/// Pulls the interpreter out of a Python entry-point script's shebang.
fn interpreter_from_shebang(head: &[u8]) -> Option<PathBuf> {
    let first = String::from_utf8_lossy(head)
        .lines()
        .next()?
        .trim()
        .to_string();
    let shebang = first.strip_prefix("#!")?;
    let interpreter = shebang.split_whitespace().next()?;
    if interpreter.is_empty() {
        None
    } else {
        Some(PathBuf::from(interpreter))
    }
}

/// The Python that actually runs `yt-dlp` (distro/PyPI builds are shebang scripts).
/// `None` means a self-contained PyInstaller/zipimport binary, which bundles its dependencies.
fn yt_dlp_python() -> Option<PathBuf> {
    let located = YtDlp::locate();
    let program = located.program()?;
    let mut file = std::fs::File::open(program).ok()?;
    let mut head = [0u8; 256];
    let read = std::io::Read::read(&mut file, &mut head).ok()?;
    let head = &head[..read];
    if head.starts_with(b"\x7fELF") || head.starts_with(b"MZ") {
        return None;
    }
    interpreter_from_shebang(head)
}

fn ytdlp_is_self_contained() -> bool {
    let located = YtDlp::locate();
    let Some(program) = located.program() else {
        return false;
    };
    if program.starts_with(YtDlp::managed_dir()) {
        return true;
    }
    match std::fs::File::open(program).and_then(|mut file| {
        let mut head = [0u8; 4];
        let read = std::io::Read::read(&mut file, &mut head)?;
        Ok(head[..read].to_vec())
    }) {
        Ok(head) => head.starts_with(b"\x7fELF") || head.starts_with(b"MZ"),
        Err(_) => false,
    }
}

/// Verification must use the interpreter yt-dlp runs with, not just `python3` on PATH.
fn secretstorage_python() -> Option<PathBuf> {
    yt_dlp_python().or_else(python_program)
}

fn python_has_secretstorage() -> bool {
    secretstorage_python()
        .map(|python| {
            platform::command(python)
                .args(["-c", "import secretstorage"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|status| status.success())
                .unwrap_or(false)
        })
        .unwrap_or(false)
}

/// Official standalone/PyInstaller builds bundle `secretstorage`; PyPI/distro builds need the
/// Python module. Cached because Quick setup renders every frame; refreshed after installs.
pub fn secretstorage_available() -> bool {
    if ytdlp_is_self_contained() {
        return true;
    }
    match SECRETSTORAGE_CACHE.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let available = python_has_secretstorage();
            SECRETSTORAGE_CACHE.store(if available { 1 } else { 2 }, Ordering::Relaxed);
            available
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SecretstorageStrategy {
    /// `apt-get install python3-secretstorage`: the OS-recommended, PEP 668-safe system install.
    Apt,
    /// `sudo python -m pip install --break-system-packages secretstorage` (system-wide).
    SudoPip,
    /// `--user --break-system-packages`: PEP 668 override without root.
    UserPip,
    /// System-wide pip when StreamNest already runs as root.
    RootPip,
}

/// System-wide strategies first, so PEP 668 (`externally-managed-environment`) is handled by
/// the OS package manager or `--break-system-packages` instead of a failing plain pip install.
fn secretstorage_strategies(apt: bool, sudo: bool, root: bool) -> Vec<SecretstorageStrategy> {
    let mut strategies = Vec::new();
    if apt && (root || sudo) {
        strategies.push(SecretstorageStrategy::Apt);
    }
    if root {
        strategies.push(SecretstorageStrategy::RootPip);
    } else if sudo {
        strategies.push(SecretstorageStrategy::SudoPip);
    }
    strategies.push(SecretstorageStrategy::UserPip);
    strategies
}

/// `sudo_flag` is `-n` for automatic setup and `-S` once the user supplied a password.
fn strategy_command(
    strategy: SecretstorageStrategy,
    python: &Path,
    sudo_flag: &str,
    root: bool,
) -> Vec<String> {
    let py = python.to_string_lossy().to_string();
    match strategy {
        SecretstorageStrategy::Apt => {
            let mut parts = Vec::new();
            if !root {
                parts.extend(["sudo".to_string(), sudo_flag.to_string()]);
            }
            parts.extend(
                ["apt-get", "install", "-y", "python3-secretstorage"]
                    .iter()
                    .map(|part| (*part).to_string()),
            );
            parts
        }
        SecretstorageStrategy::SudoPip => vec![
            "sudo".to_string(),
            sudo_flag.to_string(),
            py,
            "-m".to_string(),
            "pip".to_string(),
            "install".to_string(),
            "--break-system-packages".to_string(),
            "secretstorage".to_string(),
        ],
        SecretstorageStrategy::RootPip => vec![
            py,
            "-m".to_string(),
            "pip".to_string(),
            "install".to_string(),
            "--break-system-packages".to_string(),
            "secretstorage".to_string(),
        ],
        SecretstorageStrategy::UserPip => vec![
            py,
            "-m".to_string(),
            "pip".to_string(),
            "install".to_string(),
            "--user".to_string(),
            "--break-system-packages".to_string(),
            "secretstorage".to_string(),
        ],
    }
}

fn command_output(
    parts: &[String],
    password: Option<&str>,
) -> Result<std::process::Output, String> {
    use std::io::Write;
    let Some((program, args)) = parts.split_first() else {
        return Err("empty install command".to_string());
    };
    let mut command = platform::command(program);
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if program == "sudo" && args.first().map(String::as_str) == Some("-S") {
        command.stdin(Stdio::piped());
        let mut child = command.spawn().map_err(|err| format!("{program}: {err}"))?;
        if let (Some(stdin), Some(password)) = (child.stdin.as_mut(), password) {
            let _ = stdin.write_all(format!("{password}\n").as_bytes());
        }
        drop(child.stdin.take());
        child.wait_with_output().map_err(|err| err.to_string())
    } else {
        command
            .stdin(Stdio::null())
            .output()
            .map_err(|err| format!("{program}: {err}"))
    }
}

fn run_secretstorage_command(parts: &[String], password: Option<&str>) -> Result<(), String> {
    let output = command_output(parts, password)?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr)
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("install command failed")
            .trim()
            .to_string());
    }
    if python_has_secretstorage() {
        Ok(())
    } else {
        Err("install finished but yt-dlp's Python still cannot import secretstorage".to_string())
    }
}

/// True when a system-wide install needs an administrator password on Linux.
pub fn secretstorage_needs_password() -> bool {
    if !cfg!(target_os = "linux") || platform::is_root() || secretstorage_available() {
        return false;
    }
    if secretstorage_python().is_none() || platform::which("sudo").is_none() {
        return false;
    }
    match platform::command("sudo")
        .args(["-n", "true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) => !status.success(),
        Err(_) => true,
    }
}

fn install_secretstorage_with(password: Option<&str>) -> Result<String, String> {
    if secretstorage_available() {
        return Ok(
            "secretstorage is already available (bundled in the official yt-dlp build)."
                .to_string(),
        );
    }
    let python = secretstorage_python()
        .ok_or_else(|| "Python 3 is not available to install secretstorage".to_string())?;
    let root = platform::is_root();
    let sudo = platform::which("sudo").is_some();
    let strategies = secretstorage_strategies(platform::which("apt-get").is_some(), sudo, root);
    let sudo_flag = if password.is_some() { "-S" } else { "-n" };
    let mut errors: Vec<String> = Vec::new();
    for strategy in strategies {
        let parts = strategy_command(strategy, &python, sudo_flag, root);
        match run_secretstorage_command(&parts, password) {
            Ok(()) => {
                SECRETSTORAGE_CACHE.store(1, Ordering::Relaxed);
                return Ok(format!(
                    "Installed Python secretstorage with `{}` so --cookies-from-browser can read the GNOME keyring.",
                    parts.join(" ")
                ));
            }
            Err(error) => errors.push(format!("{}: {error}", parts.join(" "))),
        }
    }
    SECRETSTORAGE_CACHE.store(2, Ordering::Relaxed);
    Err(errors
        .into_iter()
        .find(|message| !message.is_empty())
        .unwrap_or_else(|| "no supported secretstorage install strategy worked".to_string()))
}

/// Installs `secretstorage` for the Python that runs yt-dlp, system-wide where possible.
/// PEP 668 distributions (Debian/Ubuntu) reject a plain `pip install`, so this tries
/// `apt-get install python3-secretstorage`, then `pip --break-system-packages` (system-wide via
/// passwordless sudo, or `--user` as a last resort), and verifies the import each time.
pub fn install_secretstorage() -> Result<String, String> {
    install_secretstorage_with(None)
}

/// Same install with the administrator password the user entered (uses `sudo -S`).
pub fn install_secretstorage_with_password(password: &str) -> Result<String, String> {
    install_secretstorage_with(Some(password))
}

/// Splits the official `BROWSER[+KEYRING][:PROFILE][::CONTAINER]` syntax.
fn split_cookie_spec(spec: &str) -> (String, Option<String>, &str) {
    let (head, suffix) = match spec.find(':') {
        Some(index) => (&spec[..index], &spec[index..]),
        None => (spec, ""),
    };
    let (browser, keyring) = match head.split_once('+') {
        Some((browser, keyring)) => (browser.trim(), Some(keyring.trim().to_ascii_lowercase())),
        None => (head.trim(), None),
    };
    (browser.to_ascii_lowercase(), keyring, suffix)
}

/// Pure normalization so keyring choice is testable without touching the environment.
fn normalize_cookie_spec(
    spec: &str,
    linux: bool,
    chosen_keyring: &str,
    secretstorage: bool,
    kwallet_query: bool,
) -> CookieSetup {
    let spec = spec.trim();
    if spec.is_empty() {
        return CookieSetup::default();
    }
    let (browser, explicit_keyring, suffix) = split_cookie_spec(spec);
    if !SUPPORTED_BROWSERS.contains(&browser.as_str()) {
        return CookieSetup {
            browser: None,
            note: format!(
                "Unsupported browser \"{browser}\" for --cookies-from-browser; browser cookies are off."
            ),
        };
    }

    let mut note = String::new();
    let value = if linux && CHROMIUM_COOKIE_BROWSERS.contains(&browser.as_str()) {
        let explicit_requested = explicit_keyring.is_some();
        let mut keyring = explicit_keyring
            .as_deref()
            .filter(|value| SUPPORTED_KEYRINGS.contains(value))
            .map(str::to_string)
            .unwrap_or_else(|| chosen_keyring.to_string());
        if keyring == "gnomekeyring" && !secretstorage {
            keyring = "basictext".to_string();
            note =
                "GNOME keyring cookies need Python's secretstorage module; using the documented \
                    +basictext keyring instead (some encrypted cookies may be skipped). Press \
                    \"Detect & fix automatically\" to install secretstorage with Python."
                    .to_string();
        } else if keyring == "basictext"
            && !explicit_requested
            && chosen_keyring == "gnomekeyring"
            && secretstorage
        {
            // An automatic fallback can be upgraded once Python's module is installed.
            keyring = "gnomekeyring".to_string();
        }
        if keyring.starts_with("kwallet") && !kwallet_query {
            keyring = "basictext".to_string();
            note = "KWallet needs the kwallet-query command; using the documented +basictext \
                    keyring instead."
                .to_string();
        }
        format!("{browser}+{keyring}{suffix}")
    } else {
        if explicit_keyring.is_some() {
            note = "KEYRING only applies to Chromium cookies on Linux; it was ignored.".to_string();
        }
        format!("{browser}{suffix}")
    };
    CookieSetup {
        browser: Some(value),
        note,
    }
}

/// True when the configured cookies need the GNOME keyring (and therefore secretstorage).
pub fn cookies_need_secretstorage(spec: &str) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let (browser, explicit_keyring, _) = split_cookie_spec(spec.trim());
    if !CHROMIUM_COOKIE_BROWSERS.contains(&browser.as_str()) {
        return false;
    }
    explicit_keyring.unwrap_or_else(|| linux_keyring().to_string()) == "gnomekeyring"
}

/// Normalizes the saved setting with the keyring that yt-dlp would actually choose.
pub fn cookie_setup(settings: &Settings) -> CookieSetup {
    normalize_cookie_spec(
        &settings.cookies_from_browser,
        cfg!(target_os = "linux"),
        linux_keyring(),
        secretstorage_available(),
        platform::which("kwallet-query").is_some(),
    )
}

/// Official cookie flags shared by metadata dumps. `--no-cookies-from-browser` and `--no-cookies`
/// are explicit so a broken keyring can never be silently reapplied by a config file.
pub fn cookie_args(settings: &Settings) -> Vec<String> {
    cookie_args_with(settings, false)
}

/// `legacy` omits `--no-cookies-from-browser`, which yt-dlp builds older than 2025.10 reject.
pub fn cookie_args_with(settings: &Settings, legacy: bool) -> Vec<String> {
    let mut args = match cookie_setup(settings).browser {
        Some(value) => vec!["--cookies-from-browser".to_string(), value],
        None if legacy => Vec::new(),
        None => vec!["--no-cookies-from-browser".to_string()],
    };
    if settings.cookies_file.trim().is_empty() {
        args.push("--no-cookies".to_string());
    } else {
        args.push("--cookies".to_string());
        args.push(settings.cookies_file.trim().to_string());
    }
    args
}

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

    /// One `--js-runtimes` value per usable runtime, highest priority first.
    pub fn runtime_values(&self) -> Vec<String> {
        self.runtimes
            .iter()
            .filter(|runtime| runtime.is_usable())
            .map(JsRuntime::yt_dlp_value)
            .collect()
    }

    /// Cookie source needing the fewest extra dependencies (Firefox/Safari need no keyring).
    pub fn best_cookie_browser(&self) -> Option<&Browser> {
        self.browsers
            .iter()
            .find(|browser| browser.key == "firefox")
            .or_else(|| self.browsers.iter().find(|browser| browser.key == "safari"))
            .or_else(|| self.browsers.first())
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
        let (supported, reason) = if is_ng {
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
                _ => (true, None),
            }
        };
        let runtime = JsRuntime {
            name: spec.name.to_string(),
            path,
            version,
            supported,
            deprecated: false,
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
    let output = platform::command(path)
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
    // A saved deprecated value (e.g. bun) must never reach yt-dlp, even before the background
    // setup pass has had a chance to clean the setting.
    let mut values: Vec<String> = split_runtime_values(&settings.js_runtimes)
        .into_iter()
        .filter(|value| !is_deprecated_runtime(value))
        .collect();
    for detected in environment.runtime_values() {
        if !values.contains(&detected) {
            values.push(detected);
        }
    }
    values
}

/// Whether a runtime name is deprecated by yt-dlp and therefore unsupported by StreamNest.
pub fn is_deprecated_runtime(value: &str) -> bool {
    let name = value.split_once(':').map_or(value, |(name, _)| name);
    DEPRECATED_RUNTIMES.contains(&name.trim().to_ascii_lowercase().as_str())
}

/// Whether a custom `--js-runtimes` value points at something that can actually run.
pub fn is_runtime_value_usable(value: &str) -> bool {
    let (name, path) = value.split_once(':').unwrap_or((value, ""));
    if is_deprecated_runtime(value) || !RUNTIME_NAMES.contains(&name.to_ascii_lowercase().as_str())
    {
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
    extractor_args_with(settings, environment, true)
}

/// `ejs_flags` is false for yt-dlp builds older than 2025.11.12: those reject
/// `--js-runtimes` / `--remote-components` (and `--no-cookies-from-browser`) with
/// "no such option", which surfaced as "Format extraction failed" on Windows systems with a
/// distro/legacy yt-dlp on PATH. Cookie and proxy settings still apply.
pub fn extractor_args_with(
    settings: &Settings,
    environment: &Environment,
    ejs_flags: bool,
) -> Vec<String> {
    let mut args = Vec::new();
    if ejs_flags {
        let runtimes = js_runtime_values(settings, environment);
        if !runtimes.is_empty() {
            args.push("--no-js-runtimes".to_string());
            for runtime in runtimes {
                args.push("--js-runtimes".to_string());
                args.push(runtime);
            }
        }
        args.extend(remote_component_args(&settings.remote_components));
    }
    args.extend(cookie_args_with(settings, !ejs_flags));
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
    /// A Linux system-wide secretstorage install needs the user's sudo password.
    pub needs_password: bool,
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

/// Days after which the StreamNest-managed Deno is refreshed from the official latest release.
pub const DENO_REFRESH_DAYS: i64 = 30;

/// Age of the managed Deno binary (from its file mtime); `None` if it is not installed.
pub fn managed_deno_age_days() -> Option<i64> {
    let modified = std::fs::metadata(managed_deno()).ok()?.modified().ok()?;
    Some(modified.elapsed().ok()?.as_secs() as i64 / 86_400)
}

/// Keeps the bundled runtime current on the same cadence as yt-dlp's 30-day freshness check.
pub fn managed_deno_is_stale() -> bool {
    managed_deno_age_days()
        .map(|age| age > DENO_REFRESH_DAYS)
        .unwrap_or(false)
}

/// `force` refreshes an existing managed Deno from the official `latest` release.
pub fn install_deno(force: bool) -> Result<String, String> {
    if !force {
        if let Ok(version) = validate_deno(&managed_deno()) {
            return Ok(version);
        }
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
        platform::command(curl)
            .args(["-fL", "--retry", "2", "--max-time", "180", "-o"])
            .arg(&archive)
            .arg(url)
            .stdin(Stdio::null())
            .output()
    } else if let Some(wget) = platform::which("wget") {
        platform::command(wget)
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
    let output = platform::command(path)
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
        let result = platform::command("powershell")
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
            let mut command = platform::command(program);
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
pub fn auto_setup(cookie_spec: &str) -> SetupReport {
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
    let missing_runtime = environment.best_runtime().is_none();
    let refresh_deno = managed_deno_is_stale();
    if missing_runtime || refresh_deno {
        if refresh_deno {
            report.actions.push(format!(
                "Managed Deno is older than {DENO_REFRESH_DAYS} days; refreshing it automatically."
            ));
        }
        match install_deno(refresh_deno) {
            Ok(version) => {
                report.actions.push(format!(
                    "{} {version} (yt-dlp's recommended JS runtime); deprecated runtimes such as bun are ignored.",
                    if refresh_deno { "Updated" } else { "Installed" }
                ));
                environment = Environment::detect();
            }
            Err(error) => report.errors.push(if missing_runtime {
                format!("Could not install Deno: {error}")
            } else {
                format!(
                    "Could not refresh managed Deno: {error}. The current runtime is still usable."
                )
            }),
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
    // The official standalone build bundles secretstorage; PyPI/distro builds need the Python
    // module to read GNOME-keyring Chromium cookies. PEP 668 systems need a system-wide install.
    if cookies_need_secretstorage(cookie_spec) && !secretstorage_available() {
        if secretstorage_needs_password() {
            report.needs_password = true;
            report.errors.push(
                "Installing Python secretstorage system-wide needs your administrator password. \
                 A password dialog will appear; cancel to continue with the +basictext keyring or \
                 without browser cookies."
                    .to_string(),
            );
        } else {
            match install_secretstorage() {
                Ok(message) => report.actions.push(message),
                Err(error) => report.errors.push(format!(
                    "Could not install Python secretstorage: {error}. StreamNest will use the \
                     +basictext keyring or retry without browser cookies."
                )),
            }
        }
    }
    let cookie = normalize_cookie_spec(
        cookie_spec,
        cfg!(target_os = "linux"),
        linux_keyring(),
        secretstorage_available(),
        platform::which("kwallet-query").is_some(),
    );
    if let Some(value) = &cookie.browser {
        report.actions.push(format!(
            "Browser cookies configured as --cookies-from-browser {value}."
        ));
    }
    if !cookie.note.is_empty() {
        report.errors.push(cookie.note);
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

    fn runtime(name: &str, version: &str, supported: bool) -> JsRuntime {
        JsRuntime {
            name: name.to_string(),
            path: PathBuf::from(format!("/bin/{name}")),
            version: version.to_string(),
            supported,
            deprecated: is_deprecated_runtime(name),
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
    fn minimum_versions_match_the_ejs_wiki() {
        assert_eq!(RUNTIME_SPECS.len(), RUNTIME_NAMES.len());
        assert!(version_tuple("2.3.0").unwrap() >= RUNTIME_SPECS[0].min);
        assert!(version_tuple("2.2.9").unwrap() < RUNTIME_SPECS[0].min);
        assert!(version_tuple("v22.0.0").unwrap() >= RUNTIME_SPECS[1].min);
        assert!(version_tuple("20.1.0").unwrap() < RUNTIME_SPECS[1].min);
        assert!(version_tuple("2023-12-9").unwrap() >= RUNTIME_SPECS[2].min);
        assert_eq!(version_tuple("unknown"), None);
    }

    #[test]
    fn deprecated_runtimes_are_never_detected_or_offered() {
        assert!(is_deprecated_runtime("bun"));
        assert!(is_deprecated_runtime("bun:/home/user/.bun/bin/bun"));
        assert!(!is_deprecated_runtime("deno"));
        assert!(!RUNTIME_NAMES.contains(&"bun"));
        assert!(!RUNTIME_SPECS.iter().any(|spec| spec.name == "bun"));
        assert!(!is_runtime_value_usable("bun"));
        assert!(!is_runtime_value_usable("bun:/bin/sh"));
        let environment = Environment {
            runtimes: vec![
                runtime("bun", "1.4.2", true),
                runtime("node", "20.0.0", false),
            ],
            browsers: Vec::new(),
        };
        assert!(environment.best_runtime().is_none());
        assert!(environment.runtime_values().is_empty());
    }

    #[test]
    fn deprecated_saved_runtime_values_are_dropped_from_args() {
        let environment = Environment {
            runtimes: vec![runtime("deno", "2.9.10", true)],
            browsers: Vec::new(),
        };
        let settings = Settings {
            js_runtimes: "bun, bun:/home/user/.bun/bin/bun, node".to_string(),
            ..Default::default()
        };
        assert_eq!(
            js_runtime_values(&settings, &environment),
            vec!["node", "deno:/bin/deno"]
        );
    }

    #[test]
    fn managed_deno_refresh_cadence_matches_ytdlp() {
        assert_eq!(DENO_REFRESH_DAYS, 30);
        // No managed binary in the test environment, so there is nothing stale to refresh.
        if managed_deno_age_days().is_none() {
            assert!(!managed_deno_is_stale());
        }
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
    fn legacy_ytdlp_builds_do_not_get_unsupported_extractor_flags() {
        let environment = Environment {
            runtimes: vec![runtime("deno", "2.9.10", true)],
            browsers: Vec::new(),
        };
        let mut settings = Settings {
            cookies_from_browser: String::new(),
            remote_components: String::new(),
            ..Default::default()
        };
        let modern = extractor_args_with(&settings, &environment, true);
        assert!(modern.contains(&"--no-js-runtimes".to_string()));
        assert!(modern.contains(&"--remote-components".to_string()));
        assert!(modern.contains(&"--no-cookies-from-browser".to_string()));

        let legacy = extractor_args_with(&settings, &environment, false);
        for unsupported in [
            "--no-js-runtimes",
            "--js-runtimes",
            "--remote-components",
            "--no-remote-components",
            "--no-cookies-from-browser",
        ] {
            assert!(
                !legacy.contains(&unsupported.to_string()),
                "legacy build must not receive {unsupported}"
            );
        }
        assert!(legacy.contains(&"--no-cookies".to_string()));

        settings.proxy = "http://127.0.0.1:8080".to_string();
        settings.cookies_file = "C:\\cookies.txt".to_string();
        let legacy = extractor_args_with(&settings, &environment, false);
        assert!(legacy
            .windows(2)
            .any(|pair| pair == ["--proxy".to_string(), "http://127.0.0.1:8080".to_string()]));
        assert!(legacy
            .windows(2)
            .any(|pair| pair == ["--cookies".to_string(), "C:\\cookies.txt".to_string()]));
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

    #[test]
    fn reads_ytdlp_shebang_interpreter() {
        assert_eq!(
            interpreter_from_shebang(b"#!/usr/bin/python3\n# EASY-INSTALL-ENTRY-SCRIPT"),
            Some(PathBuf::from("/usr/bin/python3"))
        );
        assert_eq!(
            interpreter_from_shebang(b"#!/usr/bin/env python3\n"),
            Some(PathBuf::from("/usr/bin/env"))
        );
        assert_eq!(interpreter_from_shebang(b"not a script"), None);
    }

    #[test]
    fn system_install_strategies_come_first() {
        assert_eq!(
            secretstorage_strategies(true, true, false),
            vec![
                SecretstorageStrategy::Apt,
                SecretstorageStrategy::SudoPip,
                SecretstorageStrategy::UserPip,
            ]
        );
        assert_eq!(
            secretstorage_strategies(true, true, true),
            vec![
                SecretstorageStrategy::Apt,
                SecretstorageStrategy::RootPip,
                SecretstorageStrategy::UserPip,
            ]
        );
        assert_eq!(
            secretstorage_strategies(false, false, false),
            vec![SecretstorageStrategy::UserPip]
        );
    }

    #[test]
    fn install_commands_are_pep668_safe() {
        let python = Path::new("/usr/bin/python3");
        let apt = strategy_command(SecretstorageStrategy::Apt, python, "-S", false);
        assert_eq!(apt[0], "sudo");
        assert_eq!(apt[1], "-S");
        assert!(apt.contains(&"python3-secretstorage".to_string()));
        let pip = strategy_command(SecretstorageStrategy::SudoPip, python, "-S", false);
        assert_eq!(pip[0], "sudo");
        assert_eq!(pip[1], "-S");
        assert_eq!(pip[2], "/usr/bin/python3");
        assert!(pip.contains(&"--break-system-packages".to_string()));
        let user = strategy_command(SecretstorageStrategy::UserPip, python, "-n", false);
        assert_eq!(user[0], "/usr/bin/python3");
        assert!(user.contains(&"--user".to_string()));
        assert!(user.contains(&"--break-system-packages".to_string()));
    }

    #[test]
    fn detects_cookie_failures_from_yt_dlp_output() {
        assert!(is_cookie_failure(
            "ERROR: secretstorage not available as the `secretstorage` module is not installed"
        ));
        assert!(is_cookie_failure(
            "WARNING: failed to decrypt cookie (AES-CBC) because UTF-8 decoding failed"
        ));
        assert!(is_cookie_failure("ERROR: failed to load cookies"));
        assert!(is_cookie_failure(
            r#"ERROR: could not find chrome cookies database in "/home/user/.config/google-chrome""#
        ));
        assert!(!is_cookie_failure("ERROR: HTTP Error 403: Forbidden"));
    }

    #[test]
    fn chooses_keyrings_like_yt_dlp_cookies_py() {
        assert_eq!(keyring_for_desktop("GNOME", "", "", false), "gnomekeyring");
        assert_eq!(keyring_for_desktop("KDE", "kde", "6", false), "kwallet6");
        assert_eq!(keyring_for_desktop("KDE", "kde", "5", false), "kwallet5");
        assert_eq!(keyring_for_desktop("LXQt", "", "", false), "basictext");
        assert_eq!(
            keyring_for_desktop("unknown:desktop", "", "", false),
            "basictext"
        );
        assert_eq!(keyring_for_desktop("", "gnome", "", false), "gnomekeyring");
        assert_eq!(keyring_for_desktop("", "", "", true), "gnomekeyring");
    }

    #[test]
    fn gnome_keyring_cookies_use_secretstorage_or_basictext() {
        let setup = normalize_cookie_spec("chrome", true, "gnomekeyring", false, false);
        assert_eq!(setup.browser.as_deref(), Some("chrome+basictext"));
        assert!(setup.note.contains("secretstorage"));
        #[cfg(target_os = "linux")]
        assert!(cookies_need_secretstorage("chrome+gnomekeyring"));
        #[cfg(target_os = "linux")]
        assert!(!cookies_need_secretstorage("chrome+basictext"));

        let setup = normalize_cookie_spec("chrome", true, "gnomekeyring", true, false);
        assert_eq!(setup.browser.as_deref(), Some("chrome+gnomekeyring"));
        assert!(setup.note.is_empty());
    }

    #[test]
    fn automatic_basictext_fallback_upgrades_after_python_install() {
        let setup = normalize_cookie_spec("chrome", true, "gnomekeyring", true, false);
        assert_eq!(setup.browser.as_deref(), Some("chrome+gnomekeyring"));
        let explicit = normalize_cookie_spec("chrome+basictext", true, "gnomekeyring", true, false);
        assert_eq!(explicit.browser.as_deref(), Some("chrome+basictext"));
    }

    #[test]
    fn cookie_spec_preserves_profile_container_and_keyring() {
        let setup = normalize_cookie_spec(
            "firefox:my-profile::none",
            true,
            "gnomekeyring",
            false,
            false,
        );
        assert_eq!(setup.browser.as_deref(), Some("firefox:my-profile::none"));
        let setup = normalize_cookie_spec(
            "chrome+basictext:Default::work",
            true,
            "gnomekeyring",
            false,
            false,
        );
        assert_eq!(
            setup.browser.as_deref(),
            Some("chrome+basictext:Default::work")
        );
        let setup = normalize_cookie_spec("firefox+gnomekeyring", true, "gnomekeyring", true, true);
        assert_eq!(setup.browser.as_deref(), Some("firefox"));
        assert!(setup.note.contains("KEYRING"));
    }

    #[test]
    fn kwallet_and_unknown_browsers_get_safe_fallbacks() {
        let setup = normalize_cookie_spec("chrome", true, "kwallet6", false, false);
        assert_eq!(setup.browser.as_deref(), Some("chrome+basictext"));
        assert!(setup.note.contains("kwallet-query"));
        let setup = normalize_cookie_spec("not-a-browser", true, "gnomekeyring", false, false);
        assert_eq!(setup.browser, None);
        assert!(setup.note.contains("Unsupported browser"));
    }

    #[test]
    fn cookie_args_disable_bad_cookie_sources_explicitly() {
        let mut settings = Settings::default();
        let args = cookie_args(&settings);
        assert!(args.contains(&"--no-cookies-from-browser".to_string()));
        assert!(args.contains(&"--no-cookies".to_string()));

        settings.cookies_from_browser = "chromium".to_string();
        settings.cookies_file = "/tmp/cookies.txt".to_string();
        let args = cookie_args(&settings);
        assert!(args.contains(&"--cookies-from-browser".to_string()));
        assert!(args.contains(&"--cookies".to_string()));
        assert!(args.contains(&"/tmp/cookies.txt".to_string()));
        assert!(!args.contains(&"--no-cookies-from-browser".to_string()));
    }
}
