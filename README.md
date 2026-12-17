# TekBrowser

**A lightweight web browser for Windows that does no tracking of its own.**

TekBrowser is a small browser for the TekTribe. It has tabs, bookmarks, history and downloads, and all of them stay on your PC. It blocks known trackers before they load. There is no account, no sync, no telemetry and no update check: TekBrowser only connects to the sites you open and the things those sites load.

- GitHub: https://github.com/Napistu69/TekBrowser
- TekTribe: https://overseer.ae

## Screenshots

Captured from the real app (TekBrowser 0.1.0) on a Linux test machine, so the page engine there is WebKitGTK; on Windows it is Microsoft's built-in one, and the look is the same.

| Start page, Ember | Start page, Jungle |
|---|---|
| ![TekBrowser start page in the Ember theme](docs/shots/start-ember.png) | ![TekBrowser start page in the Jungle theme](docs/shots/start-jungle.png) |
| **Settings** | **A tracker blocked** (the shield shows 1) |
| ![TekBrowser Settings](docs/shots/settings.png) | ![A test page where Google Analytics is blocked and an ordinary icon loads](docs/shots/tracker-blocked.png) |

## What it does

- **Tabs.** Open as many as you like. A new tab shows TekBrowser's own start page, which loads nothing from the internet.
- **Address bar that also searches.** Type a web address to open it, or type words to search with DuckDuckGo (or Startpage, Mojeek or Brave Search, picked in Settings).
- **Back, forward, reload and home.** Home goes to the start page, or to a home page you set.
- **Bookmarks** with the star in the address bar. They are kept in a file on your PC.
- **History** you can search and clear with one button. Kept on your PC only.
- **Downloads** go to your Downloads folder. A download never replaces a file that is already there.
- **Tracker blocking**, on by default. The shield next to the address bar shows how many tracker requests were blocked; click it to turn blocking off or on.
- **Clear cookies and site data** in Settings.
- **Glass look** with the Ember (default) and Jungle themes, your own colours, font and text size. Frameless 34px title bar. Sharp on 4K screens at 150% scaling and up.
- **Settings and About** in the title bar, with links to GitHub and overseer.ae (they open in a TekBrowser tab).

## How the privacy works

- **No calls home.** TekBrowser's code contains no telemetry, analytics or update address. `scripts/privacy_check.py` checks every web address in the code against a short list (its GitHub page, overseer.ae and the four search engines) and fails if anything else appears.
- **Trackers are stopped before they leave your PC.** Every page request goes through a tiny proxy inside TekBrowser, on 127.0.0.1 (your own PC only). It sees each site's name first and refuses the ones on the tracker list: no lookup, no connection, nothing sent. It never reads inside secure (https) connections and never saves what you visit.
- **Microsoft SmartScreen is off.** The WebView2 page engine would otherwise send the addresses you visit to Microsoft for checking. Hyperlink-auditing pings and Chromium reliability reports are off too.
- **Microsoft's background addresses are always refused.** The WebView2 page engine tries to reach Microsoft by itself for remote settings, experiments and updates (for example config.edge.skype.com and edge.microsoft.com). TekBrowser's proxy refuses these every time, even when tracker blocking is turned off, because they are never sites you opened. Ordinary sites such as microsoft.com, bing.com or msn.com still open normally.
- **Your data stays on this PC:**
  - Settings, bookmarks and history: `%LOCALAPPDATA%\ae.overseer.tekbrowser\` (`settings.json`, `bookmarks.json`, `history.json`).
  - Cookies, site storage and the page cache: the `webview` folder inside that folder.
  - Portable copy: all of the above goes into `TekBrowser-data` next to `TekBrowser.exe` instead.
  - Downloads: your Windows Downloads folder.

### The tracker list

`blocklist/tekbrowser-trackers.txt` is TekBrowser's own list of 146 tracking hosts (Google Analytics and ad tracking, the Meta pixel, session recorders, ad exchanges, fingerprinting services and more). It was written for TekBrowser and is MIT licensed like the rest of the app. The big public lists could not be used because of their licences: EasyList and EasyPrivacy (GPL-3.0 or CC BY-SA 3.0), AdGuard and HaGeZi (GPL-3.0), Disconnect and DuckDuckGo's lists (CC BY-NC-SA 4.0). A listed host blocks itself and every host under it. Whole company sites (google.com, facebook.com) are never listed, only their tracking hosts, so normal sites keep working.

## Install (Windows 10 or 11)

TekBrowser shows pages with **Microsoft Edge WebView2**, which is already part of Windows 11 and of up-to-date Windows 10. If it is missing, the installer offers to fetch it from Microsoft. The portable copy needs it to be there already.

Download either:
- **Installer**: `TekBrowser_0.1.1_x64-setup.exe` (installs for you only, no admin needed; later versions update in place without breaking shortcuts), or
- **Portable zip**: `TekBrowser-0.1.1-windows-portable.zip` (no install: unzip and run `TekBrowser.exe`; your data stays in the same folder).

Check the download against `TekBrowser-0.1.1-SHA256SUMS.txt`.

## Use

1. Type a web address or some words in the address bar and press Enter.
2. **Ctrl+T** opens a tab, **Ctrl+W** closes it, **Ctrl+L** jumps to the address bar, **F5** reloads (when the browser frame has focus). Middle-click a tab to close it.
3. The **star** bookmarks the page. The **bookmark**, **history** and **download** buttons on the right open those lists.
4. The **shield** shows blocked trackers; click it to switch blocking off for a site that breaks, and on again after.
5. **Settings** (gear, top right): theme, colours, font, text size, search engine, home page, tracker blocking, clear history, clear cookies.
6. Zoom a page with **Ctrl + mouse wheel**.

## Licence

MIT. Copyright 2026 Napištu / TekTribe Ecosystem. See [LICENSE](LICENSE), [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Build from source

Needs Rust (stable), Node.js 22+, and the system libraries Tauri asks for on your OS.

```
npm ci
npm test
cargo test --workspace
python3 scripts/privacy_check.py
python3 scripts/license_audit.py
npx tauri build --bundles nsis   # Windows installer
```

On Linux, `tests/e2e/e2e_linux.py` runs the real app under Xvfb and checks that startup makes no network connection, that a Google Analytics request is blocked, and that history and cookies land in TekBrowser's own folder.
