use std::path::Path;

use crate::utils::validators::sanitize_filename_component;

/// Matches `--trim-filenames 120` and the `.120s` precision in the yt-dlp output template.
pub const MAX_TITLE_CHARS: usize = 120;
const DEFAULT_STEM: &str = "streamnest-video";

/// A Unicode-safe file-name stem for a media title.
///
/// `--restrict-filenames` would reduce Bengali/Arabic/CJK titles to `_`, so StreamNest keeps
/// non-ASCII scripts intact and strips only filesystem-reserved characters. When the title is
/// unusable (empty, only separators), the media `id` (or a literal default) is used instead.
pub fn title_stem(title: &str, fallback: Option<&str>) -> String {
    if let Some(stem) = clean_stem(title) {
        return stem;
    }
    if let Some(stem) = fallback.and_then(clean_stem) {
        return stem;
    }
    DEFAULT_STEM.to_string()
}

fn clean_stem(value: &str) -> Option<String> {
    // Check the raw value first: sanitize_filename_component("_") yields "download", which
    // would otherwise hide the fact that the title has no usable characters.
    let separators = |ch: char| ch == '_' || ch == '.' || ch == '-' || ch.is_whitespace();
    if value.trim_matches(separators).is_empty() {
        return None;
    }
    let cleaned = sanitize_filename_component(value);
    let stem: String = cleaned.chars().take(MAX_TITLE_CHARS).collect();
    let usable = !stem
        .trim_matches(|ch: char| ch == '_' || ch == '.' || ch == ' ' || ch == '-')
        .is_empty();
    usable.then_some(stem)
}

/// First free stem under `dir`, appending `-2`, `-3`, ... when `<stem>.<ext>` already exists.
/// Any extension counts, so a saved thumbnail or a `.part` file does not get overwritten.
pub fn unique_stem(dir: &Path, stem: &str) -> String {
    if !stem_taken(dir, stem) {
        return stem.to_string();
    }
    for suffix in 2..1000 {
        let candidate = format!("{stem}-{suffix}");
        if !stem_taken(dir, &candidate) {
            return candidate;
        }
    }
    format!("{stem}-{}", std::process::id())
}

fn stem_taken(dir: &Path, stem: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    let prefix = format!("{stem}.");
    entries.filter_map(Result::ok).any(|entry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        name == stem || name.starts_with(&prefix)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_unicode_titles_and_falls_back_to_the_id() {
        let bengali = "আর কোনো ছাড় নয়! ভারত বাংলাদেশের শক্তি রাষ্ট্র";
        assert_eq!(title_stem(bengali, Some("abc123")), bengali);
        assert_eq!(title_stem("_", Some("abc123")), "abc123");
        assert_eq!(title_stem("", None), DEFAULT_STEM);
        assert_eq!(title_stem("a/b:c*d?.mp4", None), "a_b_c_d_.mp4");
        assert_eq!(title_stem(&"ক".repeat(200), None).chars().count(), 120);
    }

    #[test]
    fn appends_a_suffix_when_the_stem_is_taken() {
        let dir = std::env::temp_dir().join(format!("streamnest-stem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique_stem(&dir, "Clip"), "Clip");
        std::fs::write(dir.join("Clip.mp4"), b"video").unwrap();
        assert_eq!(unique_stem(&dir, "Clip"), "Clip-2");
        std::fs::write(dir.join("Clip.jpg"), b"thumbnail").unwrap();
        assert_eq!(unique_stem(&dir, "Clip"), "Clip-2");
        std::fs::write(dir.join("Clip-2.mp4"), b"video").unwrap();
        assert_eq!(unique_stem(&dir, "Clip"), "Clip-3");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
