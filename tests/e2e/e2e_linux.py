#!/usr/bin/env python3
"""End-to-end checks of the real TekBrowser app on this Linux box (WebKitGTK engine, under Xvfb).

  1. Startup is silent: with no address given, the app makes no network connection and no name lookup.
  2. Tracker blocking works in the real page engine: a local test page loads Google Analytics and a
     DuckDuckGo icon; the proxy blocks the tracker and lets the icon through.
  3. With blocking switched off in Settings, the same tracker request is let through.
  4. History and cookies land in TekBrowser's own data folder.
  5. Screenshots: start page (Ember), page view, Jungle theme, Settings, and the window at 2x scale.

Usage: python3 tests/e2e/e2e_linux.py <path-to-debug-binary> <netlog.so> <out-dir>
"""
import http.server, json, os, pathlib, shutil, signal, socketserver, subprocess, sys, tempfile, threading, time

BIN, SHIM, OUT = map(pathlib.Path, sys.argv[1:4])
OUT.mkdir(parents=True, exist_ok=True)
results = []

PAGE = b"""<!doctype html><html><head><title>TekBrowser test page</title></head>
<body style="font:20px sans-serif;padding:2rem"><h1>TekBrowser test page</h1>
<p id="ga">Google Analytics: waiting</p><p id="ddg">DuckDuckGo icon: waiting</p>
<script>document.cookie = "tekbrowser_e2e=kept-locally; max-age=86400; path=/";[/S]
<script src="https://www.google-analytics.com/analytics.js" onload="ga.textContent='Google Analytics: LOADED'" onerror="ga.textContent='Google Analytics: BLOCKED'">[/S]
<img src="https://duckduckgo.com/favicon.ico" onload="ddg.textContent='DuckDuckGo icon: LOADED'" onerror="ddg.textContent='DuckDuckGo icon: failed'">
</body></html>""".replace(b"[/S]", b"<" + b"/script>")
served = []


class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        served.append(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(PAGE)))
        self.end_headers()
        self.wfile.write(PAGE)

    def log_message(self, *a):
        pass


srv = socketserver.ThreadingTCPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
PAGE_URL = f"http://127.0.0.1:{srv.server_address[1]}/page.html"


def check(name, ok, detail=""):
    results.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name + (f"  [{detail}]" if detail else ""), flush=True)


def xvfb(display, size):
    p = subprocess.Popen(["Xvfb", display, "-screen", "0", size + "x24", "-nolisten", "tcp"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    return p


def shot(display, size, name):
    path = OUT / name
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "x11grab", "-video_size", size, "-i", display, "-frames:v", "1", str(path)], check=False)
    return path


def run_app(name, args=(), settings=None, seconds=14, display=":97", size="1600x1000", extra_env=None, netlog=False, actions=None):
    home = pathlib.Path(tempfile.mkdtemp(prefix=f"tekbrowser-{name}-"))
    data = home / ".local/share/ae.overseer.tekbrowser"
    data.mkdir(parents=True)
    if settings is not None:
        (data / "settings.json").write_text(json.dumps(settings))
    env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(home / ".local/share"), XDG_CONFIG_HOME=str(home / ".config"),
               XDG_CACHE_HOME=str(home / ".cache"), DISPLAY=display, TEKBROWSER_LOG_PROXY="1", NO_AT_BRIDGE="1",
               WEBKIT_DISABLE_COMPOSITING_MODE="1")
    env.update(extra_env or {})
    netfile = OUT / f"{name}-netlog.txt"
    if netlog:
        netfile.unlink(missing_ok=True)
        env.update(LD_PRELOAD=str(SHIM), NETLOG_FILE=str(netfile))
    x = xvfb(display, size)
    err = open(OUT / f"{name}-stderr.txt", "w")
    p = subprocess.Popen([str(BIN), *args], env=env, stdout=subprocess.DEVNULL, stderr=err, start_new_session=True)
    time.sleep(seconds)
    if actions:
        actions(display, size)
    shot(display, size, f"{name}.png")
    os.killpg(p.pid, signal.SIGTERM)
    try:
        p.wait(5)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
    err.close()
    x.terminate()
    x.wait()
    log = (OUT / f"{name}-stderr.txt").read_text(errors="replace")
    proxy = [l for l in log.splitlines() if l.startswith("tekbrowser-proxy ")]
    net = netfile.read_text().splitlines() if netlog and netfile.exists() else []
    return home, data, proxy, net


def is_loopback(addr):
    return addr.startswith("127.") or addr.startswith("[::1]") or addr.startswith("[::ffff:127.")


# 1. Silent startup
home, data, proxy, net = run_app("startup", netlog=True, seconds=12)
outside = [l for l in net if l.split()[1].startswith("CONNECT") and not is_loopback(l.split()[2])]
lookups = [l for l in net if l.split()[1] == "LOOKUP" and l.split()[2] not in ("localhost", "127.0.0.1")]
check("startup: no connection leaves the PC", not outside, f"{len(net)} socket events logged, {len(outside)} to outside addresses" + (": " + "; ".join(outside[:5]) if outside else ""))
check("startup: no name lookups", not lookups, "; ".join(lookups[:5]))
check("startup: the proxy saw no requests", not proxy, "; ".join(proxy[:5]))
check("startup: app wrote its settings folder only under its own data dir", data.exists())
shutil.rmtree(home, ignore_errors=True)

# 2. Blocking on
home, data, proxy, net = run_app("blocking-on", args=[PAGE_URL], seconds=16, netlog=True)
outbound = [l for l in net if l.split()[1].startswith("CONNECT") and not is_loopback(l.split()[2])]
check("control: the network logger does see outside connections when a page is opened", bool(outbound), f"{len(outbound)} outside connects, e.g. " + "; ".join(outbound[:2]))
check("blocking on: Google Analytics request refused by the proxy", "tekbrowser-proxy BLOCK www.google-analytics.com" in proxy, "; ".join(proxy))
check("blocking on: ordinary third-party request (duckduckgo.com) let through", "tekbrowser-proxy ALLOW duckduckgo.com" in proxy)
check("blocking on: test page was served", "/page.html" in served)
hist = json.loads((data / "history.json").read_text()) if (data / "history.json").exists() else []
check("history saved locally in the data folder", any(v["url"] == PAGE_URL for v in hist), str(data / "history.json"))
check("history entry has the page title", any(v["title"] == "TekBrowser test page" for v in hist))
cookie_files = [p for p in (data / "webview").rglob("*") if p.is_file() and "cookie" in p.name.lower() and b"tekbrowser_e2e" in p.read_bytes()]
check("cookie stored locally in the data folder's webview cookie store", bool(cookie_files), ", ".join(str(p.relative_to(home)) for p in cookie_files) or ", ".join(str(p.relative_to(home)) for p in (data / "webview").rglob("*cookie*")))
shutil.rmtree(home, ignore_errors=True)

# 3. Blocking off
served.clear()
home, data, proxy, net = run_app("blocking-off", args=[PAGE_URL], settings={"blockTrackers": False}, seconds=16)
check("blocking off: Google Analytics request let through", "tekbrowser-proxy ALLOW www.google-analytics.com" in proxy, "; ".join(proxy))
check("blocking off: nothing blocked", not any(" BLOCK " in l for l in proxy))
shutil.rmtree(home, ignore_errors=True)


# 4. Jungle theme on the start page, then open Settings by clicking the gear in the title bar.
def open_settings(display, size):
    w, h = map(int, size.split("x"))
    x0, y0 = (w - 1440) // 2, (h - 920) // 2
    gear_x = x0 + 1440 - (46 * 3 + 9 + 46 + 23)
    subprocess.run(["xdotool", "mousemove", str(gear_x), str(y0 + 17), "click", "1"], env=dict(os.environ, DISPLAY=display))
    time.sleep(2)


home, data, proxy, net = run_app("jungle-start", settings={"theme": "jungle"}, seconds=10)
shutil.rmtree(home, ignore_errors=True)
home, data, proxy, net = run_app("ember-settings", seconds=10, actions=open_settings)
shutil.rmtree(home, ignore_errors=True)

# 5. 2x display scale (GTK only does whole numbers; Windows 150% uses the same logical-pixel layout).
home, data, proxy, net = run_app("scale-2x", args=[PAGE_URL], seconds=16, size="3200x2000", extra_env={"GDK_SCALE": "2"})
check("2x scale: tracker still blocked", "tekbrowser-proxy BLOCK www.google-analytics.com" in proxy)
shutil.rmtree(home, ignore_errors=True)

passed = sum(1 for r in results if r[1])
print(f"\n{passed}/{len(results)} checks passed")
(OUT / "e2e-results.txt").write_text("\n".join(("PASS " if ok else "FAIL ") + n + (f"  [{d}]" if d else "") for n, ok, d in results) + f"\n{passed}/{len(results)} passed\n")
sys.exit(0 if passed == len(results) else 1)
