//! What the address bar does with what you type: open it as a web address, or search for it.

/// Search engines offered in Settings: id, name, address with {q} where the words go.
pub const SEARCH_ENGINES: &[(&str, &str, &str)] = &[
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q={q}"),
    ("startpage", "Startpage", "https://www.startpage.com/do/search?q={q}"),
    ("mojeek", "Mojeek", "https://www.mojeek.com/search?q={q}"),
    ("brave", "Brave Search", "https://search.brave.com/search?q={q}"),
];
pub const DEFAULT_ENGINE: &str = "duckduckgo";

pub fn engine_template(id: &str) -> &'static str {
    SEARCH_ENGINES.iter().find(|e| e.0 == id).unwrap_or(&SEARCH_ENGINES[0]).2
}

/// Only http and https pages are opened in tabs (plus about:blank).
pub fn is_web_url(url: &str) -> bool {
    let l = url.trim().to_ascii_lowercase();
    (l.starts_with("http://") && l.len() > 7) || (l.starts_with("https://") && l.len() > 8) || l == "about:blank"
}

/// Turn what was typed into the page to open. None for empty input.
pub fn resolve(input: &str, engine: &str) -> Option<String> {
    let t = input.trim();
    if t.is_empty() {
        return None;
    }
    if is_web_url(t) {
        return Some(t.to_string());
    }
    if !t.contains(char::is_whitespace) && !t.contains("://") {
        if let Some(scheme) = looks_like_address(t) {
            return Some(format!("{scheme}://{t}"));
        }
    }
    Some(engine_template(engine).replace("{q}", &encode_query(t)))
}

/// "example.com/path", "localhost:8080", "192.168.1.1" are addresses; "hello", "what is rust" are not.
fn looks_like_address(t: &str) -> Option<&'static str> {
    let authority = t.split(['/', '?', '#']).next().unwrap_or("");
    let host = match authority.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => h,
        Some(_) => return None,
        None => authority,
    };
    let host_l = host.to_ascii_lowercase();
    if host_l == "localhost" || host_l.ends_with(".localhost") {
        return Some("http");
    }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u16>().map_or(false, |n| n <= 255)) {
        return Some("http");
    }
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    let tld = parts[parts.len() - 1];
    let label_ok = |p: &&str| p.chars().all(|c| c.is_alphanumeric() || c == '-') && !p.starts_with('-') && !p.ends_with('-');
    if tld.len() >= 2 && tld.chars().all(|c| c.is_alphabetic()) && parts.iter().all(label_ok) {
        return Some("https");
    }
    None
}

/// Percent-encode search words (spaces become +).
pub fn encode_query(q: &str) -> String {
    let mut out = String::with_capacity(q.len() * 3);
    for b in q.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_open_directly() {
        assert_eq!(resolve("https://overseer.ae", "duckduckgo").unwrap(), "https://overseer.ae");
        assert_eq!(resolve("  http://example.com/a?b ", "duckduckgo").unwrap(), "http://example.com/a?b");
        assert_eq!(resolve("github.com/Napistu69", "duckduckgo").unwrap(), "https://github.com/Napistu69");
        assert_eq!(resolve("overseer.ae", "duckduckgo").unwrap(), "https://overseer.ae");
        assert_eq!(resolve("localhost:8080/x", "duckduckgo").unwrap(), "http://localhost:8080/x");
        assert_eq!(resolve("192.168.1.1", "duckduckgo").unwrap(), "http://192.168.1.1");
        assert_eq!(resolve("about:blank", "duckduckgo").unwrap(), "about:blank");
    }

    #[test]
    fn words_are_searched() {
        assert_eq!(resolve("hello", "duckduckgo").unwrap(), "https://duckduckgo.com/?q=hello");
        assert_eq!(resolve("what is c++?", "mojeek").unwrap(), "https://www.mojeek.com/search?q=what+is+c%2B%2B%3F");
        assert_eq!(resolve("node.js tutorial", "startpage").unwrap(), "https://www.startpage.com/do/search?q=node.js+tutorial");
        assert_eq!(resolve("1.5", "brave").unwrap(), "https://search.brave.com/search?q=1.5");
        assert_eq!(resolve("ॐ", "unknown-engine").unwrap(), "https://duckduckgo.com/?q=%E0%A5%90");
    }

    #[test]
    fn unsafe_schemes_become_searches_not_pages() {
        for t in ["javascript:alert(1)", "file:///C:/Windows/win.ini", "data:text/html,hi", "ftp://x.org"] {
            let r = resolve(t, "duckduckgo").unwrap();
            assert!(r.starts_with("https://duckduckgo.com/?q="), "{t} -> {r}");
        }
        assert!(resolve("   ", "duckduckgo").is_none());
    }

    #[test]
    fn web_url_check() {
        assert!(is_web_url("https://a.b"));
        assert!(!is_web_url("https://"));
        assert!(!is_web_url("file:///etc/passwd"));
        assert!(!is_web_url("tauri://localhost"));
    }
}
