use std::net::Ipv4Addr;
use url::Url;

pub const NEW_TAB_URL: &str = "ferrum://newtab";
pub const SETTINGS_URL: &str = "ferrum://settings";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchEngine {
    #[default]
    Google,
    DuckDuckGo,
}

impl SearchEngine {
    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::DuckDuckGo => "DuckDuckGo",
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::Google => "G",
            Self::DuckDuckGo => "DDG",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Google => Self::DuckDuckGo,
            Self::DuckDuckGo => Self::Google,
        }
    }

    pub fn search_url(self, query: &str) -> String {
        let base = match self {
            Self::Google => "https://www.google.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
        };
        let mut parsed = Url::parse(base).expect("valid static search engine base URL");
        parsed.query_pairs_mut().append_pair("q", query);
        parsed.into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmniboxTarget {
    NativeNewTab,
    NativeSettings,
    Url(String),
}

/// Resolves user input from the address bar or New Tab search box into either
/// an internal native Ferrum page or a fully qualified URL.
pub fn resolve_input(raw: &str, engine: SearchEngine) -> OmniboxTarget {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case(NEW_TAB_URL)
        || trimmed.eq_ignore_ascii_case("about:newtab")
        || trimmed.eq_ignore_ascii_case("about:blank")
    {
        return OmniboxTarget::NativeNewTab;
    }
    if trimmed.eq_ignore_ascii_case(SETTINGS_URL) {
        return OmniboxTarget::NativeSettings;
    }

    // 1. Explicit URL scheme (https://, http://, file://, etc.)
    if has_supported_scheme(trimmed)
        && let Ok(parsed) = Url::parse(trimmed)
    {
        return OmniboxTarget::Url(parsed.into());
    }

    // 2. Hostname / localhost / IPv4 without scheme (no whitespace allowed)
    if !trimmed.chars().any(char::is_whitespace) {
        if looks_like_local_host(trimmed) {
            let candidate = format!("http://{trimmed}");
            if let Ok(parsed) = Url::parse(&candidate) {
                return OmniboxTarget::Url(parsed.into());
            }
        } else if looks_like_domain(trimmed) {
            let candidate = format!("https://{trimmed}");
            if let Ok(parsed) = Url::parse(&candidate) {
                return OmniboxTarget::Url(parsed.into());
            }
        }
    }

    // 3. Fallback: web search query
    OmniboxTarget::Url(engine.search_url(trimmed))
}

fn has_supported_scheme(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();
    lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("file://")
        || lower.starts_with("data:")
}

fn extract_authority(input: &str) -> &str {
    let end = input.find(['/', '?', '#']).unwrap_or(input.len());
    &input[..end]
}

fn strip_port(authority: &str) -> &str {
    match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => authority,
    }
}

fn looks_like_local_host(input: &str) -> bool {
    let authority = extract_authority(input);
    let host = strip_port(authority);
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.parse::<Ipv4Addr>().is_ok()
}

fn looks_like_domain(input: &str) -> bool {
    let authority = extract_authority(input);
    let host = strip_port(authority);

    if !host.contains('.') || host.starts_with('.') || host.ends_with('.') || host.contains("..") {
        return false;
    }

    let Some(tld) = host.rsplit('.').next() else {
        return false;
    };

    tld.len() >= 2
        && tld.chars().all(|c| c.is_ascii_alphabetic())
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

pub fn display_host(url: &str) -> String {
    if url.is_empty() || url == NEW_TAB_URL {
        return "Nova Aba".to_string();
    }
    if url == SETTINGS_URL {
        return "Configurações".to_string();
    }
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.strip_prefix("www.").unwrap_or(h).to_string()))
        .unwrap_or_else(|| url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_new_tab_variants() {
        assert_eq!(
            resolve_input("", SearchEngine::Google),
            OmniboxTarget::NativeNewTab
        );
        assert_eq!(
            resolve_input("  ferrum://newtab  ", SearchEngine::Google),
            OmniboxTarget::NativeNewTab
        );
        assert_eq!(
            resolve_input("about:blank", SearchEngine::DuckDuckGo),
            OmniboxTarget::NativeNewTab
        );
        assert_eq!(
            resolve_input("ferrum://settings", SearchEngine::Google),
            OmniboxTarget::NativeSettings
        );
    }

    #[test]
    fn resolves_explicit_urls() {
        assert_eq!(
            resolve_input("https://www.rust-lang.org/", SearchEngine::Google),
            OmniboxTarget::Url("https://www.rust-lang.org/".into())
        );
        assert_eq!(
            resolve_input("http://example.com/path?x=1", SearchEngine::DuckDuckGo),
            OmniboxTarget::Url("http://example.com/path?x=1".into())
        );
    }

    #[test]
    fn resolves_bare_domains_and_localhost() {
        assert_eq!(
            resolve_input("github.com/rust-lang/rust", SearchEngine::Google),
            OmniboxTarget::Url("https://github.com/rust-lang/rust".into())
        );
        assert_eq!(
            resolve_input("localhost:3000/dashboard", SearchEngine::Google),
            OmniboxTarget::Url("http://localhost:3000/dashboard".into())
        );
        assert_eq!(
            resolve_input("127.0.0.1:8080", SearchEngine::Google),
            OmniboxTarget::Url("http://127.0.0.1:8080/".into())
        );
    }

    #[test]
    fn resolves_search_queries() {
        assert_eq!(
            resolve_input("rust wgpu tutorial", SearchEngine::Google),
            OmniboxTarget::Url("https://www.google.com/search?q=rust+wgpu+tutorial".into())
        );
        assert_eq!(
            resolve_input("ferrum browser", SearchEngine::DuckDuckGo),
            OmniboxTarget::Url("https://duckduckgo.com/?q=ferrum+browser".into())
        );
        assert_eq!(
            resolve_input("v1.2", SearchEngine::Google),
            OmniboxTarget::Url("https://www.google.com/search?q=v1.2".into())
        );
    }

    #[test]
    fn extracts_display_host_cleanly() {
        assert_eq!(display_host("https://www.github.com/rust-lang"), "github.com");
        assert_eq!(display_host(NEW_TAB_URL), "Nova Aba");
    }
}
