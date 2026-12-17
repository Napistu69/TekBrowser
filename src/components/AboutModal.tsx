import { GitBranch, Globe } from "lucide-react";
import { Modal } from "./Modal";
import type { AppInfo } from "../lib/types";

/** About: what TekBrowser is, the MIT licence in plain words, and the two links (they open in a TekBrowser tab). */
export function AboutModal({ info, onOpen, onClose }: { info: AppInfo | null; onOpen(url: string): void; onClose(): void }) {
  const github = info?.github ?? "https://github.com/Napistu69/TekBrowser";
  const overseer = info?.overseer ?? "https://overseer.ae";
  return (
    <Modal title="About" onClose={onClose}>
      <div className="about">
        <img src="/icon.png" alt="" className="about-icon" />
        <div className="brand brand-lg"><span className="tek">Tek</span><span className="browser">Browser</span></div>
        <span className="muted">Version {info?.version ?? "0.1.0"}</span>
        <p>A small web browser that does no tracking of its own. Bookmarks, history and cookies stay on this PC. Known trackers are blocked before they load.</p>
        <p>No account, no sync, no telemetry, no update check. TekBrowser only connects to the sites you open and the things those sites load.</p>
        <p className="small muted">Pages are shown by Microsoft's WebView2 component, which is part of Windows. The tracker list ({info?.trackerCount ?? "—"} hosts) was written for TekBrowser and is MIT licensed.</p>
        <p className="small muted">MIT licence: free to use, copy, change and share, including for money, as long as the licence notice stays with it. It comes with no warranty. © 2026 Napištu / TekTribe Ecosystem.</p>
        <div className="row-btns center">
          <button className="btn" onClick={() => onOpen(github)}><GitBranch className="icon" />GitHub</button>
          <button className="btn ghost" onClick={() => onOpen(overseer)}><Globe className="icon" />overseer.ae</button>
        </div>
        <p className="hint">{github} · {overseer}</p>
      </div>
    </Modal>
  );
}
