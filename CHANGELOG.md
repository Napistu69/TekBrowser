# Changelog

## 0.1.1 — 2026-12-17
- README now shows real screenshots of the app (the start page in Ember and in Jungle, Settings, and a blocked tracker). The portable zip carries the new README and changelog.
- GitHub now builds and tests TekBrowser on Windows and Linux for every change. That check never publishes anything.
- The program itself works the same as 0.1.0.

## 0.1.0 — 2026-12-16

First version, released on GitHub on Dec 16, 2026.

- Tabs, an address bar that also searches (DuckDuckGo by default; Startpage, Mojeek or Brave Search in Settings), back, forward, reload and home.
- Built-in start page that loads nothing from the internet.
- Bookmarks, searchable history with a Clear button, and downloads to the Downloads folder (never overwriting a file). All stored on this PC only.
- Tracker blocking, on by default, through a local proxy on 127.0.0.1 and TekBrowser's own MIT tracker list (146 hosts). Shield button shows the blocked count and turns blocking off or on.
- Clear cookies and site data. Microsoft SmartScreen, hyperlink-auditing pings and reliability reports are switched off.
- Microsoft's own background addresses for the built-in Windows page engine (config.edge.skype.com, edge.microsoft.com, SmartScreen, usage reports and update servers) are always refused, even with tracker blocking off, and the engine's background networking and component updates are switched off. Found in the first Windows test, fixed before release.
- The shield's blocked count is raised before the screen is told, so it no longer lags by one.
- No account, no sync, no telemetry, no update check.
- Glass UI: Ember (default) and Jungle themes, custom colours, font and text size; 34px frameless title bar; DPI-aware for 4K at 150%.
- Settings and About with GitHub and overseer.ae links. Portable mode keeps all data next to the exe.
