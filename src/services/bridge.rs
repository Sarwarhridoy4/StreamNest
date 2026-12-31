//! Local-only HTTP bridge for the bundled StreamNest browser extension.
//!
//! The extension runs in Chrome, Edge, Brave, Vivaldi, Opera and Firefox and sends the current
//! page/link to the desktop app over `127.0.0.1`. Nothing is exposed to the network and no
//! browser native-messaging host registration (which differs per browser) is required.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::utils::file_manager::state_dir;
use crate::utils::validators::is_valid_url;

pub const DEFAULT_PORT: u16 = 17836;
pub const MAX_BODY: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionRequest {
    pub url: String,
    pub mode: String,
    pub autostart: bool,
}

/// Port can be overridden for multi-user machines; the extension stores the same value.
pub fn port() -> u16 {
    std::env::var("STREAMNEST_EXTENSION_PORT")
        .ok()
        .and_then(|value| value.trim().parse::<u16>().ok())
        .filter(|port| *port > 0)
        .unwrap_or(DEFAULT_PORT)
}

/// Optional shared secret; when set, the extension must send `X-StreamNest-Token`.
pub fn token() -> Option<String> {
    std::env::var("STREAMNEST_EXTENSION_TOKEN")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn extension_dir() -> PathBuf {
    state_dir().join("extension")
}

/// Ships the unpacked extension with the app, ready for "Load unpacked" on Chromium browsers
/// and "Load Temporary Add-on" on Firefox.
pub fn install_files() -> PathBuf {
    let root = extension_dir();
    let files: &[(&str, &[u8])] = &[
        (
            "manifest.json",
            include_bytes!("../../extension/manifest.json"),
        ),
        (
            "background.js",
            include_bytes!("../../extension/background.js"),
        ),
        ("popup.html", include_bytes!("../../extension/popup.html")),
        ("popup.js", include_bytes!("../../extension/popup.js")),
        ("popup.css", include_bytes!("../../extension/popup.css")),
        (
            "options.html",
            include_bytes!("../../extension/options.html"),
        ),
        ("options.js", include_bytes!("../../extension/options.js")),
        ("README.md", include_bytes!("../../extension/README.md")),
        (
            "icons/icon-16.png",
            include_bytes!("../../extension/icons/icon-16.png"),
        ),
        (
            "icons/icon-32.png",
            include_bytes!("../../extension/icons/icon-32.png"),
        ),
        (
            "icons/icon-48.png",
            include_bytes!("../../extension/icons/icon-48.png"),
        ),
        (
            "icons/icon-128.png",
            include_bytes!("../../extension/icons/icon-128.png"),
        ),
    ];
    for (target, is_firefox) in [("chromium", false), ("firefox", true)] {
        let dir = root.join(target);
        let _ = std::fs::create_dir_all(dir.join("icons"));
        for (name, bytes) in files {
            let path = dir.join(name);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let bytes = if *name == "manifest.json" && is_firefox {
                include_bytes!("../../extension/manifest.firefox.json").to_vec()
            } else {
                bytes.to_vec()
            };
            if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
                let _ = std::fs::write(&path, bytes);
            }
        }
    }
    root
}

/// Starts the loopback listener on a daemon thread; the app drains requests as `AppEvent`s.
pub fn start(tx: Sender<ExtensionRequest>) {
    std::thread::Builder::new()
        .name("streamnest-extension-bridge".to_string())
        .spawn(move || serve(tx))
        .ok();
}

fn serve(tx: Sender<ExtensionRequest>) {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port()));
    let Ok(listener) = TcpListener::bind(address) else {
        return;
    };
    let _ = listener.set_nonblocking(true);
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                handle_connection(stream, &tx);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
}

fn handle_connection(stream: TcpStream, tx: &Sender<ExtensionRequest>) {
    let Ok(reader_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reader_stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();

    let mut headers: BTreeMap<String, String> = BTreeMap::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).is_err() || line == "\r\n" || line == "\n" || line.is_empty()
        {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    let length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_BODY);
    let mut body = vec![0u8; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }

    let mut response = respond(&method, &path, &headers, &body, tx);
    response.push_str("\r\n");
    let mut writer = stream;
    let _ = writer.write_all(response.as_bytes());
    let _ = writer.flush();
}

/// Builds a complete HTTP response (status line, headers, body).
fn respond(
    method: &str,
    path: &str,
    headers: &BTreeMap<String, String>,
    body: &[u8],
    tx: &Sender<ExtensionRequest>,
) -> String {
    if let Some(expected) = token() {
        if headers.get("x-streamnest-token").map(String::as_str) != Some(expected.as_str()) {
            return reply(
                401,
                r#"{"ok":false,"error":"Missing or invalid X-StreamNest-Token"}"#,
            );
        }
    }
    if method == "OPTIONS" {
        return reply(204, "");
    }
    if method == "GET" && path == "/ping" {
        return reply(
            200,
            &format!(
                r#"{{"ok":true,"app":"StreamNest","version":"{}","port":{}}}"#,
                env!("CARGO_PKG_VERSION"),
                port()
            ),
        );
    }
    if method != "POST" || (path != "/download" && path != "/queue") {
        return reply(404, r#"{"ok":false,"error":"Unknown endpoint"}"#);
    }
    let request = match parse_request(body) {
        Ok(request) => request,
        Err(error) => return reply(400, &json_error(&error)),
    };
    if tx.send(request.clone()).is_err() {
        return reply(503, r#"{"ok":false,"error":"StreamNest is shutting down"}"#);
    }
    reply(
        200,
        &format!(
            r#"{{"ok":true,"action":"{}","url":{},"mode":{}}}"#,
            if request.autostart {
                "download"
            } else {
                "queued"
            },
            quote(&request.url),
            quote(&request.mode)
        ),
    )
}

/// Parses and validates the extension's JSON payload.
pub fn parse_request(body: &[u8]) -> Result<ExtensionRequest, String> {
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "Expected a JSON body".to_string())?;
    let url = value
        .get("url")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if !is_valid_url(&url) {
        return Err("Invalid or unsafe HTTP(S) URL".to_string());
    }
    let mode = match value
        .get("mode")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("video")
    {
        "audio" => "audio",
        _ => "video",
    };
    let autostart = value
        .get("autostart")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    Ok(ExtensionRequest {
        url,
        mode: mode.to_string(),
        autostart,
    })
}

fn json_error(message: &str) -> String {
    format!(r#"{{"ok":false,"error":{}}}"#, quote(message))
}

fn quote(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
}

fn reply(status: u16, body: &str) -> String {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        503 => "Service Unavailable",
        _ => "OK",
    };
    format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: application/json\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Private-Network: true\r\n\
         Access-Control-Allow-Headers: Content-Type, X-StreamNest-Token\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Cache-Control: no-store\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

pub fn chromium_dir() -> PathBuf {
    extension_dir().join("chromium")
}

pub fn firefox_dir() -> PathBuf {
    extension_dir().join("firefox")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn parses_a_valid_extension_request() {
        let body =
            br#"{"url":"https://www.youtube.com/watch?v=abc","mode":"audio","autostart":false}"#;
        let request = parse_request(body).expect("valid request");
        assert_eq!(request.url, "https://www.youtube.com/watch?v=abc");
        assert_eq!(request.mode, "audio");
        assert!(!request.autostart);
    }

    #[test]
    fn defaults_to_video_and_autostart() {
        let request = parse_request(br#"{"url":"https://example.com/video"}"#).unwrap();
        assert_eq!(request.mode, "video");
        assert!(request.autostart);
    }

    #[test]
    fn rejects_unsafe_or_non_json_urls() {
        assert!(parse_request(br#"{"url":"http://127.0.0.1/secret"}"#).is_err());
        assert!(parse_request(br#"{"url":"javascript:alert(1)"}"#).is_err());
        assert!(parse_request(b"not json").is_err());
    }

    #[test]
    fn responses_are_cors_ready_for_extensions() {
        let (tx, rx) = channel();
        let response = respond(
            "POST",
            "/download",
            &BTreeMap::new(),
            br#"{"url":"https://youtu.be/abc"}"#,
            &tx,
        );
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("Access-Control-Allow-Private-Network: true"));
        assert!(response.contains("Access-Control-Allow-Origin: *"));
        assert!(response.contains(r#""ok":true"#));
        assert_eq!(rx.try_recv().unwrap().url, "https://youtu.be/abc");

        let preflight = respond("OPTIONS", "/download", &BTreeMap::new(), b"", &tx);
        assert!(preflight.starts_with("HTTP/1.1 204"));
        let ping = respond("GET", "/ping", &BTreeMap::new(), b"", &tx);
        assert!(ping.contains("\"app\":\"StreamNest\""));
    }

    #[test]
    fn extension_directories_are_inside_the_state_dir() {
        assert_eq!(chromium_dir().parent(), Some(extension_dir().as_path()));
        assert_eq!(firefox_dir().parent(), Some(extension_dir().as_path()));
        assert!(chromium_dir().ends_with("chromium"));
    }
}
