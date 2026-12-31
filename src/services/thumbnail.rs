use std::process::{Command, Stdio};

use crate::platform;
use crate::utils::validators::is_valid_url;

/// Thumbnails are preview images, so keep the download small and the texture modest.
pub const MAX_THUMBNAIL_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_THUMBNAIL_EDGE: u32 = 640;

/// Decoded RGBA thumbnail plus the original bytes (kept for "Save thumbnail").
#[derive(Clone, Debug)]
pub struct ThumbnailData {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// YouTube reports `vi_webp` thumbnails for some clients; the equivalent JPG always exists.
pub fn normalize_url(url: &str) -> String {
    let mut normalized = url.trim().to_string();
    if normalized.contains("://i.ytimg.com/vi_webp/") {
        normalized = normalized.replace("://i.ytimg.com/vi_webp/", "://i.ytimg.com/vi/");
    }
    if normalized.contains("i.ytimg.com") {
        normalized = normalized.replace(".webp", ".jpg");
    }
    normalized
}

/// Metadata URLs are untrusted input: require the same public HTTP(S) checks as media URLs.
pub fn is_safe_url(url: &str) -> bool {
    is_valid_url(url)
        && url
            .chars()
            .all(|ch| !ch.is_control() && !ch.is_whitespace() && ch != '\\')
}

/// Fetches, decodes and downscales a thumbnail. Called from a worker thread only.
pub fn load(url: &str) -> Result<ThumbnailData, String> {
    let normalized = normalize_url(url);
    if !is_safe_url(&normalized) {
        return Err("Thumbnail URL is not a safe public HTTP(S) URL.".to_string());
    }
    let bytes = fetch_bytes(&normalized)?;
    let (width, height, pixels) = decode(&bytes)?;
    Ok(ThumbnailData {
        bytes,
        width,
        height,
        pixels,
    })
}

/// Downloads with an explicit argv vector; only curl/wget are used, never a shell.
fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let (program, mut args): (std::path::PathBuf, Vec<String>) =
        if let Some(curl) = platform::which("curl") {
            (
                curl,
                vec![
                    "--silent".into(),
                    "--show-error".into(),
                    "--fail".into(),
                    "--location".into(),
                    "--max-time".into(),
                    "15".into(),
                    "--connect-timeout".into(),
                    "8".into(),
                    "--max-filesize".into(),
                    MAX_THUMBNAIL_BYTES.to_string(),
                    "--proto".into(),
                    "=https,http".into(),
                    "--proto-redir".into(),
                    "=https,http".into(),
                ],
            )
        } else if let Some(wget) = platform::which("wget") {
            (
                wget,
                vec![
                    "--quiet".into(),
                    "--timeout=15".into(),
                    "--tries=1".into(),
                    "--output-document=-".into(),
                ],
            )
        } else {
            return Err("curl or wget is required to load thumbnail previews.".to_string());
        };
    args.push(url.to_string());

    let output = Command::new(program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|err| format!("Thumbnail download could not start: {err}"))?;

    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if detail.is_empty() {
            "Thumbnail download failed.".to_string()
        } else {
            detail
        });
    }
    if output.stdout.len() as u64 > MAX_THUMBNAIL_BYTES {
        return Err("Thumbnail image is too large to preview.".to_string());
    }
    if output.stdout.is_empty() {
        return Err("Thumbnail download returned no data.".to_string());
    }
    Ok(output.stdout)
}

/// Decodes PNG/JPEG bytes into RGBA pixels suitable for `egui::ColorImage`.
pub fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let image = image::load_from_memory(bytes)
        .map_err(|err| format!("Unsupported thumbnail image: {err}"))?;
    let image = if image.width() > MAX_THUMBNAIL_EDGE || image.height() > MAX_THUMBNAIL_EDGE {
        image.resize(
            MAX_THUMBNAIL_EDGE,
            MAX_THUMBNAIL_EDGE,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Ok((rgba.width(), rgba.height(), rgba.into_raw()))
}

/// File extension for the *original* bytes, used when saving the thumbnail.
pub fn extension(bytes: &[u8]) -> &'static str {
    match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => "png",
        Ok(image::ImageFormat::WebP) => "webp",
        Ok(image::ImageFormat::Gif) => "gif",
        _ => "jpg",
    }
}

#[cfg(test)]
fn png_bytes(width: u32, height: u32) -> Vec<u8> {
    use std::io::Cursor;

    let image = image::DynamicImage::ImageRgba8(image::RgbaImage::new(width, height));
    let mut buffer = Cursor::new(Vec::new());
    image
        .write_to(&mut buffer, image::ImageFormat::Png)
        .expect("png encoding should succeed");
    buffer.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_youtube_webp_thumbnails() {
        assert_eq!(
            normalize_url(" https://i.ytimg.com/vi_webp/abc123/hqdefault.webp "),
            "https://i.ytimg.com/vi/abc123/hqdefault.jpg"
        );
        assert_eq!(
            normalize_url("https://i.ytimg.com/vi/abc123/maxresdefault.jpg"),
            "https://i.ytimg.com/vi/abc123/maxresdefault.jpg"
        );
    }

    #[test]
    fn only_safe_public_urls_are_fetched() {
        assert!(is_safe_url("https://i.ytimg.com/vi/abc/hqdefault.jpg"));
        assert!(!is_safe_url("http://localhost/thumb.jpg"));
        assert!(!is_safe_url("file:///tmp/thumb.jpg"));
        assert!(!is_safe_url(
            "https://example.com/thumb.jpg\n--output=/tmp/x"
        ));
        assert!(!is_safe_url(""));
    }

    #[test]
    fn decodes_png_thumbnail_into_rgba() {
        let bytes = png_bytes(320, 180);
        let (width, height, pixels) = decode(&bytes).expect("png should decode");
        assert_eq!((width, height), (320, 180));
        assert_eq!(pixels.len(), (width * height * 4) as usize);
    }

    #[test]
    fn downscales_large_images() {
        let bytes = png_bytes(900, 600);
        let (width, height, pixels) = decode(&bytes).expect("png should decode");
        assert!(width <= MAX_THUMBNAIL_EDGE && height <= MAX_THUMBNAIL_EDGE);
        assert_eq!(width, 640);
        assert_eq!(pixels.len(), (width * height * 4) as usize);
    }

    #[test]
    fn rejects_non_image_bytes() {
        assert!(decode(b"this is not an image").is_err());
    }

    #[test]
    fn detects_the_original_image_extension() {
        assert_eq!(extension(&png_bytes(2, 2)), "png");
        assert_eq!(extension(b"unknown"), "jpg");
    }
}
