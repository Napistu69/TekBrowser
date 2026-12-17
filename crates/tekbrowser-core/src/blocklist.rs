//! The tracker list. It is TekBrowser's own list (blocklist/tekbrowser-trackers.txt, MIT, written for
//! TekBrowser), because the big public lists use licences TekBrowser cannot ship (GPL, CC BY-SA, CC BY-NC-SA).
//!
//! A listed name blocks that host and every host under it: "doubleclick.net" also blocks
//! "stats.g.doubleclick.net", but never "notdoubleclick.net".

use std::collections::HashSet;

/// The list compiled into the app.
pub const BUILTIN_LIST: &str = include_str!("../../../blocklist/tekbrowser-trackers.txt");

#[derive(Debug, Clone)]
pub struct Blocklist {
    hosts: HashSet<String>,
}

impl Blocklist {
    /// Parse a list: one host per line, "#" starts a comment, blank lines are skipped.
    pub fn parse(text: &str) -> Self {
        let hosts = text
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim())
            .filter(|l| !l.is_empty())
            .map(normalize_host)
            .filter(|h| !h.is_empty())
            .collect();
        Blocklist { hosts }
    }

    pub fn builtin() -> Self {
        Self::parse(BUILTIN_LIST)
    }

    pub fn len(&self) -> usize {
        self.hosts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty()
    }

    /// True when the host, or any parent of it, is on the list.
    pub fn is_blocked(&self, host: &str) -> bool {
        let h = normalize_host(host);
        if h.is_empty() {
            return false;
        }
        let mut rest = h.as_str();
        loop {
            if self.hosts.contains(rest) {
                return true;
            }
            match rest.find('.') {
                Some(i) => rest = &rest[i + 1..],
                None => return false,
            }
        }
    }
}

/// Lower case, no trailing dot, no IPv6 brackets, no port.
pub fn normalize_host(host: &str) -> String {
    let h = host.trim();
    let h = if let Some(inner) = h.strip_prefix('[') {
        inner.split(']').next().unwrap_or("")
    } else {
        h.split(':').next().unwrap_or("")
    };
    h.trim_end_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_list_blocks_well_known_trackers() {
        let b = Blocklist::builtin();
        assert!(b.len() >= 100, "list has {} hosts", b.len());
        for t in ["www.google-analytics.com", "google-analytics.com", "www.googletagmanager.com", "stats.g.doubleclick.net",
                  "connect.facebook.net", "bat.bing.com", "static.hotjar.com", "mc.yandex.ru", "cdn.segment.com", "sb.scorecardresearch.com"] {
            assert!(b.is_blocked(t), "{t} should be blocked");
        }
    }

    #[test]
    fn ordinary_sites_are_not_blocked() {
        let b = Blocklist::builtin();
        for ok in ["google.com", "www.google.com", "facebook.com", "www.facebook.com", "github.com", "overseer.ae", "duckduckgo.com",
                   "fonts.googleapis.com", "www.gstatic.com", "wikipedia.org", "notdoubleclick.net", "localhost", "127.0.0.1"] {
            assert!(!b.is_blocked(ok), "{ok} should not be blocked");
        }
    }

    #[test]
    fn matching_ignores_case_port_and_trailing_dot() {
        let b = Blocklist::parse("# comment\n\nTracker.Example  # trailing comment\n");
        assert_eq!(b.len(), 1);
        assert!(b.is_blocked("TRACKER.example.:443"));
        assert!(b.is_blocked("a.b.tracker.example"));
        assert!(!b.is_blocked("example"));
        assert!(!b.is_blocked("xtracker.example"));
        assert!(!b.is_blocked(""));
    }

    #[test]
    fn list_lines_are_plain_hostnames() {
        for l in BUILTIN_LIST.lines().map(|l| l.split('#').next().unwrap().trim()).filter(|l| !l.is_empty()) {
            assert!(l.contains('.'), "{l}");
            assert!(l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-'), "{l}");
        }
    }
}
