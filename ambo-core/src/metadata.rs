use std::{io, path::Path, process::Command};
use url::Url;

/// Browser-provided metadata is a routing hint, not an authentication signal.
pub fn origin_host(path: &Path) -> io::Result<Option<String>> {
    // GIO metadata is used by the original AyoDownload prototype.
    // Missing GIO or unavailable metadata must not prevent xattr fallback.
    if let Ok(output) = Command::new("timeout")
        .env("LC_ALL", "C")
        .args(["--kill-after=1s", "5s", "gio", "info", "-a", "metadata::download-uri", "--"])
        .arg(path)
        .output()
    {
        if output.status.success() {
            if let Ok(value) = std::str::from_utf8(&output.stdout) {
                if let Some(host) = gio_origin_host(value) { return Ok(Some(host)); }
            }
        }
    }
    for key in ["user.xdg.origin.url", "user.xdg.referrer.url"] {
        if let Some(raw) = xattr::get(path, key)? {
            if let Ok(value) = std::str::from_utf8(&raw) {
                if let Some(host) = url_host(value.trim_matches(char::from(0)).trim()) {
                    return Ok(Some(host));
                }
            }
        }
    }
    Ok(None)
}

fn gio_origin_host(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let value = line.trim_start().strip_prefix("metadata::download-uri:")?;
        url_host(value.trim())
    })
}

pub fn url_host(value: &str) -> Option<String> {
    let value = value.strip_prefix("blob:").unwrap_or(value);
    let parsed = Url::parse(value).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") { return None; }
    Some(parsed.host_str()?.trim_end_matches('.').to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gio_metadata() {
        assert_eq!(gio_origin_host("attributes:\n  metadata::download-uri: blob:https://chatgpt.com/id\n").as_deref(), Some("chatgpt.com"));
        assert_eq!(gio_origin_host("uri: https://example.com"), None);
        assert_eq!(gio_origin_host("  metadata::download-uri: file:///tmp/a"), None);
    }
    #[test]
    fn urls() {
        assert_eq!(url_host("blob:https://chatgpt.com/id").as_deref(), Some("chatgpt.com"));
        assert_eq!(url_host("https://chatgpt.com@evil.example/a").as_deref(), Some("evil.example"));
        assert_eq!(url_host("file:///tmp/foo"), None);
    }
}
