#!/usr/bin/env python3
"""Privacy check for TekBrowser's own code. Exit 0 = clean, 1 = problem.

1. Every web address written in TekBrowser's shipped source is on a short allow-list
   (its GitHub page, overseer.ae, the four search engines, its own local proxy). So there is
   no hidden telemetry, analytics or update address anywhere in the code.
2. The browser frame's code never makes network calls (no fetch, XMLHttpRequest, WebSocket,
   sendBeacon or EventSource), and its Content-Security-Policy only allows talking to the app itself.
3. No updater or HTTP plugin is listed in the Rust dependencies.
"""
import json, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ALLOWED = {
    "https://github.com/Napistu69/TekBrowser", "https://overseer.ae",
    "https://duckduckgo.com", "https://www.startpage.com/do/search", "https://www.mojeek.com/search", "https://search.brave.com/search",
    "http://127.0.0.1",
}
URL = re.compile(r"https?://[A-Za-z0-9][A-Za-z0-9.-]*(?:/[A-Za-z0-9_.-]+)*")
problems, seen = [], set()


def shipped_text(p):
    t = p.read_text(encoding="utf8")
    if p.suffix == ".rs" and "#[cfg(test)]" in t:
        t = t.split("#[cfg(test)]")[0]
    return t


files = [p for p in (ROOT / "crates").rglob("src/*.rs")] + [p for p in (ROOT / "src-tauri/src").glob("*.rs") if p.name != "tests.rs"]
files += [p for p in (ROOT / "src").rglob("*.ts*") if not p.name.endswith(".test.ts")]
for p in files:
    for u in URL.findall(shipped_text(p)):
        u = u.rstrip("/.")
        seen.add(u)
        if u not in ALLOWED:
            problems.append(f"{p.relative_to(ROOT)}: address not on the allow-list: {u}")
for p in (ROOT / "src").rglob("*.ts*"):
    if p.name.endswith(".test.ts"):
        continue
    for bad in ("fetch(", "XMLHttpRequest", "new WebSocket", "sendBeacon", "EventSource"):
        if bad in p.read_text(encoding="utf8"):
            problems.append(f"{p.relative_to(ROOT)}: network call {bad}")
conf = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text(encoding="utf8"))
csp = conf["app"]["security"]["csp"]
connect = re.search(r"connect-src ([^;]*)", csp).group(1).split()
if sorted(connect) != sorted(["ipc:", "http://ipc.localhost"]):
    problems.append(f"CSP connect-src allows more than the app itself: {connect}")
if "plugins" in conf and conf["plugins"]:
    problems.append(f"tauri.conf.json has plugins: {list(conf['plugins'])}")
import subprocess
tree = subprocess.run(["cargo", "tree", "--locked", "-p", "tekbrowser", "--target", "x86_64-pc-windows-msvc", "-e", "normal", "--prefix", "none", "--format", "{p}"],
                      cwd=ROOT, check=True, capture_output=True, text=True).stdout
linked = {l.split()[0] for l in tree.splitlines() if l.strip()}
for crate in ("tauri-plugin-updater", "tauri-plugin-http", "reqwest", "ureq", "hyper", "curl", "isahc", "attohttpc", "sentry", "posthog-rs"):
    if crate in linked:
        problems.append(f"the Windows build links {crate}")
print(f"Crates linked into the Windows app: {len(linked)}; none is an HTTP client, updater or telemetry library" if not any("links" in p for p in problems) else "")
print(f"Scanned {len(files)} source files. Web addresses found in shipped code: {', '.join(sorted(seen))}")
print(f"CSP connect-src: {' '.join(connect)}")
print("\n".join(problems) if problems else "RESULT: PASS - no address outside the allow-list, no network calls in the frame, no updater or HTTP client")
sys.exit(1 if problems else 0)
