//! TekBrowser's window: a glass browser frame (the "ui" view, our own HTML) with one page view per tab
//! laid under it. Everything the frame does goes through the checked commands below; web pages in
//! tabs cannot call any of them.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Url, Webview, WebviewBuilder, WebviewUrl, Window, WindowEvent};
use tekbrowser_core::address::{self, SEARCH_ENGINES};
use tekbrowser_core::blocklist::Blocklist;
use tekbrowser_core::proxy::{self, Proxy};
use tekbrowser_core::store::{self, Bookmark, Settings, Store, Visit, BOOKMARKS_FILE, HISTORY_FILE, SETTINGS_FILE};

#[cfg(test)]
mod tests;

pub const UI: &str = "ui";
const MAIN: &str = "main";

struct Tab {
    id: u32,
    url: String,
    title: String,
    loading: bool,
    /// False while the tab shows TekBrowser's start page (no page view exists yet).
    live: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TabView {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub start_page: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TabsView {
    pub tabs: Vec<TabView>,
    pub active: Option<u32>,
    pub blocked: u64,
    pub blocking: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DownloadView {
    pub id: u32,
    pub url: String,
    pub path: String,
    pub name: String,
    /// "running", "done" or "failed"
    pub state: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EngineView {
    pub id: String,
    pub label: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub github: String,
    pub overseer: String,
    pub data_dir: String,
    pub downloads_dir: String,
    pub portable: bool,
    pub tracker_count: usize,
    pub search_engines: Vec<EngineView>,
}

#[derive(Default)]
struct Tabs {
    list: Vec<Tab>,
    active: Option<u32>,
    next: u32,
}

struct Layout {
    top: f64,
    overlay: bool,
}

pub struct AppState {
    store: Store,
    portable: bool,
    webview_dir: PathBuf,
    downloads_dir: PathBuf,
    tracker_count: usize,
    proxy: Proxy,
    settings: Mutex<Settings>,
    bookmarks: Mutex<Vec<Bookmark>>,
    history: Mutex<Vec<Visit>>,
    tabs: Mutex<Tabs>,
    downloads: Mutex<Vec<DownloadView>>,
    layout: Mutex<Layout>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn tab_label(id: u32) -> String {
    format!("tab-{id}")
}

pub fn tab_id(label: &str) -> Option<u32> {
    label.strip_prefix("tab-")?.parse().ok()
}

/// Only the browser frame may call TekBrowser's commands.
pub fn guard_label(label: &str) -> Result<(), String> {
    if label == UI {
        Ok(())
    } else {
        Err("Not allowed: only the TekBrowser frame can do this.".into())
    }
}

fn guard(w: &Webview) -> Result<(), String> {
    guard_label(w.label())
}

/// Which addresses a tab may go to. Anything else (file:, other programs' links) is refused.
pub fn allowed_navigation(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https" | "blob" | "data") || url.as_str() == "about:blank"
}

/// The command-line switches given to the WebView2 page engine on Windows. These replace Tauri's
/// defaults, so its three privacy switches are kept and more are added:
/// SmartScreen off (it would send every address to Microsoft), no hyperlink-auditing pings, no
/// reliability reports, no background networking or component updates, and every request goes
/// through TekBrowser's blocking proxy (which also refuses Microsoft's background addresses).
pub fn browser_args(proxy_url: &str) -> String {
    format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --no-pings --disable-domain-reliability --disable-background-networking --disable-component-update --proxy-server={proxy_url}")
}

fn base_builder(st: &AppState, label: &str, url: WebviewUrl) -> WebviewBuilder<tauri::Wry> {
    let proxy_url: Url = st.proxy.url().parse().expect("proxy url");
    WebviewBuilder::new(label, url)
        .data_directory(st.webview_dir.clone())
        .additional_browser_args(&browser_args(&st.proxy.url()))
        .proxy_url(proxy_url)
}

// ---------- views and events ----------

fn tabs_view(app: &AppHandle) -> TabsView {
    let st = app.state::<AppState>();
    let tabs = st.tabs.lock().unwrap();
    TabsView {
        tabs: tabs.list.iter().map(|t| TabView { id: t.id, url: t.url.clone(), title: t.title.clone(), loading: t.loading, start_page: !t.live }).collect(),
        active: tabs.active,
        blocked: st.proxy.blocked_count(),
        blocking: st.proxy.blocking(),
    }
}

fn emit_tabs(app: &AppHandle) {
    let _ = app.emit_to(UI, "tabs", tabs_view(app));
}

fn emit_downloads(app: &AppHandle) {
    let list = app.state::<AppState>().downloads.lock().unwrap().clone();
    let _ = app.emit_to(UI, "downloads", list);
}

fn window(app: &AppHandle) -> Result<Window, String> {
    app.get_window(MAIN).ok_or_else(|| "window missing".to_string())
}

/// The area under the browser frame where pages show, in logical (DPI-independent) pixels.
fn content_rect(app: &AppHandle) -> Result<(LogicalPosition<f64>, LogicalSize<f64>), String> {
    let w = window(app)?;
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let size = w.inner_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    let top = app.state::<AppState>().layout.lock().unwrap().top;
    Ok((LogicalPosition::new(0.0, top), LogicalSize::new(size.width.max(1.0), (size.height - top).max(1.0))))
}

/// Show the active tab's page view in the content area and hide the rest.
fn relayout(app: &AppHandle) {
    let st = app.state::<AppState>();
    let (active, live): (Option<u32>, Vec<u32>) = {
        let t = st.tabs.lock().unwrap();
        (t.active, t.list.iter().filter(|x| x.live).map(|x| x.id).collect())
    };
    let overlay = st.layout.lock().unwrap().overlay;
    let Ok((pos, size)) = content_rect(app) else { return };
    for id in live {
        let Some(wv) = app.get_webview(&tab_label(id)) else { continue };
        if Some(id) == active && !overlay {
            let _ = wv.set_position(pos);
            let _ = wv.set_size(size);
            let _ = wv.show();
        } else {
            let _ = wv.hide();
        }
    }
}

fn update_tab(app: &AppHandle, id: u32, f: impl FnOnce(&mut Tab)) {
    {
        let st = app.state::<AppState>();
        let mut t = st.tabs.lock().unwrap();
        if let Some(tab) = t.list.iter_mut().find(|x| x.id == id) {
            f(tab);
        }
    }
    emit_tabs(app);
}

fn save_history(st: &AppState) {
    let h = st.history.lock().unwrap();
    let _ = st.store.save(HISTORY_FILE, &*h);
}

// ---------- tabs ----------

fn create_page_view(app: &AppHandle, id: u32, url: Url) -> Result<(), String> {
    let st = app.state::<AppState>();
    let (pos, size) = content_rect(app)?;
    let label = tab_label(id);
    let app_load = app.clone();
    let app_title = app.clone();
    let app_new = app.clone();
    let app_dl = app.clone();
    let builder = base_builder(&st, &label, WebviewUrl::External(url))
        .on_navigation(allowed_navigation)
        .on_page_load(move |wv, payload| {
            let Some(id) = tab_id(wv.label()) else { return };
            let url = payload.url().to_string();
            match payload.event() {
                PageLoadEvent::Started => update_tab(&app_load, id, |t| {
                    t.url = url;
                    t.loading = true;
                }),
                PageLoadEvent::Finished => {
                    let title = {
                        let st = app_load.state::<AppState>();
                        let t = st.tabs.lock().unwrap();
                        t.list.iter().find(|x| x.id == id).map(|x| x.title.clone()).unwrap_or_default()
                    };
                    {
                        let st = app_load.state::<AppState>();
                        store::record_visit(&mut st.history.lock().unwrap(), &url, &title, now());
                        save_history(&st);
                    }
                    update_tab(&app_load, id, |t| {
                        t.url = url;
                        t.loading = false;
                    });
                }
            }
        })
        .on_document_title_changed(move |wv, title| {
            let Some(id) = tab_id(wv.label()) else { return };
            let url = wv.url().map(|u| u.to_string()).unwrap_or_default();
            {
                let st = app_title.state::<AppState>();
                store::set_visit_title(&mut st.history.lock().unwrap(), &url, &title);
                save_history(&st);
            }
            update_tab(&app_title, id, |t| t.title = title);
        })
        .on_new_window(move |url, _features| {
            // Links that want a new window open as a new TekBrowser tab instead.
            if allowed_navigation(&url) {
                let app = app_new.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = open_tab(&app, Some(url.to_string()));
                });
            }
            NewWindowResponse::Deny
        })
        .on_download(move |_wv, event| {
            let st = app_dl.state::<AppState>();
            match event {
                DownloadEvent::Requested { url, destination } => {
                    let suggested = destination.file_name().map(|n| n.to_string_lossy().into_owned())
                        .or_else(|| url.path_segments().and_then(|mut s| s.next_back().map(str::to_string)))
                        .unwrap_or_default();
                    let _ = std::fs::create_dir_all(&st.downloads_dir);
                    let path = store::unique_path(&st.downloads_dir, &suggested);
                    *destination = path.clone();
                    let mut d = st.downloads.lock().unwrap();
                    let id = d.len() as u32 + 1;
                    d.insert(0, DownloadView { id, url: url.to_string(), name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), path: path.to_string_lossy().into_owned(), state: "running".into() });
                }
                DownloadEvent::Finished { url, path, success } => {
                    let mut d = st.downloads.lock().unwrap();
                    let url = url.to_string();
                    if let Some(item) = d.iter_mut().find(|x| x.url == url && x.state == "running") {
                        item.state = if success { "done" } else { "failed" }.into();
                        if let Some(p) = path {
                            item.path = p.to_string_lossy().into_owned();
                        }
                    }
                }
                _ => {}
            }
            emit_downloads(&app_dl);
            true
        });
    window(app)?.add_child(builder, pos, size).map_err(|e| e.to_string())?;
    Ok(())
}

/// Open a new tab. With an address (or words to search) it loads it; without, it shows the start page.
pub fn open_tab(app: &AppHandle, input: Option<String>) -> Result<TabsView, String> {
    let st = app.state::<AppState>();
    let engine = st.settings.lock().unwrap().search_engine.clone();
    let target = input.as_deref().and_then(|i| address::resolve(i, &engine));
    let id = {
        let mut t = st.tabs.lock().unwrap();
        t.next += 1;
        let id = t.next;
        t.list.push(Tab { id, url: target.clone().unwrap_or_default(), title: String::new(), loading: target.is_some(), live: false });
        t.active = Some(id);
        id
    };
    if let Some(u) = target {
        go(app, id, &u)?;
    }
    relayout(app);
    emit_tabs(app);
    Ok(tabs_view(app))
}

/// Load an address in a tab, making its page view the first time.
fn go(app: &AppHandle, id: u32, url: &str) -> Result<(), String> {
    let parsed: Url = url.parse().map_err(|_| format!("Not a web address: {url}"))?;
    if !allowed_navigation(&parsed) {
        return Err("TekBrowser only opens web pages (http and https).".into());
    }
    let live = {
        let st = app.state::<AppState>();
        let t = st.tabs.lock().unwrap();
        t.list.iter().find(|x| x.id == id).map(|x| x.live).ok_or("No such tab")?
    };
    if live {
        app.get_webview(&tab_label(id)).ok_or("page view missing")?.navigate(parsed).map_err(|e| e.to_string())?;
    } else {
        create_page_view(app, id, parsed)?;
    }
    update_tab(app, id, |t| {
        t.live = true;
        t.url = url.to_string();
        t.loading = true;
    });
    relayout(app);
    Ok(())
}

fn page(app: &AppHandle, id: u32) -> Result<Webview, String> {
    app.get_webview(&tab_label(id)).ok_or_else(|| "This tab has no page yet.".to_string())
}

// ---------- commands ----------

#[tauri::command]
async fn app_info(webview: Webview, state: tauri::State<'_, AppState>) -> Result<AppInfo, String> {
    guard(&webview)?;
    Ok(AppInfo {
        name: tekbrowser_core::NAME.into(),
        version: tekbrowser_core::VERSION.into(),
        github: tekbrowser_core::GITHUB.into(),
        overseer: tekbrowser_core::OVERSEER.into(),
        data_dir: state.store.dir.to_string_lossy().into_owned(),
        downloads_dir: state.downloads_dir.to_string_lossy().into_owned(),
        portable: state.portable,
        tracker_count: state.tracker_count,
        search_engines: SEARCH_ENGINES.iter().map(|e| EngineView { id: e.0.into(), label: e.1.into() }).collect(),
    })
}

#[tauri::command]
async fn get_settings(webview: Webview, state: tauri::State<'_, AppState>) -> Result<Settings, String> {
    guard(&webview)?;
    Ok(state.settings.lock().unwrap().clone())
}

#[tauri::command]
async fn save_settings(webview: Webview, app: AppHandle, state: tauri::State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    guard(&webview)?;
    let s = settings.normalized();
    state.store.save(SETTINGS_FILE, &s).map_err(|e| e.to_string())?;
    state.proxy.set_blocking(s.block_trackers);
    *state.settings.lock().unwrap() = s.clone();
    emit_tabs(&app);
    Ok(s)
}

#[tauri::command]
async fn get_tabs(webview: Webview, app: AppHandle) -> Result<TabsView, String> {
    guard(&webview)?;
    Ok(tabs_view(&app))
}

#[tauri::command]
async fn new_tab(webview: Webview, app: AppHandle, input: Option<String>) -> Result<TabsView, String> {
    guard(&webview)?;
    open_tab(&app, input)
}

#[tauri::command]
async fn navigate(webview: Webview, app: AppHandle, id: u32, input: String) -> Result<TabsView, String> {
    guard(&webview)?;
    let engine = app.state::<AppState>().settings.lock().unwrap().search_engine.clone();
    let url = address::resolve(&input, &engine).ok_or("Type an address or something to search for.")?;
    go(&app, id, &url)?;
    Ok(tabs_view(&app))
}

#[tauri::command]
async fn go_home(webview: Webview, app: AppHandle, id: u32) -> Result<TabsView, String> {
    guard(&webview)?;
    let home = app.state::<AppState>().settings.lock().unwrap().home_page.clone();
    if !home.is_empty() {
        go(&app, id, &home)?;
    } else {
        // Back to the start page: the tab's page view is closed.
        if let Some(wv) = app.get_webview(&tab_label(id)) {
            let _ = wv.close();
        }
        update_tab(&app, id, |t| {
            t.live = false;
            t.url.clear();
            t.title.clear();
            t.loading = false;
        });
    }
    relayout(&app);
    Ok(tabs_view(&app))
}

#[tauri::command]
async fn back(webview: Webview, app: AppHandle, id: u32) -> Result<(), String> {
    guard(&webview)?;
    page(&app, id)?.eval("history.back()").map_err(|e| e.to_string())
}

#[tauri::command]
async fn forward(webview: Webview, app: AppHandle, id: u32) -> Result<(), String> {
    guard(&webview)?;
    page(&app, id)?.eval("history.forward()").map_err(|e| e.to_string())
}

#[tauri::command]
async fn reload(webview: Webview, app: AppHandle, id: u32) -> Result<(), String> {
    guard(&webview)?;
    page(&app, id)?.reload().map_err(|e| e.to_string())
}

#[tauri::command]
async fn select_tab(webview: Webview, app: AppHandle, id: u32) -> Result<TabsView, String> {
    guard(&webview)?;
    {
        let st = app.state::<AppState>();
        let mut t = st.tabs.lock().unwrap();
        if t.list.iter().any(|x| x.id == id) {
            t.active = Some(id);
        }
    }
    relayout(&app);
    emit_tabs(&app);
    Ok(tabs_view(&app))
}

#[tauri::command]
async fn close_tab(webview: Webview, app: AppHandle, id: u32) -> Result<TabsView, String> {
    guard(&webview)?;
    let empty = {
        let st = app.state::<AppState>();
        let mut t = st.tabs.lock().unwrap();
        let Some(i) = t.list.iter().position(|x| x.id == id) else { return Ok(tabs_view(&app)) };
        t.list.remove(i);
        if t.active == Some(id) {
            t.active = t.list.get(i.min(t.list.len().saturating_sub(1))).map(|x| x.id);
        }
        t.list.is_empty()
    };
    if let Some(wv) = app.get_webview(&tab_label(id)) {
        let _ = wv.close();
    }
    if empty {
        return open_tab(&app, None);
    }
    relayout(&app);
    emit_tabs(&app);
    Ok(tabs_view(&app))
}

/// The frame reports how tall it is (it grows with the text size), so pages start right below it.
#[tauri::command]
async fn set_layout(webview: Webview, app: AppHandle, top: f64) -> Result<(), String> {
    guard(&webview)?;
    app.state::<AppState>().layout.lock().unwrap().top = top.clamp(40.0, 400.0);
    relayout(&app);
    Ok(())
}

/// While a panel (Settings, History...) is open the page is hidden so the panel shows on top.
#[tauri::command]
async fn set_overlay(webview: Webview, app: AppHandle, open: bool) -> Result<(), String> {
    guard(&webview)?;
    app.state::<AppState>().layout.lock().unwrap().overlay = open;
    relayout(&app);
    Ok(())
}

#[tauri::command]
async fn get_bookmarks(webview: Webview, state: tauri::State<'_, AppState>) -> Result<Vec<Bookmark>, String> {
    guard(&webview)?;
    Ok(state.bookmarks.lock().unwrap().clone())
}

#[tauri::command]
async fn add_bookmark(webview: Webview, state: tauri::State<'_, AppState>, url: String, title: String) -> Result<Vec<Bookmark>, String> {
    guard(&webview)?;
    if !address::is_web_url(&url) || url == "about:blank" {
        return Err("Only web pages can be bookmarked.".into());
    }
    let mut b = state.bookmarks.lock().unwrap();
    store::add_bookmark(&mut b, &url, title.trim(), now());
    state.store.save(BOOKMARKS_FILE, &*b).map_err(|e| e.to_string())?;
    Ok(b.clone())
}

#[tauri::command]
async fn remove_bookmark(webview: Webview, state: tauri::State<'_, AppState>, url: String) -> Result<Vec<Bookmark>, String> {
    guard(&webview)?;
    let mut b = state.bookmarks.lock().unwrap();
    store::remove_bookmark(&mut b, &url);
    state.store.save(BOOKMARKS_FILE, &*b).map_err(|e| e.to_string())?;
    Ok(b.clone())
}

#[tauri::command]
async fn get_history(webview: Webview, state: tauri::State<'_, AppState>) -> Result<Vec<Visit>, String> {
    guard(&webview)?;
    Ok(state.history.lock().unwrap().clone())
}

#[tauri::command]
async fn clear_history(webview: Webview, state: tauri::State<'_, AppState>) -> Result<(), String> {
    guard(&webview)?;
    let mut h = state.history.lock().unwrap();
    h.clear();
    state.store.save(HISTORY_FILE, &*h).map_err(|e| e.to_string())
}

/// Remove cookies, site storage and the page cache. All tabs share one store, so one call clears it.
#[tauri::command]
async fn clear_site_data(webview: Webview) -> Result<(), String> {
    guard(&webview)?;
    webview.clear_all_browsing_data().map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_downloads(webview: Webview, state: tauri::State<'_, AppState>) -> Result<Vec<DownloadView>, String> {
    guard(&webview)?;
    Ok(state.downloads.lock().unwrap().clone())
}

/// Show a download (or the Downloads folder) in File Explorer.
#[tauri::command]
async fn show_in_folder(webview: Webview, state: tauri::State<'_, AppState>, path: Option<String>) -> Result<(), String> {
    guard(&webview)?;
    let known: Vec<String> = state.downloads.lock().unwrap().iter().map(|d| d.path.clone()).collect();
    match path {
        Some(p) if known.contains(&p) => reveal(Path::new(&p), true),
        Some(_) => Err("TekBrowser only shows files it downloaded.".into()),
        None => {
            let _ = std::fs::create_dir_all(&state.downloads_dir);
            reveal(&state.downloads_dir, false)
        }
    }
}

fn reveal(p: &Path, select: bool) -> Result<(), String> {
    #[cfg(windows)]
    let r = {
        let mut c = std::process::Command::new("explorer");
        if select {
            c.arg(format!("/select,{}", p.display()));
        } else {
            c.arg(p);
        }
        c.spawn()
    };
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(if select { p.parent().unwrap_or(p) } else { p }).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

pub const COMMANDS: &[&str] = &[
    "app_info", "get_settings", "save_settings", "get_tabs", "new_tab", "navigate", "go_home", "back", "forward", "reload",
    "select_tab", "close_tab", "set_layout", "set_overlay", "get_bookmarks", "add_bookmark", "remove_bookmark", "get_history",
    "clear_history", "clear_site_data", "get_downloads", "show_in_folder",
];

// ---------- start-up ----------

/// Portable mode: a file named portable.flag next to TekBrowser.exe keeps all data in a folder beside it.
pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join("portable.flag").exists().then(|| dir.join("TekBrowser-data"))
}

/// The first command-line argument that is not a switch is opened as the first tab.
pub fn start_input(args: &[String]) -> Option<String> {
    args.iter().skip(1).find(|a| !a.starts_with('-')).cloned()
}

#[cfg(windows)]
fn no_window_border(w: &Window) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE};
    if let Ok(h) = w.hwnd() {
        let none: u32 = DWMWA_COLOR_NONE;
        unsafe {
            DwmSetWindowAttribute(h.0 as _, DWMWA_BORDER_COLOR as _, &none as *const u32 as _, std::mem::size_of::<u32>() as u32);
        }
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let (data_dir, portable) = match portable_dir() {
        Some(d) => (d, true),
        None => (app.path().app_local_data_dir()?, false),
    };
    let store = Store::new(&data_dir)?;
    let settings = store.settings();
    let downloads_dir = app.path().download_dir().unwrap_or_else(|_| data_dir.join("Downloads"));
    let list = Blocklist::builtin();
    let tracker_count = list.len();
    let log = std::env::var("TEKBROWSER_LOG_PROXY").map(|v| v == "1").unwrap_or(false);
    let handle = app.handle().clone();
    let hook: proxy::DecisionHook = std::sync::Arc::new(move |host: &str, d: proxy::Decision| {
        if log {
            let word = match d {
                proxy::Decision::Allow => "ALLOW",
                proxy::Decision::Tracker => "BLOCK",
                proxy::Decision::Service => "BLOCK-MS",
            };
            eprintln!("tekbrowser-proxy {word} {host}");
        }
        if d.blocked() && handle.try_state::<AppState>().is_some() {
            emit_tabs(&handle);
        }
    });
    let proxy = proxy::start(list, settings.block_trackers, Some(hook))?;
    let bookmarks: Vec<Bookmark> = store.load(BOOKMARKS_FILE);
    let history: Vec<Visit> = store.load(HISTORY_FILE);
    app.manage(AppState {
        webview_dir: data_dir.join("webview"),
        store,
        portable,
        downloads_dir,
        tracker_count,
        proxy,
        settings: Mutex::new(settings),
        bookmarks: Mutex::new(bookmarks),
        history: Mutex::new(history),
        tabs: Mutex::new(Tabs::default()),
        downloads: Mutex::new(Vec::new()),
        layout: Mutex::new(Layout { top: 112.0, overlay: false }),
    });

    let window = tauri::window::WindowBuilder::new(app, MAIN)
        .title("TekBrowser")
        .inner_size(1440.0, 920.0)
        .min_inner_size(820.0, 560.0)
        .center()
        .decorations(false)
        .shadow(true)
        .build()?;
    #[cfg(windows)]
    no_window_border(&window);
    let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
    let st = app.state::<AppState>();
    let ui = base_builder(&st, UI, WebviewUrl::App("index.html".into())).auto_resize();
    window.add_child(ui, LogicalPosition::new(0.0, 0.0), size)?;
    let h = app.handle().clone();
    window.on_window_event(move |e| {
        if matches!(e, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
            relayout(&h);
        }
    });
    let first = start_input(&std::env::args().collect::<Vec<_>>());
    let h = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let _ = open_tab(&h, first);
    });
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            app_info, get_settings, save_settings, get_tabs, new_tab, navigate, go_home, back, forward, reload,
            select_tab, close_tab, set_layout, set_overlay, get_bookmarks, add_bookmark, remove_bookmark, get_history,
            clear_history, clear_site_data, get_downloads, show_in_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running TekBrowser");
}
