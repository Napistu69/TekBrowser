//! Settings, bookmarks and history, saved as small JSON files in TekBrowser's data folder on this PC.
//! Nothing here is ever sent anywhere: there is no account and no sync.

use crate::address::{is_web_url, SEARCH_ENGINES};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE: &str = "settings.json";
pub const BOOKMARKS_FILE: &str = "bookmarks.json";
pub const HISTORY_FILE: &str = "history.json";
pub const HISTORY_LIMIT: usize = 5000;
pub const FONTS: &[&str] = &["Segoe UI", "Inter", "Calibri", "Verdana", "Atkinson Hyperlegible", "System"];
pub const MIN_FONT: u32 = 11;
pub const MAX_FONT: u32 = 24;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomColors {
    pub text: Option<String>,
    pub accent: Option<String>,
    pub background: Option<String>,
    pub button: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// "ember" (default), "jungle" or "custom".
    pub theme: String,
    pub custom: CustomColors,
    pub font_family: String,
    pub font_size: u32,
    pub search_engine: String,
    pub block_trackers: bool,
    /// Empty means TekBrowser's own start page.
    pub home_page: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "ember".into(),
            custom: CustomColors::default(),
            font_family: "Segoe UI".into(),
            font_size: 14,
            search_engine: crate::address::DEFAULT_ENGINE.into(),
            block_trackers: true,
            home_page: String::new(),
        }
    }
}

fn hex_or_none(v: &Option<String>) -> Option<String> {
    v.as_ref().filter(|s| s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())).map(|s| s.to_ascii_lowercase())
}

impl Settings {
    /// Fix anything out of range, so a hand-edited or old file can never break the app.
    pub fn normalized(mut self) -> Self {
        let t = self.theme.trim().to_ascii_lowercase();
        self.theme = match t.as_str() {
            "jungle" | "custom" => t,
            _ => "ember".into(),
        };
        self.custom = CustomColors {
            text: hex_or_none(&self.custom.text),
            accent: hex_or_none(&self.custom.accent),
            background: hex_or_none(&self.custom.background),
            button: hex_or_none(&self.custom.button),
        };
        if !FONTS.contains(&self.font_family.as_str()) {
            self.font_family = "Segoe UI".into();
        }
        self.font_size = self.font_size.clamp(MIN_FONT, MAX_FONT);
        if !SEARCH_ENGINES.iter().any(|e| e.0 == self.search_engine) {
            self.search_engine = crate::address::DEFAULT_ENGINE.into();
        }
        self.home_page = self.home_page.trim().to_string();
        if !self.home_page.is_empty() && !is_web_url(&self.home_page) {
            self.home_page = String::new();
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    /// Seconds since 1970.
    pub added: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub visited: u64,
}

/// Add or rename a bookmark. Returns true if it was new.
pub fn add_bookmark(list: &mut Vec<Bookmark>, url: &str, title: &str, now: u64) -> bool {
    if let Some(b) = list.iter_mut().find(|b| b.url == url) {
        if !title.is_empty() {
            b.title = title.to_string();
        }
        return false;
    }
    list.push(Bookmark { url: url.into(), title: title.into(), added: now });
    true
}

pub fn remove_bookmark(list: &mut Vec<Bookmark>, url: &str) -> bool {
    let n = list.len();
    list.retain(|b| b.url != url);
    n != list.len()
}

/// Newest first. A reload of the same page updates the top entry instead of adding a copy.
pub fn record_visit(history: &mut Vec<Visit>, url: &str, title: &str, now: u64) {
    if !is_web_url(url) || url == "about:blank" {
        return;
    }
    if let Some(top) = history.first_mut() {
        if top.url == url {
            top.visited = now;
            if !title.is_empty() {
                top.title = title.to_string();
            }
            return;
        }
    }
    history.insert(0, Visit { url: url.into(), title: title.into(), visited: now });
    history.truncate(HISTORY_LIMIT);
}

/// Pages often set their title after loading; put it on the newest visit of that page.
pub fn set_visit_title(history: &mut [Visit], url: &str, title: &str) {
    if title.is_empty() {
        return;
    }
    if let Some(v) = history.iter_mut().find(|v| v.url == url) {
        v.title = title.to_string();
    }
}

/// Where TekBrowser keeps its files.
#[derive(Debug, Clone)]
pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> std::io::Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir)?;
        Ok(Store { dir })
    }

    /// A missing or damaged file gives the default (and is left in place, never deleted).
    pub fn load<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        std::fs::read(self.dir.join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Write to a temporary file first, then swap it in, so a crash never leaves half a file.
    pub fn save<T: Serialize>(&self, name: &str, value: &T) -> std::io::Result<()> {
        let tmp = self.dir.join(format!("{name}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
        std::fs::rename(&tmp, self.dir.join(name))
    }

    pub fn settings(&self) -> Settings {
        self.load::<Settings>(SETTINGS_FILE).normalized()
    }
}

/// A safe Windows file name for a download.
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"];
    if cleaned.is_empty() {
        return "download".into();
    }
    if reserved.contains(&stem.as_str()) {
        return format!("_{cleaned}");
    }
    cleaned.chars().take(180).collect()
}

/// "file.zip", then "file (1).zip", "file (2).zip"... so a download never replaces an existing file.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let name = sanitize_file_name(name);
    let first = dir.join(&name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name.as_str(), ""),
    };
    (1..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_defaults_and_repair() {
        let d = Settings::default();
        assert_eq!(d.theme, "ember");
        assert!(d.block_trackers, "tracker blocking is on by default");
        assert_eq!(d.search_engine, "duckduckgo");
        let bad: Settings = serde_json::from_str(r##"{"theme":"TekTribe Ember","fontSize":99,"searchEngine":"google","homePage":"file:///C:/x","custom":{"text":"#FFF","accent":"#55FF00"}}"##).unwrap();
        let n = bad.normalized();
        assert_eq!(n.theme, "ember");
        assert_eq!(n.font_size, MAX_FONT);
        assert_eq!(n.search_engine, "duckduckgo");
        assert_eq!(n.home_page, "");
        assert_eq!(n.custom.text, None);
        assert_eq!(n.custom.accent.as_deref(), Some("#55ff00"));
        assert!(n.block_trackers, "missing field keeps blocking on");
    }

    #[test]
    fn files_round_trip_and_survive_damage() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(dir.path().join("data")).unwrap();
        let mut set = Settings::default();
        set.theme = "jungle".into();
        set.block_trackers = false;
        s.save(SETTINGS_FILE, &set).unwrap();
        assert_eq!(s.settings(), set);
        std::fs::write(s.dir.join(BOOKMARKS_FILE), b"{not json").unwrap();
        let b: Vec<Bookmark> = s.load(BOOKMARKS_FILE);
        assert!(b.is_empty());
        assert!(s.dir.join(BOOKMARKS_FILE).exists(), "a damaged file is never deleted");
        assert!(!s.dir.join("settings.json.tmp").exists());
    }

    #[test]
    fn bookmarks_add_rename_remove() {
        let mut b = Vec::new();
        assert!(add_bookmark(&mut b, "https://overseer.ae", "Overseer", 1));
        assert!(!add_bookmark(&mut b, "https://overseer.ae", "Overseer.ae", 2));
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].title, "Overseer.ae");
        assert!(remove_bookmark(&mut b, "https://overseer.ae"));
        assert!(!remove_bookmark(&mut b, "https://overseer.ae"));
    }

    #[test]
    fn history_is_newest_first_capped_and_skips_non_web() {
        let mut h = Vec::new();
        record_visit(&mut h, "https://a.example", "", 1);
        record_visit(&mut h, "https://a.example", "A", 2);
        record_visit(&mut h, "https://b.example", "B", 3);
        record_visit(&mut h, "about:blank", "", 4);
        record_visit(&mut h, "tauri://localhost/index.html", "", 5);
        assert_eq!(h.iter().map(|v| v.url.as_str()).collect::<Vec<_>>(), ["https://b.example", "https://a.example"]);
        assert_eq!(h[1].title, "A");
        set_visit_title(&mut h, "https://b.example", "Bee");
        assert_eq!(h[0].title, "Bee");
        for i in 0..HISTORY_LIMIT + 10 {
            record_visit(&mut h, &format!("https://x{i}.example"), "", i as u64);
        }
        assert_eq!(h.len(), HISTORY_LIMIT);
    }

    #[test]
    fn downloads_never_overwrite_and_names_are_safe() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(sanitize_file_name("a<b>:c?.zip"), "a_b__c_.zip");
        assert_eq!(sanitize_file_name("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_file_name("..."), "download");
        let p1 = unique_path(dir.path(), "report.pdf");
        assert_eq!(p1.file_name().unwrap(), "report.pdf");
        std::fs::write(&p1, b"x").unwrap();
        let p2 = unique_path(dir.path(), "report.pdf");
        assert_eq!(p2.file_name().unwrap(), "report (1).pdf");
    }
}
