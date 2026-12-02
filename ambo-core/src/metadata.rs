use std::{io, path::Path};
use url::Url;

/// Browser-provided metadata is a routing hint, not an authentication signal.
pub fn origin_host(path: &Path) -> io::Result<Option<String>> {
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
    fn urls() {
        assert_eq!(url_host("blob:https://chatgpt.com/id").as_deref(), Some("chatgpt.com"));
        assert_eq!(url_host("https://chatgpt.com@evil.example/a").as_deref(), Some("evil.example"));
        assert_eq!(url_host("file:///tmp/foo"), None);
    }
}
