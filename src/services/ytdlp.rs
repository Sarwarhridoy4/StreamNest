use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::platform;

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
            Some(path) => Command::new(path),
            None => Command::new("yt-dlp"),
        }
    }

    pub fn missing_message(&self) -> String {
        match &self.program {
            Some(path) => format!("yt-dlp could not be started from {}", path.display()),
            None => "yt-dlp was not found in PATH. Install it with `pip install -U yt-dlp` or set STREAMNEST_YTDLP.".to_string(),
        }
    }

    /// Returns the installed yt-dlp version, if it can be queried.
    pub fn version(&self) -> Option<String> {
        if self.program.is_none() {
            return None;
        }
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

    /// Updates yt-dlp through pip/pipx, falling back to the self-update flag.
    pub fn update(&self) -> Result<String, String> {
        let attempts: Vec<Vec<String>> = vec![
            vec![
                "python3".into(),
                "-m".into(),
                "pip".into(),
                "install".into(),
                "-U".into(),
                "yt-dlp".into(),
            ],
            vec![
                "pip3".into(),
                "install".into(),
                "-U".into(),
                "yt-dlp".into(),
            ],
            vec!["pip".into(), "install".into(), "-U".into(), "yt-dlp".into()],
            vec!["pipx".into(), "upgrade".into(), "yt-dlp".into()],
        ];

        let mut errors: Vec<String> = Vec::new();
        for attempt in attempts {
            let Some(program) = platform::which(&attempt[0]) else {
                continue;
            };
            let output = Command::new(program)
                .args(&attempt[1..])
                .stdin(Stdio::null())
                .output()
                .map_err(|err| err.to_string())?;
            if output.status.success() {
                return Ok("yt-dlp updated successfully.".to_string());
            }
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            errors.push(if !stderr.is_empty() { stderr } else { stdout });
        }

        if self.program.is_some() {
            if let Ok(output) = self.command().arg("-U").stdin(Stdio::null()).output() {
                if output.status.success() {
                    return Ok("yt-dlp updated successfully.".to_string());
                }
                let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
                if !message.is_empty() {
                    errors.push(message);
                }
            }
        }

        let detail = errors
            .into_iter()
            .find(|message| !message.is_empty())
            .unwrap_or_else(|| "no pip or pipx executable was found".to_string());
        Err(format!("yt-dlp update failed: {detail}"))
    }
}
