import { useState } from "react";
import { Eraser, Cookie, FolderOpen } from "lucide-react";
import { Modal } from "./Modal";
import { FONT_FAMILIES, MAX_FONT, MIN_FONT, THEMES, normalizeSettings, resolveTheme } from "../lib/theme";
import type { AppInfo, Settings, ThemeName } from "../lib/types";

export interface SettingsActions { clearHistory(): void; clearSiteData(): void; openDownloads(): void }

/** Settings: look (themes, colours, font), browsing (search, home, tracker blocking) and privacy. */
export function SettingsModal({ settings, info, onSave, onClose, a }: { settings: Settings; info: AppInfo | null; onSave(s: Settings): void; onClose(): void; a: SettingsActions }) {
  const [s, setS] = useState<Settings>(settings);
  const set = (patch: Partial<Settings>) => { const n = normalizeSettings({ ...s, ...patch }); setS(n); onSave(n); };
  const v = resolveTheme(s);
  const card = (key: ThemeName, label: string, bg: string, fg: string, chip: string) => (
    <button key={key} className={"theme-card" + (s.theme === key ? " on" : "")} style={{ background: bg, color: fg }} onClick={() => set({ theme: key })}>
      <span className="tc-chip" style={{ background: chip, color: bg }}>Aa</span>{label}
    </button>
  );
  const color = (k: "text" | "accent" | "background" | "button", label: string, fallback: string) => (
    <label className="pick">{label}
      <input type="color" value={s.custom[k] ?? fallback} onChange={(e) => set({ theme: "custom", custom: { ...s.custom, [k]: e.target.value } })} />
    </label>
  );
  return (
    <Modal title="Settings" onClose={onClose} wide>
      <div className="set-group">
        <h3>Look</h3>
        <div className="theme-cards">
          {card("ember", THEMES.ember.label, THEMES.ember.vars.bg2, THEMES.ember.vars.text, THEMES.ember.vars.button)}
          {card("jungle", THEMES.jungle.label, THEMES.jungle.vars.bg3, THEMES.jungle.vars.text, THEMES.jungle.vars.button)}
          {card("custom", "Custom", v.bg2, v.text, v.button)}
        </div>
        <div className="color-row">
          {color("text", "Text", v.text)}{color("accent", "Accent", v.accent)}{color("background", "Background", v.bg2)}{color("button", "Buttons", v.button)}
        </div>
        <div className="form-row">
          <label>Font<select className="font-sel" value={s.fontFamily} onChange={(e) => set({ fontFamily: e.target.value })}>{FONT_FAMILIES.map((f) => <option key={f}>{f}</option>)}</select></label>
          <label>Text size<input type="number" min={MIN_FONT} max={MAX_FONT} value={s.fontSize} onChange={(e) => set({ fontSize: Number(e.target.value) })} /></label>
        </div>
        <p className="hint">The browser frame scales with the text size, and Windows display scaling (4K at 150% and up) is followed automatically. Web pages can be zoomed with Ctrl and the mouse wheel.</p>
      </div>

      <div className="set-group">
        <h3>Browsing</h3>
        <label className="check"><input type="checkbox" checked={s.blockTrackers} onChange={(e) => set({ blockTrackers: e.target.checked })} /> Block known trackers ({info?.trackerCount ?? "—"} tracking hosts)</label>
        <div className="form-row">
          <label>Search with<select value={s.searchEngine} onChange={(e) => set({ searchEngine: e.target.value })}>
            {(info?.searchEngines ?? [{ id: "duckduckgo", label: "DuckDuckGo" }]).map((e) => <option key={e.id} value={e.id}>{e.label}</option>)}
          </select></label>
          <label className="grow">Home page<input type="text" spellCheck={false} placeholder="TekBrowser start page" defaultValue={s.homePage}
            onBlur={(e) => set({ homePage: e.target.value.trim() })} /></label>
        </div>
        <p className="hint">Leave the home page empty for TekBrowser's own start page, which loads nothing from the internet. A home page must start with https:// or http://.</p>
      </div>

      <div className="set-group">
        <h3>Privacy</h3>
        <div className="row-btns">
          <button className="btn ghost small" onClick={a.clearHistory}><Eraser className="icon" />Clear history</button>
          <button className="btn ghost small" onClick={a.clearSiteData}><Cookie className="icon" />Clear cookies and site data</button>
          <button className="btn ghost small" onClick={a.openDownloads}><FolderOpen className="icon" />Open Downloads folder</button>
        </div>
        <p className="hint">Everything stays on this PC{info?.portable ? " (portable mode)" : ""}: settings, bookmarks and history in <code>{info?.dataDir ?? "…"}</code>, cookies and the page cache in its <code>webview</code> folder, downloads in <code>{info?.downloadsDir ?? "…"}</code>.</p>
      </div>
    </Modal>
  );
}
