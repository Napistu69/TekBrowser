import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { ArrowLeft, ArrowRight, RotateCw, Home, Star, Shield, ShieldOff, Bookmark as BookmarkIcon, History, Download, Plus, X, Loader } from "lucide-react";
import { TitleBar } from "./components/TitleBar";
import { SettingsModal } from "./components/SettingsModal";
import { AboutModal } from "./components/AboutModal";
import { BookmarksPanel, DownloadsPanel, HistoryPanel } from "./components/Panels";
import { StartPage } from "./components/StartPage";
import { api, errText, isDesktop, on, tabName } from "./lib/api";
import { DEFAULT_SETTINGS, applyTheme } from "./lib/theme";
import type { AppInfo, Bookmark, DownloadView, Settings, TabsView } from "./lib/types";

type Panel = null | "settings" | "about" | "bookmarks" | "history" | "downloads";

export function App() {
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [tabs, setTabs] = useState<TabsView>({ tabs: [], active: null, blocked: 0, blocking: true });
  const [panel, setPanel] = useState<Panel>(null);
  const [bookmarks, setBookmarks] = useState<Bookmark[]>([]);
  const [downloads, setDownloads] = useState<DownloadView[]>([]);
  const [toast, setToast] = useState<string | null>(null);
  const [typed, setTyped] = useState("");
  const [editing, setEditing] = useState(false);
  const header = useRef<HTMLDivElement>(null);
  const address = useRef<HTMLInputElement>(null);

  const say = useCallback((t: string) => { setToast(t); window.setTimeout(() => setToast((x) => (x === t ? null : x)), 4000); }, []);
  const fail = useCallback((e: unknown) => say(errText(e)), [say]);

  useEffect(() => { applyTheme(settings); }, [settings]);

  useEffect(() => {
    if (!isDesktop) return;
    api.appInfo().then(setInfo).catch(fail);
    api.getSettings().then(setSettings).catch(fail);
    api.getTabs().then(setTabs).catch(fail);
    api.bookmarks().then(setBookmarks).catch(fail);
    api.downloads().then(setDownloads).catch(fail);
    const offs = [on<TabsView>("tabs", setTabs), on<DownloadView[]>("downloads", (d) => {
      setDownloads((old) => { if (d.length && (!old.length || old[0].id !== d[0].id) && d[0].state === "running") say("Downloading " + d[0].name); return d; });
    })];
    return () => { offs.forEach((p) => void p.then((off) => off())); };
  }, []);

  // Pages are laid right under the frame, which grows with the text size.
  useLayoutEffect(() => {
    if (!isDesktop || !header.current) return;
    const el = header.current;
    const report = () => void api.setLayout(Math.ceil(el.getBoundingClientRect().bottom)).catch(() => {});
    report();
    const ro = new ResizeObserver(report);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  useEffect(() => { if (isDesktop) void api.setOverlay(panel !== null).catch(() => {}); }, [panel]);

  const active = tabs.tabs.find((t) => t.id === tabs.active) ?? null;
  useEffect(() => { if (!editing) setTyped(active && !active.startPage ? active.url : ""); }, [active?.id, active?.url, editing]);
  useEffect(() => { document.title = active && !active.startPage ? tabName(active) + " - TekBrowser" : "TekBrowser"; }, [active?.title, active?.url, active?.startPage]);

  const saveSettings = (s: Settings) => { setSettings(s); api.saveSettings(s).then(setSettings).catch(fail); };
  const go = (input: string) => { if (active) api.navigate(active.id, input).then(setTabs).catch(fail); };
  const openInNewTab = (url: string) => { setPanel(null); api.newTab(url).then(setTabs).catch(fail); };
  const bookmarked = !!active && bookmarks.some((b) => b.url === active.url);
  const toggleBookmark = () => {
    if (!active || active.startPage) return;
    (bookmarked ? api.removeBookmark(active.url) : api.addBookmark(active.url, active.title)).then(setBookmarks).catch(fail);
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (!active) return;
    const k = e.key.toLowerCase();
    if (e.ctrlKey && k === "t") { e.preventDefault(); api.newTab().then(setTabs).catch(fail); }
    else if (e.ctrlKey && k === "w") { e.preventDefault(); api.closeTab(active.id).then(setTabs).catch(fail); }
    else if ((e.ctrlKey && k === "l") || (e.altKey && k === "d")) { e.preventDefault(); address.current?.focus(); address.current?.select(); }
    else if (e.key === "F5" || (e.ctrlKey && k === "r")) { e.preventDefault(); api.reload(active.id).catch(() => {}); }
  };

  return (
    <div className="app" onKeyDown={onKey}>
      <div ref={header} className="frame">
        <TitleBar onSettings={() => setPanel("settings")} onAbout={() => setPanel("about")} />
        <div className="tabstrip" role="tablist">
          {tabs.tabs.map((t) => (
            <div key={t.id} role="tab" aria-selected={t.id === tabs.active} className={"tab" + (t.id === tabs.active ? " on" : "")} title={t.url || "New tab"}
              onMouseDown={(e) => { if (e.button === 1) { e.preventDefault(); api.closeTab(t.id).then(setTabs).catch(fail); } }}
              onClick={() => api.selectTab(t.id).then(setTabs).catch(fail)}>
              {t.loading ? <Loader className="icon spin" /> : null}
              <span className="ellipsis tab-name">{tabName(t)}</span>
              <button className="tab-x" aria-label="Close tab" title="Close tab" onClick={(e) => { e.stopPropagation(); api.closeTab(t.id).then(setTabs).catch(fail); }}><X className="icon" /></button>
            </div>
          ))}
          <button className="icon-btn ghost tiny" aria-label="New tab" title="New tab (Ctrl+T)" onClick={() => api.newTab().then(setTabs).catch(fail)}><Plus className="icon" /></button>
        </div>
        <div className="toolbar">
          <button className="icon-btn ghost" aria-label="Back" title="Back" disabled={!active || active.startPage} onClick={() => active && api.back(active.id).catch(fail)}><ArrowLeft className="icon" /></button>
          <button className="icon-btn ghost" aria-label="Forward" title="Forward" disabled={!active || active.startPage} onClick={() => active && api.forward(active.id).catch(fail)}><ArrowRight className="icon" /></button>
          <button className="icon-btn ghost" aria-label="Reload" title="Reload (F5)" disabled={!active || active.startPage} onClick={() => active && api.reload(active.id).catch(fail)}><RotateCw className="icon" /></button>
          <button className="icon-btn ghost" aria-label="Home" title="Home" disabled={!active} onClick={() => active && api.home(active.id).then(setTabs).catch(fail)}><Home className="icon" /></button>
          <form className="address glass" onSubmit={(e) => { e.preventDefault(); if (typed.trim()) { go(typed); address.current?.blur(); } }}>
            <input ref={address} type="text" spellCheck={false} aria-label="Address or search" placeholder="Search or type a web address" value={typed}
              onFocus={(e) => { setEditing(true); e.currentTarget.select(); }} onBlur={() => setEditing(false)} onChange={(e) => setTyped(e.target.value)}
              onKeyDown={(e) => { if (e.key === "Escape") { setTyped(active && !active.startPage ? active.url : ""); e.currentTarget.blur(); } }} />
            <button type="button" className={"icon-btn ghost tiny" + (bookmarked ? " starred" : "")} aria-label={bookmarked ? "Remove bookmark" : "Bookmark this page"}
              title={bookmarked ? "Remove bookmark" : "Bookmark this page"} disabled={!active || active.startPage} onClick={toggleBookmark}><Star className="icon" /></button>
          </form>
          <button className={"shield" + (tabs.blocking ? " on" : "")} title={(tabs.blocking ? "Tracker blocking is on. " : "Tracker blocking is off. ") + tabs.blocked + " tracker requests blocked since TekBrowser started. Click to turn " + (tabs.blocking ? "off." : "on.")}
            aria-label="Tracker blocking" onClick={() => saveSettings({ ...settings, blockTrackers: !tabs.blocking })}>
            {tabs.blocking ? <Shield className="icon" /> : <ShieldOff className="icon" />}<span>{tabs.blocking ? tabs.blocked : "Off"}</span>
          </button>
          <button className="icon-btn ghost" aria-label="Bookmarks" title="Bookmarks" onClick={() => setPanel("bookmarks")}><BookmarkIcon className="icon" /></button>
          <button className="icon-btn ghost" aria-label="History" title="History" onClick={() => setPanel("history")}><History className="icon" /></button>
          <button className={"icon-btn ghost" + (downloads.some((d) => d.state === "running") ? " busy" : "")} aria-label="Downloads" title="Downloads" onClick={() => setPanel("downloads")}><Download className="icon" /></button>
        </div>
      </div>
      <div className="content">
        {active?.startPage ? <StartPage bookmarks={bookmarks} blocking={tabs.blocking} onGo={go} /> : null}
      </div>
      {panel === "settings" ? <SettingsModal settings={settings} info={info} onSave={saveSettings} onClose={() => setPanel(null)} a={{
        clearHistory: () => api.clearHistory().then(() => say("History cleared.")).catch(fail),
        clearSiteData: () => api.clearSiteData().then(() => say("Cookies and site data cleared.")).catch(fail),
        openDownloads: () => api.showInFolder().catch(fail),
      }} /> : null}
      {panel === "about" ? <AboutModal info={info} onOpen={openInNewTab} onClose={() => setPanel(null)} /> : null}
      {panel === "bookmarks" ? <BookmarksPanel list={bookmarks} onOpen={openInNewTab} onRemove={(u) => api.removeBookmark(u).then(setBookmarks).catch(fail)} onClose={() => setPanel(null)} /> : null}
      {panel === "history" ? <HistoryPanel onOpen={openInNewTab} onClose={() => setPanel(null)} toast={say} /> : null}
      {panel === "downloads" ? <DownloadsPanel list={downloads} onClose={() => setPanel(null)} toast={say} /> : null}
      {toast ? <div className="toasts"><div className="toast glass" onClick={() => setToast(null)}>{toast}</div></div> : null}
    </div>
  );
}
