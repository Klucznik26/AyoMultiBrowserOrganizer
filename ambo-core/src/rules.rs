use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Conflict { Skip, Rename }

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub enabled: bool,
    pub domain: String,
    pub extensions: Vec<String>,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub conflict: Conflict,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub stable_seconds: Option<u64>,
    #[serde(default)]
    pub interval_seconds: Option<u64>,
    #[serde(default)]
    pub min_age_seconds: Option<u64>,
}

impl Rule {
    pub fn extension_matches(&self, path: &Path) -> bool {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        self.enabled && self.extensions.iter().any(|e| e == "*" || (!ext.is_empty() && e.trim_start_matches('.').eq_ignore_ascii_case(ext)))
    }
    pub fn matches(&self, path: &Path, host: Option<&str>) -> bool {
        if !self.enabled || path.parent() != Some(self.source.as_path()) { return false; }
        let domain = self.domain.trim().trim_end_matches('.').to_ascii_lowercase();
        let domain_ok = if domain == "*" { true } else {
            !domain.is_empty() && host.is_some_and(|h| h == domain || h.strip_suffix(&domain).is_some_and(|prefix| prefix.ends_with('.')))
        };
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        domain_ok && self.extensions.iter().any(|e| e == "*" || (!ext.is_empty() && e.trim_start_matches('.').eq_ignore_ascii_case(ext)))
    }
}

pub fn first_match<'a>(rules: &'a [Rule], path: &Path, host: Option<&str>) -> Option<&'a Rule> {
    rules.iter().find(|r| r.matches(path, host))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domain_boundary_and_extension() {
        let r = Rule { enabled: true, domain: "chatgpt.com".into(), extensions: vec!["png".into()], source: "/tmp".into(), destination: "/other".into(), conflict: Conflict::Skip };
        let p = Path::new("/tmp/a.PNG");
        assert!(r.matches(p, Some("chatgpt.com")));
        assert!(r.matches(p, Some("sub.chatgpt.com")));
        assert!(!r.matches(p, Some("fakechatgpt.com")));
        assert!(!r.matches(p, Some("chatgpt.com.evil")));
        assert!(!r.matches(p, None));
    }
}
