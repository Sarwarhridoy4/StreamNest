use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::Stdio;

use crate::platform;

pub const FFMPEG_MIN_VERSION: (u32, u32, u32) = (4, 0, 0);
pub const FFMPEG_OK_SENTINEL: &str = "ffmpeg version";
pub const MAX_PASSWORD_LENGTH: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FFmpegVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    #[allow(dead_code)]
    pub raw: String,
}

impl FFmpegVersion {
    /// Parses `ffmpeg version 5.1.2 ...` style strings without a regex engine.
    pub fn parse(raw: &str) -> Self {
        let lowered = raw.to_ascii_lowercase();
        let mut result = Self {
            major: 0,
            minor: 0,
            patch: 0,
            raw: raw.to_string(),
        };

        let Some(position) = lowered.find(FFMPEG_OK_SENTINEL) else {
            return result;
        };
        let rest = &raw[position + FFMPEG_OK_SENTINEL.len()..];
        let rest = rest.trim_start();

        let numeric: String = rest
            .chars()
            .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
            .collect();
        if numeric.is_empty() {
            return result;
        }

        let mut parts: Vec<u32> = numeric
            .split('.')
            .filter_map(|part| part.parse().ok())
            .collect();
        while parts.len() < 3 {
            parts.push(0);
        }
        result.major = parts[0];
        result.minor = parts[1];
        result.patch = parts[2];
        result
    }

    pub fn meets_minimum(&self) -> bool {
        (self.major, self.minor, self.patch) >= FFMPEG_MIN_VERSION
    }
}

impl fmt::Display for FFmpegVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Debug, Default)]
pub struct FfmpegInfo {
    pub found: bool,
    pub bin_path: Option<PathBuf>,
    pub version: Option<FFmpegVersion>,
    pub diagnostic: Option<String>,
}

fn run_version_command(_timeout_seconds: u64) -> (String, String, i32) {
    let Some(bin) = platform::which("ffmpeg") else {
        return (String::new(), "ffmpeg executable not found".to_string(), -1);
    };

    match platform::command(bin)
        .arg("-version")
        .stdin(Stdio::null())
        .output()
    {
        Ok(output) => (
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
            output.status.code().unwrap_or(-1),
        ),
        Err(err) => (String::new(), err.to_string(), -1),
    }
}

/// Detects FFmpeg, validates it runs, and parses its version.
pub fn detect() -> FfmpegInfo {
    let mut info = FfmpegInfo::default();
    let Some(bin_path) = platform::which("ffmpeg") else {
        info.diagnostic = Some("ffmpeg not found in PATH".to_string());
        return info;
    };

    let (stdout, stderr, code) = run_version_command(5);
    if code != 0 || !stdout.to_ascii_lowercase().contains(FFMPEG_OK_SENTINEL) {
        let detail = stderr
            .lines()
            .chain(stdout.lines())
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("unknown error");
        info.diagnostic = Some(format!("ffmpeg at {} failed: {detail}", bin_path.display()));
        return info;
    }

    let first_line = stdout.lines().next().unwrap_or_default();
    info.found = true;
    info.bin_path = Some(bin_path);
    info.version = Some(FFmpegVersion::parse(first_line));
    info
}

#[allow(dead_code)]
pub fn version_string() -> Option<String> {
    detect().version.map(|version| version.to_string())
}

#[allow(dead_code)]
pub fn diagnostic() -> Option<String> {
    let info = detect();
    if info.found {
        match &info.version {
            None => Some(format!(
                "FFmpeg detected at {}, but its version could not be parsed.",
                info.bin_path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default()
            )),
            Some(version) if !version.meets_minimum() => Some(format!(
                "FFmpeg {version} is installed, but version {}.{}.{}+ is required.",
                FFMPEG_MIN_VERSION.0, FFMPEG_MIN_VERSION.1, FFMPEG_MIN_VERSION.2
            )),
            Some(_) => None,
        }
    } else {
        info.diagnostic
            .or_else(|| Some("FFmpeg is not available.".to_string()))
    }
}

pub fn supports_auto_install() -> bool {
    if platform::is_android() {
        return false;
    }
    matches!(
        platform::os_family(),
        platform::OsFamily::Linux | platform::OsFamily::MacOs | platform::OsFamily::Windows
    )
}

pub fn install_hint() -> String {
    if platform::is_android() {
        return "FFmpeg not found. Android builds should bundle FFmpeg or use media that does not require post-processing.".to_string();
    }

    let base = "FFmpeg not found.";
    match platform::os_family() {
        platform::OsFamily::Linux => {
            format!("{base} Install with your package manager, e.g. `sudo apt install ffmpeg`.")
        }
        platform::OsFamily::MacOs => {
            format!("{base} Install with Homebrew: `brew install ffmpeg`.")
        }
        platform::OsFamily::Windows => {
            format!("{base} Install via Winget: `winget install Gyan.FFmpeg`.")
        }
        platform::OsFamily::Other => {
            format!("{base} Install FFmpeg and ensure it is available in PATH.")
        }
    }
}

#[derive(Clone, Debug)]
pub struct InstallStep {
    pub command: Vec<String>,
    pub requires_sudo: bool,
}

impl InstallStep {
    pub fn display(&self) -> String {
        let prefix = if self.requires_sudo && !platform::is_root() {
            "sudo "
        } else {
            ""
        };
        format!("{prefix}{}", self.command.join(" "))
    }
}

fn step(parts: &[&str], requires_sudo: bool) -> InstallStep {
    InstallStep {
        command: parts.iter().map(|part| part.to_string()).collect(),
        requires_sudo,
    }
}

/// Builds the platform specific FFmpeg install plan.
pub fn install_plan() -> Result<Vec<InstallStep>, String> {
    match platform::os_family() {
        platform::OsFamily::Windows => {
            if platform::which("winget").is_none() {
                return Err("Winget was not found. Install App Installer from the Microsoft Store, then retry.".to_string());
            }
            Ok(vec![step(
                &[
                    "winget",
                    "install",
                    "--id",
                    "Gyan.FFmpeg",
                    "-e",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                ],
                false,
            )])
        }
        platform::OsFamily::MacOs => {
            if platform::which("brew").is_none() {
                return Err("Homebrew was not found. Install Homebrew first, then run the FFmpeg install again.".to_string());
            }
            Ok(vec![step(&["brew", "install", "ffmpeg"], false)])
        }
        platform::OsFamily::Linux => {
            if !platform::is_root() && platform::which("sudo").is_none() {
                return Err("sudo is required for automatic installation. Install FFmpeg manually or run the app as root.".to_string());
            }
            if platform::which("apt-get").is_some() {
                return Ok(vec![
                    step(&["apt-get", "update"], true),
                    step(&["apt-get", "install", "-y", "ffmpeg"], true),
                ]);
            }
            if platform::which("dnf").is_some() {
                return Ok(vec![step(&["dnf", "install", "-y", "ffmpeg"], true)]);
            }
            if platform::which("yum").is_some() {
                return Ok(vec![step(&["yum", "install", "-y", "ffmpeg"], true)]);
            }
            if platform::which("pacman").is_some() {
                return Ok(vec![step(&["pacman", "-S", "--noconfirm", "ffmpeg"], true)]);
            }
            if platform::which("zypper").is_some() {
                return Ok(vec![step(
                    &["zypper", "--non-interactive", "install", "ffmpeg"],
                    true,
                )]);
            }
            Err("No supported package manager was detected. Install FFmpeg manually for your distribution.".to_string())
        }
        platform::OsFamily::Other => {
            Err("Automatic FFmpeg installation is unsupported on this platform.".to_string())
        }
    }
}

/// True when the plan contains privileged steps and sudo is not passwordless.
pub fn plan_requires_password(plan: &[InstallStep]) -> bool {
    if !plan.iter().any(|step| step.requires_sudo) || platform::is_root() {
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

pub fn validate_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Password is required.".to_string());
    }
    if password.chars().count() > MAX_PASSWORD_LENGTH {
        return Err("Password is too long.".to_string());
    }
    if password.chars().any(|ch| ch.is_control()) {
        return Err("Password contains invalid characters.".to_string());
    }
    Ok(())
}

/// Runs one install step, streaming output lines to `log`.
pub fn run_step(
    install_step: &InstallStep,
    password: Option<&str>,
    mut log: impl FnMut(String),
) -> Result<String, String> {
    if install_step.command.is_empty() {
        return Err("Install command was empty.".to_string());
    }

    let use_sudo = install_step.requires_sudo && !platform::is_root();
    let mut parts = install_step.command.clone();
    if use_sudo {
        parts.insert(0, "-S".to_string());
        parts.insert(0, "sudo".to_string());
    }

    let program = parts.remove(0);
    let mut command = platform::command(program);
    command
        .args(&parts)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command.spawn().map_err(|err| err.to_string())?;

    if let Some(password) = password {
        if let Some(stdin) = child.stdin.as_mut() {
            let _ = stdin.write_all(format!("{password}\n").as_bytes());
            let _ = stdin.flush();
        }
    }
    drop(child.stdin.take());

    let (line_tx, line_rx) = std::sync::mpsc::channel::<String>();

    let stderr_reader = child.stderr.take().map(|handle| {
        let sender = line_tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(handle).lines().map_while(Result::ok) {
                let trimmed = line.trim_end().to_string();
                if !trimmed.is_empty() {
                    let _ = sender.send(trimmed);
                }
            }
        })
    });
    let stdout_reader = child.stdout.take().map(|handle| {
        let sender = line_tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(handle).lines().map_while(Result::ok) {
                let trimmed = line.trim_end().to_string();
                if !trimmed.is_empty() {
                    let _ = sender.send(trimmed);
                }
            }
        })
    });
    drop(line_tx);

    let mut output_lines: Vec<String> = Vec::new();
    for line in line_rx.iter() {
        log(line.clone());
        output_lines.push(line);
    }

    if let Some(handle) = stderr_reader {
        let _ = handle.join();
    }
    if let Some(handle) = stdout_reader {
        let _ = handle.join();
    }

    let status = child.wait().map_err(|err| err.to_string())?;
    if status.success() {
        return Ok(output_lines
            .last()
            .cloned()
            .unwrap_or_else(|| "OK".to_string()));
    }

    let message = output_lines
        .last()
        .cloned()
        .unwrap_or_else(|| "Unknown command failure".to_string());
    if use_sudo && message.to_ascii_lowercase().contains("password") {
        return Err("Invalid password or sudo denied access.".to_string());
    }
    Err(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_version() {
        let version = FFmpegVersion::parse("ffmpeg version 5.1.2 Copyright (c) 2000-2022");
        assert_eq!((version.major, version.minor, version.patch), (5, 1, 2));
        assert!(version.meets_minimum());
        assert_eq!(version.to_string(), "5.1.2");
    }

    #[test]
    fn parses_old_version() {
        let version = FFmpegVersion::parse("ffmpeg version 3.4.8 Copyright");
        assert!(!version.meets_minimum());
    }

    #[test]
    fn parses_invalid_version() {
        let version = FFmpegVersion::parse("something else entirely");
        assert_eq!((version.major, version.minor, version.patch), (0, 0, 0));
        assert!(!version.meets_minimum());
    }

    #[test]
    fn two_component_versions_are_supported() {
        let version = FFmpegVersion::parse("ffmpeg version 4.4-static");
        assert_eq!((version.major, version.minor, version.patch), (4, 4, 0));
        assert!(version.meets_minimum());
    }

    #[test]
    fn minimum_threshold_is_enforced() {
        let version = FFmpegVersion::parse("ffmpeg version 4.0.0");
        assert!(version.meets_minimum());
        let below = FFmpegVersion::parse("ffmpeg version 3.99.99");
        assert!(!below.meets_minimum());
    }

    #[test]
    fn validates_passwords() {
        assert!(validate_password("secret").is_ok());
        assert!(validate_password("").is_err());
        assert!(validate_password(&"a".repeat(MAX_PASSWORD_LENGTH + 1)).is_err());
        assert!(validate_password("bad\npassword").is_err());
    }

    #[test]
    fn install_hint_mentions_platform_tools() {
        let hint = install_hint();
        assert!(hint.starts_with("FFmpeg not found."));
    }
}
