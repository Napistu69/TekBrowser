export type ThemeName = "ember" | "jungle" | "custom";

export interface CustomColors { text: string | null; accent: string | null; background: string | null; button: string | null }

/** Same fields as Settings in crates/tekbrowser-core/src/store.rs. */
export interface Settings {
  theme: ThemeName;
  custom: CustomColors;
  fontFamily: string;
  fontSize: number;
  searchEngine: string;
  blockTrackers: boolean;
  homePage: string;
}

export interface TabView { id: number; url: string; title: string; loading: boolean; startPage: boolean }
export interface TabsView { tabs: TabView[]; active: number | null; blocked: number; blocking: boolean }
export interface Bookmark { url: string; title: string; added: number }
export interface Visit { url: string; title: string; visited: number }
export interface DownloadView { id: number; url: string; path: string; name: string; state: "running" | "done" | "failed" }
export interface AppInfo {
  name: string; version: string; github: string; overseer: string; dataDir: string; downloadsDir: string;
  portable: boolean; trackerCount: number; searchEngines: { id: string; label: string }[];
}
