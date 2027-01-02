use std::path::Path;

use crate::utils::validators::sanitize_filename_component;

/// Maximum title length in Unicode characters for the explicit `--output` stem.
pub const MAX_TITLE_CHARS: usize = 120;
/// Filesystems limit one path component to 255 **bytes**, not characters (ext4/APFS/NTFS).
/// Bengali/Arabic/CJK are 3 bytes per char in UTF-8 and emoji are 4, so 120 characters can be
/// 360-480 bytes and yt-dlp fails with `Errno 36 File name too long` on the `.part` file.
/// 180 bytes leaves room for `.m4a.part`/`.info.json`, `-2` collision suffixes and
/// `-%(autonumber)s` under the same ceiling.
pub const MAX_STEM_BYTES: usize = 180;
const DEFAULT_STEM: &str = "streamnest-video";

/// A Unicode-safe, byte-safe file-name stem for a media title.
///
/// `--restrict-filenames` would reduce Bengali/Arabic/CJK titles to `_`, so StreamNest keeps
/// non-ASCII scripts intact and strips only filesystem-reserved characters. The stem is capped
/// by both characters and UTF-8 bytes. When the title is unusable (empty, only separators), the
/// media `id` (or a literal default) is used instead.
pub fn title_stem(title: &str, fallback: Option<&str>) -> String {
    if let Some(stem) = clean_stem(title) {
        return stem;
    }
    if let Some(stem) = fallback.and_then(clean_stem) {
        return stem;
    }
    DEFAULT_STEM.to_string()
}

/// Truncates on a UTF-8 character boundary, so the result is always valid UTF-8 and
/// `result.len() <= max_bytes`.
fn truncate_to_bytes(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_string();
    }
    let mut end = max_bytes.min(value.len());
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_string()
}

fn trim_separators(value: &str) -> &str {
    value.trim_matches(|ch: char| ch == '_' || ch == '.' || ch == ' ' || ch == '-')
}

fn clean_stem(value: &str) -> Option<String> {
    // Check the raw value first: sanitize_filename_component("_") yields "download", which
    // would otherwise hide the fact that the title has no usable characters.
    let separators = |ch: char| ch == '_' || ch == '.' || ch == '-' || ch.is_whitespace();
    if value.trim_matches(separators).is_empty() {
        return None;
    }
    let cleaned = sanitize_filename_component(value);
    let chars: String = cleaned.chars().take(MAX_TITLE_CHARS).collect();
    let stem = truncate_to_bytes(&chars, MAX_STEM_BYTES);
    let stem = trim_separators(&stem).to_string();
    (!stem.is_empty()).then_some(stem)
}

/// First free stem under `dir`, appending `-2`, `-3`, ... when `<stem>.<ext>` already exists.
/// Any extension counts, so a saved thumbnail or a `.part` file does not get overwritten.
/// The collision suffix is included in the byte budget.
pub fn unique_stem(dir: &Path, stem: &str) -> String {
    let stem = truncate_to_bytes(stem, MAX_STEM_BYTES);
    if !stem_taken(dir, &stem) {
        return stem;
    }
    for suffix in 2..1000 {
        let suffix = format!("-{suffix}");
        let base = truncate_to_bytes(&stem, MAX_STEM_BYTES.saturating_sub(suffix.len()));
        let candidate = format!("{base}{suffix}");
        if !stem_taken(dir, &candidate) {
            return candidate;
        }
    }
    let suffix = format!("-{}", std::process::id());
    let base = truncate_to_bytes(&stem, MAX_STEM_BYTES.saturating_sub(suffix.len()));
    format!("{base}{suffix}")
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
    }

    #[test]
    fn long_titles_are_capped_by_utf8_bytes_not_just_characters() {
        // 200 Bengali chars = 600 bytes: the old 120-char cap produced 360 bytes and yt-dlp
        // failed with Errno 36 (File name too long) on the .part file.
        let bengali = title_stem(&"ক".repeat(200), None);
        assert!(bengali.len() <= MAX_STEM_BYTES);
        assert!(bengali.len() >= MAX_STEM_BYTES - 2);
        assert!(bengali.chars().count() < 120);
        assert!(std::str::from_utf8(bengali.as_bytes()).is_ok());
        assert_eq!(bengali, trim_separators(&bengali));

        // 4-byte glyphs are also truncated on a char boundary.
        let emoji = title_stem(&"😀".repeat(200), None);
        assert!(emoji.len() <= MAX_STEM_BYTES);
        assert_eq!(emoji.len() % 4, 0);
        assert!(std::str::from_utf8(emoji.as_bytes()).is_ok());

        // Plain ASCII titles keep the full 120-character budget.
        let ascii = title_stem(&"a".repeat(200), None);
        assert_eq!(ascii, "a".repeat(MAX_TITLE_CHARS));
    }

    #[test]
    fn truncated_stems_fit_the_filesystem_limit_with_extensions() {
        let stem = title_stem(&"ক".repeat(200), None);
        // Worst-case output: stem + collision suffix + .m4a.part resume file.
        let filename = format!("{stem}-2.m4a.part");
        assert!(filename.len() < 255, "{} bytes is too long", filename.len());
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

    #[test]
    fn collision_suffixes_stay_within_the_byte_budget() {
        let dir = std::env::temp_dir().join(format!("streamnest-stem-long-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stem = title_stem(&"ক".repeat(200), None);
        std::fs::write(dir.join(format!("{stem}.mp4")), b"video").unwrap();
        let candidate = unique_stem(&dir, &stem);
        assert!(candidate.len() <= MAX_STEM_BYTES);
        assert!(candidate.ends_with("-2"));
        assert!(std::str::from_utf8(candidate.as_bytes()).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
