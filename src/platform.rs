use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// `CREATE_NO_WINDOW`: a GUI-subsystem app must not pop a console for its child processes
/// (yt-dlp, ffmpeg, curl, Deno, PowerShell, ...).
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Windows creation flags StreamNest uses for every child process.
/// On other platforms it stays testable but has no production caller.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn child_creation_flags() -> u32 {
    #[cfg(windows)]
    {
        CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// Constructs a `Command` that never opens a console window on Windows.
///
/// StreamNest itself is a `windows_subsystem = "windows"` binary (pure GUI), so every
/// console-subsystem child would otherwise allocate a new console and flash a black window.
pub fn command<S: AsRef<OsStr>>(program: S) -> Command {
    let mut command = Command::new(program);
    apply_no_window(&mut command);
    command
}

/// Applies the same hidden-console policy to a `Command` built elsewhere.
pub fn apply_no_window(command: &mut Command) {
    #[cfg(windows)]
    {
        command.creation_flags(child_creation_flags());
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsFamily {
    Linux,
    MacOs,
    Windows,
    Other,
}

pub fn os_family() -> OsFamily {
    match std::env::consts::OS {
        "linux" => OsFamily::Linux,
        "macos" => OsFamily::MacOs,
        "windows" => OsFamily::Windows,
        _ => OsFamily::Other,
    }
}

pub fn os_name() -> &'static str {
    match os_family() {
        OsFamily::Linux => "linux",
        OsFamily::MacOs => "darwin",
        OsFamily::Windows => "windows",
        OsFamily::Other => "unknown",
    }
}

pub fn is_android() -> bool {
    std::env::consts::OS == "android" || std::env::var_os("ANDROID_ROOT").is_some()
}

/// Returns the effective user id on Linux when it can be read without extra crates.
pub fn effective_uid() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            return rest
                .split_whitespace()
                .nth(1)
                .and_then(|value| value.parse().ok());
        }
    }
    None
}

pub fn is_root() -> bool {
    effective_uid().map(|uid| uid == 0).unwrap_or(false)
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }

    #[cfg(not(unix))]
    {
        let _ = metadata;
        true
    }
}

/// PATH lookup equivalent of `shutil.which`.
pub fn which(bin: &str) -> Option<PathBuf> {
    let candidate = Path::new(bin);
    if candidate.components().count() > 1 {
        return if is_executable_file(candidate) {
            Some(candidate.to_path_buf())
        } else {
            None
        };
    }

    let path_var = std::env::var_os("PATH")?;
    let mut suffixes: Vec<String> = vec![String::new()];
    if os_family() == OsFamily::Windows {
        if let Ok(exts) = std::env::var("PATHEXT") {
            for ext in exts.split(';') {
                if !ext.is_empty() {
                    suffixes.push(ext.to_ascii_lowercase());
                }
            }
        }
        suffixes.push(".exe".to_string());
        suffixes.push(".cmd".to_string());
        suffixes.push(".bat".to_string());
    }

    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for suffix in &suffixes {
            let candidate = dir.join(format!("{bin}{suffix}"));
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn spawn_detached(mut command: Command) -> Result<(), String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

/// Opens a directory in the desktop file manager.
pub fn open_in_file_manager(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("Folder does not exist: {}", path.display()));
    }

    match os_family() {
        OsFamily::Windows => {
            let mut command = command("explorer");
            command.arg(path);
            spawn_detached(command)
        }
        OsFamily::MacOs => {
            let mut command = command("open");
            command.arg(path);
            spawn_detached(command)
        }
        _ => {
            let has_display = std::env::var_os("DISPLAY").is_some()
                || std::env::var_os("WAYLAND_DISPLAY").is_some();
            if !has_display {
                return Err("Cannot open folder: No GUI display detected".to_string());
            }
            let mut last_error = String::from("No file manager found");
            for program in [
                "xdg-open", "nautilus", "dolphin", "thunar", "nemo", "pcmanfm",
            ] {
                if which(program).is_none() {
                    continue;
                }
                let mut command = command(program);
                if program == "nautilus" {
                    command.arg("--no-desktop");
                }
                command.arg(path);
                match spawn_detached(command) {
                    Ok(()) => return Ok(()),
                    Err(err) => last_error = err,
                }
            }
            Err(format!("Open folder failed: {last_error}"))
        }
    }
}

/// Opens a URL in the default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    match os_family() {
        OsFamily::Windows => {
            let mut command = command("cmd");
            command.args(["/C", "start", "", url]);
            spawn_detached(command)
        }
        OsFamily::MacOs => {
            let mut command = command("open");
            command.arg(url);
            spawn_detached(command)
        }
        _ => {
            let mut command = command("xdg-open");
            command.arg(url);
            spawn_detached(command)
        }
    }
}

#[allow(dead_code)]
pub fn platform_name() -> String {
    if is_android() {
        "android".to_string()
    } else {
        os_name().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_finds_common_shell() {
        #[cfg(unix)]
        assert!(which("sh").is_some() || which("bash").is_some());
    }

    #[test]
    fn which_returns_none_for_missing_binary() {
        assert!(which("streamnest-definitely-missing-binary").is_none());
    }

    #[test]
    fn child_processes_never_request_a_console_window() {
        #[cfg(windows)]
        {
            assert_eq!(child_creation_flags(), 0x0800_0000);
        }
        #[cfg(not(windows))]
        assert_eq!(child_creation_flags(), 0);
        // Helper must still produce a usable command on every platform.
        let mut probe = command("streamnest-no-window-probe");
        apply_no_window(&mut probe);
        assert!(!probe.get_program().is_empty());
    }
}
