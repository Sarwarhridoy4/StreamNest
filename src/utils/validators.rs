use std::net::IpAddr;

/// Maximum accepted URL length.
pub const MAX_URL_LENGTH: usize = 2048;
/// Maximum hostname length per RFC 1035.
pub const MAX_HOSTNAME_LENGTH: usize = 253;

/// Ports that are never allowed (privileged or commonly dangerous services).
pub const BLOCKED_PORTS: &[u16] = &[
    20, 21, 22, 23, 25, 53, 69, 110, 111, 135, 139, 143, 161, 389, 445, 587, 993, 995, 1433, 3306,
    3389, 5432, 5900, 6379, 8080, 8443, 27017,
];

/// Path/query fragments that hint at traversal or scheme injection.
pub const SUSPICIOUS_PATTERNS: &[&str] = &[
    "..",
    "%2e%2e",
    "%252e%252e",
    "/etc/",
    "/proc/",
    "/sys/",
    "file://",
    "javascript:",
    "data:",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UrlParts {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path_and_query: String,
}

fn split_host_port(authority: &str) -> Option<(String, Option<u16>)> {
    if let Some(stripped) = authority.strip_prefix('[') {
        let (host, rest) = stripped.split_once(']')?;
        let port = if rest.is_empty() {
            None
        } else if let Some(port) = rest.strip_prefix(':') {
            Some(port.parse().ok()?)
        } else {
            return None;
        };
        return Some((host.to_string(), port));
    }

    if let Some((host, port)) = authority.rsplit_once(':') {
        if !port.is_empty() && port.chars().all(|ch| ch.is_ascii_digit()) {
            return Some((host.to_string(), Some(port.parse().ok()?)));
        }
        if port.is_empty() {
            return Some((host.to_string(), None));
        }
    }
    Some((authority.to_string(), None))
}

/// Minimal, dependency-free HTTP(S) URL splitter.
pub fn parse_url(url: &str) -> Option<UrlParts> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme.is_empty() || rest.is_empty() {
        return None;
    }
    let (authority, tail) = match rest.find(['/', '?', '#']) {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, ""),
    };
    if authority.is_empty() {
        return None;
    }
    let (host, port) = split_host_port(authority)?;
    Some(UrlParts {
        scheme: scheme.to_ascii_lowercase(),
        host,
        port,
        path_and_query: tail.to_string(),
    })
}

fn is_blocked_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                || octets[0] >= 240
                || (octets[0] == 100 && (64..=127).contains(&octets[1]))
        }
        IpAddr::V6(v6) => {
            let segments = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
                || v6.to_ipv4_mapped().is_some()
        }
    }
}

/// Validates that a URL is a safe, public HTTP(S) resource.
pub fn is_valid_url(url: &str) -> bool {
    let normalized = url.trim();
    if normalized.is_empty() || normalized.len() > MAX_URL_LENGTH {
        return false;
    }
    if normalized.contains('@') {
        return false;
    }

    let Some(parts) = parse_url(normalized) else {
        return false;
    };
    if parts.scheme != "http" && parts.scheme != "https" {
        return false;
    }

    let lowered_path = parts.path_and_query.to_ascii_lowercase();
    if SUSPICIOUS_PATTERNS
        .iter()
        .any(|pattern| lowered_path.contains(pattern))
    {
        return false;
    }

    let host = parts.host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.len() > MAX_HOSTNAME_LENGTH {
        return false;
    }
    if host == "localhost" || host.ends_with(".local") {
        return false;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_blocked_ip(&ip) {
            return false;
        }
    }
    if let Some(port) = parts.port {
        if BLOCKED_PORTS.contains(&port) {
            return false;
        }
    }
    true
}

/// Strips path-reserved characters from a user supplied file name fragment.
#[allow(dead_code)]
pub fn sanitize_filename_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut previous_underscore = false;
    for ch in value.chars() {
        let reserved = matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
        if reserved {
            if !previous_underscore {
                out.push('_');
                previous_underscore = true;
            }
        } else {
            out.push(ch);
            previous_underscore = false;
        }
    }
    let trimmed = out
        .trim_matches(|ch: char| ch == '_' || ch == '.' || ch == ' ')
        .to_string();
    if trimmed.is_empty() {
        "download".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_public_https_urls() {
        assert!(is_valid_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_valid_url("http://example.com/video.mp4"));
        assert!(is_valid_url("https://example.com:443/stream"));
    }

    #[test]
    fn rejects_private_and_local_hosts() {
        assert!(!is_valid_url("http://localhost/video"));
        assert!(!is_valid_url("http://127.0.0.1/video"));
        assert!(!is_valid_url("http://192.168.1.20/video"));
        assert!(!is_valid_url("http://10.0.0.5/video"));
        assert!(!is_valid_url("http://169.254.1.1/video"));
        assert!(!is_valid_url("http://[::1]/video"));
        assert!(!is_valid_url("http://printer.local/video"));
        assert!(!is_valid_url("http://0.0.0.0/video"));
    }

    #[test]
    fn rejects_dangerous_schemes_and_credentials() {
        assert!(!is_valid_url("file:///etc/passwd"));
        assert!(!is_valid_url("javascript:alert(1)"));
        assert!(!is_valid_url("data:text/html,hello"));
        assert!(!is_valid_url("https://user:pass@example.com/video"));
        assert!(!is_valid_url(""));
        assert!(!is_valid_url("   "));
    }

    #[test]
    fn rejects_traversal_fragments() {
        assert!(!is_valid_url("https://example.com/../../etc/passwd"));
        assert!(!is_valid_url("https://example.com/%2e%2e/secret"));
    }

    #[test]
    fn rejects_blocked_ports() {
        assert!(!is_valid_url("https://example.com:22/video"));
        assert!(!is_valid_url("http://example.com:6379/"));
    }

    #[test]
    fn rejects_overlong_urls() {
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_LENGTH));
        assert!(!is_valid_url(&long));
    }

    #[test]
    fn parses_host_and_port() {
        let parts = parse_url("https://example.com:8443/watch?v=1").expect("url should parse");
        assert_eq!(parts.scheme, "https");
        assert_eq!(parts.host, "example.com");
        assert_eq!(parts.port, Some(8443));
        assert_eq!(parts.path_and_query, "/watch?v=1");
    }

    #[test]
    fn sanitizes_reserved_characters() {
        assert_eq!(sanitize_filename_component("a/b:c*d?.mp4"), "a_b_c_d_.mp4");
        assert_eq!(sanitize_filename_component(""), "download");
        assert_eq!(sanitize_filename_component(".."), "download");
    }
}
