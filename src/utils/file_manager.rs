use std::path::{Path, PathBuf};

/// Maximum size in bytes for a single download (5 GB).
pub const MAX_DOWNLOAD_SIZE: u64 = 5 * 1024 * 1024 * 1024;

pub fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

pub fn default_download_dir() -> PathBuf {
    home_dir().join("Downloads")
}

pub fn tmp_dir() -> PathBuf {
    std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// Root directory for encrypted app state (`XDG_STATE_HOME` aware).
pub fn state_dir() -> PathBuf {
    if let Some(dir) = dirs::state_dir() {
        return dir.join("streamnest");
    }
    home_dir().join(".local").join("state").join("streamnest")
}

fn canonicalize_lossy(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Filesystem roots that user supplied paths may resolve within.
pub fn allowed_roots() -> Vec<PathBuf> {
    let mut roots = vec![home_dir(), tmp_dir(), default_download_dir()];
    for root in &mut roots {
        *root = canonicalize_lossy(root);
    }
    roots.sort();
    roots.dedup();
    roots
}

pub fn is_within_allowed_roots(path: &Path) -> bool {
    let resolved = canonicalize_lossy(path);
    allowed_roots()
        .iter()
        .any(|root| resolved.starts_with(root))
}

/// Normalizes a download directory, falling back to `~/Downloads` when unusable.
///
/// Returns `(path, used_fallback)`.
pub fn resolve_download_directory(input: Option<&str>) -> (PathBuf, bool) {
    let fallback = canonicalize_lossy(&default_download_dir());
    let trimmed = input.map(str::trim).filter(|value| !value.is_empty());

    let target = match trimmed {
        Some(value) => expand_tilde(value),
        None => fallback.clone(),
    };

    if std::fs::create_dir_all(&target).is_err() {
        let _ = std::fs::create_dir_all(&fallback);
        return (fallback, true);
    }

    let resolved = canonicalize_lossy(&target);
    if !is_within_allowed_roots(&resolved) {
        let _ = std::fs::create_dir_all(&fallback);
        return (fallback, true);
    }

    (resolved, false)
}

pub fn expand_tilde(value: &str) -> PathBuf {
    if value == "~" {
        return home_dir();
    }
    if let Some(rest) = value.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    PathBuf::from(value)
}

pub fn ensure_download_directory(input: Option<&str>) -> PathBuf {
    resolve_download_directory(input).0
}

pub fn format_bytes(num_bytes: Option<f64>) -> String {
    let Some(value) = num_bytes else {
        return "Unknown".to_string();
    };
    if !value.is_finite() || value <= 0.0 {
        return "Unknown".to_string();
    }

    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = value;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    format!("{size:.1} {}", UNITS[unit])
}

pub fn format_speed(bytes_per_second: Option<f64>) -> String {
    match bytes_per_second {
        Some(value) if value.is_finite() && value > 0.0 => {
            format!("{}/s", format_bytes(Some(value)))
        }
        _ => String::new(),
    }
}

pub fn format_eta(seconds: Option<u64>) -> String {
    let Some(total) = seconds else {
        return String::new();
    };

    let mins = total / 60;
    let secs = total % 60;
    let hrs = mins / 60;
    let mins = mins % 60;

    if hrs > 0 {
        format!("{hrs}h {mins}m {secs}s")
    } else if mins > 0 {
        format!("{mins}m {secs}s")
    } else {
        format!("{secs}s")
    }
}

/// Compact clock-style duration used by thumbnail badges and playlist rows.
pub fn format_duration(seconds: Option<u64>) -> String {
    let Some(total) = seconds else {
        return String::new();
    };
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

pub fn is_download_size_allowed(num_bytes: Option<u64>) -> bool {
    match num_bytes {
        Some(value) => value <= MAX_DOWNLOAD_SIZE,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_with_units() {
        assert_eq!(format_bytes(None), "Unknown");
        assert_eq!(format_bytes(Some(0.0)), "Unknown");
        assert_eq!(format_bytes(Some(512.0)), "512.0 B");
        assert_eq!(format_bytes(Some(1536.0)), "1.5 KB");
        assert_eq!(format_bytes(Some(5.0 * 1024.0 * 1024.0)), "5.0 MB");
    }

    #[test]
    fn formats_speed() {
        assert_eq!(format_speed(None), "");
        assert_eq!(format_speed(Some(0.0)), "");
        assert_eq!(format_speed(Some(2048.0)), "2.0 KB/s");
    }

    #[test]
    fn formats_eta() {
        assert_eq!(format_eta(None), "");
        assert_eq!(format_eta(Some(45)), "45s");
        assert_eq!(format_eta(Some(125)), "2m 5s");
        assert_eq!(format_eta(Some(3661)), "1h 1m 1s");
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(None), "");
        assert_eq!(format_duration(Some(0)), "0:00");
        assert_eq!(format_duration(Some(45)), "0:45");
        assert_eq!(format_duration(Some(605)), "10:05");
        assert_eq!(format_duration(Some(3661)), "1:01:01");
    }

    #[test]
    fn download_size_limit() {
        assert!(is_download_size_allowed(None));
        assert!(is_download_size_allowed(Some(MAX_DOWNLOAD_SIZE)));
        assert!(!is_download_size_allowed(Some(MAX_DOWNLOAD_SIZE + 1)));
    }

    #[test]
    fn expands_tilde_paths() {
        assert_eq!(expand_tilde("~"), home_dir());
        assert!(expand_tilde("~/Videos").ends_with("Videos"));
    }

    #[test]
    fn resolves_default_directory_inside_allowed_roots() {
        let (path, used_fallback) = resolve_download_directory(None);
        assert!(path.is_absolute());
        assert!(!used_fallback || path.ends_with("Downloads"));
        assert!(is_within_allowed_roots(&path));
    }
}
