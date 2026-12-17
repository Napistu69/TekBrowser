#!/usr/bin/env python3
"""Package the cross-built Windows app the same way the other TekTribe Tauri tools are packaged:
installer, portable zip (with portable.flag, docs and licences) and SHA256SUMS. Never overwrites."""
import hashlib, json, pathlib, shutil, sys, zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
T = ROOT / "target/x86_64-pc-windows-msvc/release"
tool = "TekBrowser"
v = json.loads((ROOT / "package.json").read_text())["version"]
conf = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text())
assert conf["version"] == v, (conf["version"], v)
out = ROOT / "release" / f"{tool}-{v}"
if out.exists():
    sys.exit(f"refusing to overwrite {out}")
out.mkdir(parents=True)
setup = T / "bundle/nsis" / f"{tool}_{v}_x64-setup.exe"
shutil.copy2(setup, out / setup.name)
d = f"{tool}-{v}-windows-portable"
stage = out / "_stage" / d
stage.mkdir(parents=True)
shutil.copy2(T / f"{tool}.exe", stage / f"{tool}.exe")
for f in ["README.md", "LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md", "CHANGELOG.md"]:
    shutil.copy2(ROOT / f, stage / f)
(stage / "portable.flag").write_text("TekBrowser keeps all its data in TekBrowser-data next to this file.\n")
with zipfile.ZipFile(out / f"{d}.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for p in sorted(stage.rglob("*")):
        z.write(p, p.relative_to(stage.parent).as_posix())
shutil.rmtree(out / "_stage")
lines = [f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}" for p in sorted(out.iterdir(), key=lambda p: p.name)]
(out / f"{tool}-{v}-SHA256SUMS.txt").write_text("\n".join(lines) + "\n", encoding="ascii")
print(out)
print("\n".join(lines))
