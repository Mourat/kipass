//! Updates from the GitHub releases: find the newest version, download its files,
//! check them against the release's SHA256SUMS and run its installer.

use gtk4::{gio, glib, prelude::*};

pub const RELEASES_URL: &str = "https://github.com/Mourat/kipass/releases/latest";
const DOWNLOAD_URL: &str = "https://github.com/Mourat/kipass/releases/download";
/// The release files the update needs, as the installer expects them next to each other.
const FILES: [&str; 2] = ["kipass-linux-x86_64", "install-kipass.sh"];

/// Version of the newest release, for example "0.2.1".
pub async fn latest() -> Result<String, String> {
    // The release page answers with a redirect to ".../releases/tag/vX.Y.Z"; its headers are enough.
    let (_, head, _) = request("HEAD", RELEASES_URL).await?;
    version_from_headers(&head).ok_or_else(|| "no release found".to_string())
}

/// Download release `version`, check it and install it with its own installer.
pub async fn install(version: &str) -> Result<(), String> {
    let base = format!("{DOWNLOAD_URL}/v{version}");
    let sums = String::from_utf8(download(&format!("{base}/SHA256SUMS")).await?).map_err(|e| e.to_string())?;
    let dir = glib::user_cache_dir().join("kipass").join("update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for name in FILES {
        let data = download(&format!("{base}/{name}")).await?;
        let want = expected_sum(&sums, name).ok_or_else(|| format!("{name}: no checksum in SHA256SUMS"))?;
        if hex(&kdbx::sha256(&[&data])) != want {
            return Err(format!("{name}: the checksum does not match"));
        }
        std::fs::write(dir.join(name), &data).map_err(|e| e.to_string())?;
    }
    let script = dir.join(FILES[1]);
    let p = gio::Subprocess::newv(&["sh".as_ref(), script.as_os_str()], gio::SubprocessFlags::STDOUT_SILENCE | gio::SubprocessFlags::STDERR_SILENCE).map_err(|e| e.to_string())?;
    p.wait_check_future().await.map_err(|e| e.to_string())
}

/// GET `url`, following redirects (release files live on another host).
async fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut url = url.to_string();
    for _ in 0..5 {
        let (status, head, body) = request("GET", &url).await?;
        match status {
            200 => return Ok(body),
            301 | 302 | 303 | 307 | 308 => url = header(&head, "location").ok_or("redirect without a location")?.to_string(),
            _ => return Err(format!("HTTP {status}: {url}")),
        }
    }
    Err("too many redirects".into())
}

/// One HTTPS request. HTTP/1.0 keeps it simple: no chunked bodies, the server closes the connection.
async fn request(method: &str, url: &str) -> Result<(u32, String, Vec<u8>), String> {
    let rest = url.strip_prefix("https://").ok_or("not an https address")?;
    let (host, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, "/".into()));
    let client = gio::SocketClient::new();
    client.set_tls(true);
    client.set_timeout(30);
    let conn = client.connect_to_host_future(host, 443).await.map_err(|e| e.to_string())?;
    let req = format!("{method} {path} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: KiPass\r\n\r\n");
    conn.output_stream().write_all_future(req.into_bytes(), glib::Priority::DEFAULT).await.map_err(|(_, e)| e.to_string())?;
    let input = conn.input_stream();
    let mut data = Vec::new();
    loop {
        match input.read_bytes_future(64 * 1024, glib::Priority::DEFAULT).await {
            Ok(chunk) if chunk.is_empty() => break,
            Ok(chunk) => data.extend_from_slice(&chunk),
            // Some servers close without a TLS goodbye; Content-Length below catches a cut body.
            Err(_) if !data.is_empty() => break,
            Err(e) => return Err(e.to_string()),
        }
        if data.len() > 200 << 20 {
            return Err("the answer is too large".into());
        }
    }
    let _ = conn.close_future(glib::Priority::DEFAULT).await;
    let end = data.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no HTTP answer")?;
    let head = String::from_utf8_lossy(&data[..end]).into_owned();
    let body = data[end + 4..].to_vec();
    let status = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).ok_or("no HTTP status")?;
    if method == "GET" && status == 200 {
        if let Some(len) = header(&head, "content-length").and_then(|l| l.parse::<usize>().ok()) {
            if len != body.len() {
                return Err("the download was cut off".into());
            }
        }
    }
    Ok((status, head, body))
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()))
}

fn version_from_headers(head: &str) -> Option<String> {
    let tag = header(head, "location")?.rsplit_once("/tag/")?.1;
    let v = tag.trim_start_matches('v');
    parse(v).map(|_| v.to_string())
}

/// The hash for `name` in a `sha256sum` listing ("<hex>  <name>").
fn expected_sum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| l.split_once(' ').filter(|(_, n)| n.trim().trim_start_matches('*') == name).map(|(h, _)| h.to_ascii_lowercase()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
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
        let head = "HTTP/1.1 302 Found\r\nlocation: https://github.com/Mourat/kipass/releases/tag/v0.10.2";
        assert_eq!(version_from_headers(head).as_deref(), Some("0.10.2"));
        assert_eq!(version_from_headers("HTTP/1.1 404 Not Found"), None);
        assert!(is_newer("0.10.2", "0.9.9"));
        assert!(is_newer("0.2.2", "0.2.1"));
        assert!(!is_newer("0.2.1", "0.2.1"));
        assert!(!is_newer("0.2.0", "0.2.1"));
        assert!(!is_newer("garbage", "0.2.1"));
    }

    #[test]
    fn finds_checksums() {
        let sums = "AB12  kipass-linux-x86_64\ncd34  install-kipass.sh\n";
        assert_eq!(expected_sum(sums, "kipass-linux-x86_64").as_deref(), Some("ab12"));
        assert_eq!(expected_sum(sums, "install-kipass.sh").as_deref(), Some("cd34"));
        assert_eq!(expected_sum(sums, "other"), None);
        assert_eq!(hex(&[0, 255, 16]), "00ff10");
    }
}
