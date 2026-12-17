import type { AppInfo, Bookmark, DownloadView, Settings, TabsView, Visit } from "./types";

export const isDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Every Rust command the frame calls. A Rust test checks each one is registered in src-tauri/src/lib.rs. */
export const COMMANDS = [
  "app_info", "get_settings", "save_settings", "get_tabs", "new_tab", "navigate", "go_home", "back", "forward", "reload",
  "select_tab", "close_tab", "set_layout", "set_overlay", "get_bookmarks", "add_bookmark", "remove_bookmark", "get_history",
  "clear_history", "clear_site_data", "get_downloads", "show_in_folder",
] as const;
export type Command = (typeof COMMANDS)[number];

async function call<T>(cmd: Command, args?: Record<string, unknown>): Promise<T> {
  if (!isDesktop) throw new Error("This is a preview of the TekBrowser frame. Run the TekBrowser app to browse.");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<Settings>("save_settings", { settings }),
  getTabs: () => call<TabsView>("get_tabs"),
  newTab: (input?: string) => call<TabsView>("new_tab", { input: input ?? null }),
  navigate: (id: number, input: string) => call<TabsView>("navigate", { id, input }),
  home: (id: number) => call<TabsView>("go_home", { id }),
  back: (id: number) => call<void>("back", { id }),
  forward: (id: number) => call<void>("forward", { id }),
  reload: (id: number) => call<void>("reload", { id }),
  selectTab: (id: number) => call<TabsView>("select_tab", { id }),
  closeTab: (id: number) => call<TabsView>("close_tab", { id }),
  setLayout: (top: number) => call<void>("set_layout", { top }),
  setOverlay: (open: boolean) => call<void>("set_overlay", { open }),
  bookmarks: () => call<Bookmark[]>("get_bookmarks"),
  addBookmark: (url: string, title: string) => call<Bookmark[]>("add_bookmark", { url, title }),
  removeBookmark: (url: string) => call<Bookmark[]>("remove_bookmark", { url }),
  history: () => call<Visit[]>("get_history"),
  clearHistory: () => call<void>("clear_history"),
  clearSiteData: () => call<void>("clear_site_data"),
  downloads: () => call<DownloadView[]>("get_downloads"),
  showInFolder: (path?: string) => call<void>("show_in_folder", { path: path ?? null }),
};

export async function on<T>(event: "tabs" | "downloads", cb: (p: T) => void): Promise<() => void> {
  if (!isDesktop) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<T>(event, (e) => cb(e.payload));
}

export function errText(e: unknown): string {
  return e instanceof Error ? e.message : typeof e === "string" ? e : JSON.stringify(e);
}

/** What a tab shows as its name. */
export function tabName(t: { title: string; url: string; startPage: boolean }): string {
  if (t.startPage) return "New tab";
  if (t.title.trim()) return t.title.trim();
  try { return new URL(t.url).hostname || t.url; } catch { return t.url || "Loading"; }
}
