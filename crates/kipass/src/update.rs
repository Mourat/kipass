//! Update check: asks GitHub which release "latest" points to. Nothing is sent but this
//! one request, and nothing is downloaded or installed.

use gtk4::{gio, glib, prelude::*};

pub const RELEASES_URL: &str = "https://github.com/Mourat/kipass/releases/latest";

/// Version of the newest release, for example "0.2.1".
pub async fn latest() -> Result<String, String> {
    let client = gio::SocketClient::new();
    client.set_tls(true);
    client.set_timeout(20);
    let conn = client.connect_to_host_future("github.com:443", 443).await.map_err(|e| e.to_string())?;
    // The release page answers with a redirect to ".../releases/tag/vX.Y.Z"; its headers are enough.
    let req = "HEAD /Mourat/kipass/releases/latest HTTP/1.1\r\nHost: github.com\r\nUser-Agent: KiPass\r\nConnection: close\r\n\r\n";
    conn.output_stream().write_all_future(req.as_bytes().to_vec(), glib::Priority::DEFAULT).await.map_err(|(_, e)| e.to_string())?;
    let input = conn.input_stream();
    let mut head = Vec::new();
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 64 * 1024 {
        let chunk = input.read_bytes_future(4096, glib::Priority::DEFAULT).await.map_err(|e| e.to_string())?;
        if chunk.is_empty() {
            break;
        }
        head.extend_from_slice(&chunk);
    }
    let _ = conn.close_future(glib::Priority::DEFAULT).await;
    version_from_headers(&String::from_utf8_lossy(&head)).ok_or_else(|| "no release found".to_string())
}

fn version_from_headers(head: &str) -> Option<String> {
    let location = head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("location")).map(|(_, v)| v.trim()))?;
    let tag = location.rsplit_once("/tag/")?.1;
    let v = tag.trim_start_matches('v');
    parse(v).map(|_| v.to_string())
}

fn parse(v: &str) -> Option<Vec<u32>> {
    v.split('.').map(|p| p.parse().ok()).collect()
}

/// True when `latest` is a higher version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((parse(latest), parse(current)), (Some(a), Some(b)) if a > b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_redirect_and_compares_versions() {
        let head = "HTTP/1.1 302 Found\r\nlocation: https://github.com/Mourat/kipass/releases/tag/v0.10.2\r\n\r\n";
        assert_eq!(version_from_headers(head).as_deref(), Some("0.10.2"));
        assert_eq!(version_from_headers("HTTP/1.1 404 Not Found\r\n\r\n"), None);
        assert!(is_newer("0.10.2", "0.9.9"));
        assert!(is_newer("0.2.2", "0.2.1"));
        assert!(!is_newer("0.2.1", "0.2.1"));
        assert!(!is_newer("0.2.0", "0.2.1"));
        assert!(!is_newer("garbage", "0.2.1"));
    }
}
