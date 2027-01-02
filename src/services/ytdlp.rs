use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::platform;
use crate::utils::file_manager::state_dir;

/// Standalone build of yt-dlp (a single self-contained executable, no Python runtime).
pub const DOWNLOAD_URL_LINUX: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp";
pub const DOWNLOAD_URL_MACOS: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos";
pub const DOWNLOAD_URL_WINDOWS: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";

/// Locates and drives the `yt-dlp` executable.
#[derive(Clone, Debug)]
pub struct YtDlp {
    program: Option<PathBuf>,
}

impl YtDlp {
    pub fn locate() -> Self {
        if let Some(custom) = std::env::var_os("STREAMNEST_YTDLP") {
            let path = PathBuf::from(custom);
            if path.exists() {
                return Self {
                    program: Some(path),
                };
            }
        }
        let managed = Self::managed_binary();
        if managed.is_file() {
            return Self {
                program: Some(managed),
            };
        }
        for name in ["yt-dlp", "yt-dlp.exe", "youtube-dl", "youtube-dl.exe"] {
            if let Some(path) = platform::which(name) {
                return Self {
                    program: Some(path),
                };
            }
        }
        Self { program: None }
    }

    pub fn is_available(&self) -> bool {
        self.program.is_some()
    }

    #[allow(dead_code)]
    pub fn program(&self) -> Option<&PathBuf> {
        self.program.as_ref()
    }

    pub fn command(&self) -> Command {
        match &self.program {
            Some(path) => platform::command(path),
            None => platform::command("yt-dlp"),
        }
    }

    pub fn missing_message(&self) -> String {
        match &self.program {
            Some(path) => format!("yt-dlp could not be started from {}", path.display()),
            None => format!(
                "yt-dlp was not found. Download the standalone binary from {} (no Python needed), \
                 use Settings -> Install / update yt-dlp, or set STREAMNEST_YTDLP.",
                Self::download_url()
            ),
        }
    }

    /// Directory where StreamNest keeps a downloaded standalone yt-dlp build.
    pub fn managed_dir() -> PathBuf {
        state_dir().join("tools")
    }

    pub fn managed_binary() -> PathBuf {
        let name = if cfg!(windows) {
            "yt-dlp.exe"
        } else {
            "yt-dlp"
        };
        Self::managed_dir().join(name)
    }

    pub fn download_url() -> &'static str {
        if cfg!(windows) {
            DOWNLOAD_URL_WINDOWS
        } else if cfg!(target_os = "macos") {
            DOWNLOAD_URL_MACOS
        } else {
            DOWNLOAD_URL_LINUX
        }
    }

    /// Returns the installed yt-dlp version, if it can be queried.
    pub fn version(&self) -> Option<String> {
        self.program.as_ref()?;
        let output = self
            .command()
            .arg("--version")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if version.is_empty() {
            None
        } else {
            Some(version)
        }
    }

    /// Age in days of a yt-dlp release (`YYYY.MM.DD`), when the tag is a dated release.
    pub fn version_age_days(version: &str) -> Option<i64> {
        let date = chrono::NaiveDate::parse_from_str(version.trim(), "%Y.%m.%d").ok()?;
        Some((chrono::Utc::now().date_naive() - date).num_days())
    }

    /// Installs or updates yt-dlp without Python: self-update, standalone download, package manager.
    pub fn update(&self) -> Result<String, String> {
        let mut errors: Vec<String> = Vec::new();

        if let Some(program) = &self.program {
            if let Ok(output) = platform::command(program)
                .arg("-U")
                .stdin(Stdio::null())
                .output()
            {
                if output.status.success() {
                    return Ok("yt-dlp updated itself successfully.".to_string());
                }
                let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
                if !message.is_empty() && !message.contains("not a self-update build") {
                    errors.push(message);
                }
            }
        }

        match self.download_standalone() {
            Ok(()) => {
                return Ok(format!(
                    "yt-dlp {} installed to {}.",
                    Self::version_of(&Self::managed_binary())
                        .unwrap_or_else(|| "binary".to_string()),
                    Self::managed_binary().display()
                ))
            }
            Err(err) => {
                if !err.is_empty() {
                    errors.push(err);
                }
            }
        }

        for attempt in Self::package_manager_commands() {
            let Some(program) = platform::which(&attempt[0]) else {
                continue;
            };
            let Ok(output) = platform::command(program)
                .args(&attempt[1..])
                .stdin(Stdio::null())
                .output()
            else {
                continue;
            };
            if output.status.success() {
                return Ok("yt-dlp updated through the platform package manager.".to_string());
            }
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let detail = if stderr.is_empty() { stdout } else { stderr };
            if !detail.is_empty() {
                errors.push(detail);
            }
        }

        let detail = errors
            .into_iter()
            .find(|message| !message.is_empty())
            .unwrap_or_else(|| "no supported installer was available".to_string());
        Err(format!("yt-dlp update failed: {detail}"))
    }

    fn version_of(program: &Path) -> Option<String> {
        let output = platform::command(program)
            .arg("--version")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if version.is_empty() {
            None
        } else {
            Some(version)
        }
    }

    /// Package-manager upgrades for distributions that ship yt-dlp as a native package.
    fn package_manager_commands() -> Vec<Vec<String>> {
        let mut commands: Vec<Vec<String>> = Vec::new();
        if cfg!(windows) {
            commands.push(vec![
                "winget".into(),
                "upgrade".into(),
                "--id".into(),
                "yt-dlp.yt-dlp".into(),
                "-e".into(),
                "--silent".into(),
            ]);
            commands.push(vec!["scoop".into(), "update".into(), "yt-dlp".into()]);
        } else if cfg!(target_os = "macos") {
            commands.push(vec!["brew".into(), "upgrade".into(), "yt-dlp".into()]);
        } else {
            commands.push(vec![
                "apt-get".into(),
                "install".into(),
                "--only-upgrade".into(),
                "-y".into(),
                "yt-dlp".into(),
            ]);
            commands.push(vec![
                "dnf".into(),
                "upgrade".into(),
                "-y".into(),
                "yt-dlp".into(),
            ]);
            commands.push(vec![
                "yum".into(),
                "update".into(),
                "-y".into(),
                "yt-dlp".into(),
            ]);
            commands.push(vec![
                "pacman".into(),
                "-S".into(),
                "--noconfirm".into(),
                "yt-dlp".into(),
            ]);
            commands.push(vec![
                "zypper".into(),
                "update".into(),
                "-y".into(),
                "yt-dlp".into(),
            ]);
        }
        commands
    }

    /// Downloads the official standalone binary into the managed tools directory.
    fn download_standalone(&self) -> Result<(), String> {
        let target = Self::managed_binary();
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("could not create {}: {err}", parent.display()))?;
        }
        let url = Self::download_url();
        let result = if let Some(curl) = platform::which("curl") {
            platform::command(curl)
                .args(["-fL", "--retry", "3", "-o"])
                .arg(&target)
                .arg(url)
                .stdin(Stdio::null())
                .output()
        } else if let Some(wget) = platform::which("wget") {
            platform::command(wget)
                .arg("-O")
                .arg(&target)
                .arg(url)
                .stdin(Stdio::null())
                .output()
        } else {
            return Err("neither curl nor wget is available to download yt-dlp".to_string());
        };

        let output = result.map_err(|err| format!("download failed: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "download failed".to_string()
            } else {
                stderr
            });
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755));
        }

        if Self::version_of(&target).is_none() {
            return Err(format!(
                "downloaded file at {} is not runnable",
                target.display()
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_binary_lives_in_the_tools_directory() {
        let binary = YtDlp::managed_binary();
        assert_eq!(binary.parent(), Some(YtDlp::managed_dir().as_path()));
    }

    #[test]
    fn parses_dated_release_versions() {
        let age = YtDlp::version_age_days("2020.01.01").expect("dated release");
        assert!(age > 0, "past release should be positive, got {age}");
        assert!(YtDlp::version_age_days("nightly").is_none());
        assert!(YtDlp::version_age_days("").is_none());
    }

    #[test]
    fn download_url_matches_the_platform() {
        let url = YtDlp::download_url();
        assert!(url.starts_with("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp"));
        if cfg!(windows) {
            assert!(url.ends_with(".exe"));
        }
    }

    #[test]
    fn missing_message_points_at_the_standalone_binary() {
        let ytdlp = YtDlp { program: None };
        let message = ytdlp.missing_message();
        assert!(message.contains("github.com/yt-dlp/yt-dlp/releases"));
        assert!(!message.contains("pip"));
    }
}
