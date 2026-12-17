import { useEffect, useState } from "react";
import { Trash2, FolderOpen, Eraser } from "lucide-react";
import { Modal } from "./Modal";
import { api, errText } from "../lib/api";
import type { Bookmark, DownloadView, Visit } from "../lib/types";

const when = (secs: number) => new Date(secs * 1000).toLocaleString();

export function BookmarksPanel({ list, onOpen, onRemove, onClose }: { list: Bookmark[]; onOpen(u: string): void; onRemove(u: string): void; onClose(): void }) {
  return (
    <Modal title="Bookmarks" onClose={onClose} wide>
      {list.length === 0 ? <p className="hint">No bookmarks yet. Press the star in the address bar to add the page you are on.</p> : (
        <ul className="list">
          {list.map((b) => (
            <li key={b.url}>
              <button className="list-main" onClick={() => onOpen(b.url)} title={b.url}><span className="ellipsis">{b.title || b.url}</span><span className="ellipsis muted small">{b.url}</span></button>
              <button className="icon-btn ghost tiny" aria-label="Remove bookmark" title="Remove" onClick={() => onRemove(b.url)}><Trash2 className="icon" /></button>
            </li>
          ))}
        </ul>
      )}
    </Modal>
  );
}

export function HistoryPanel({ onOpen, onClose, toast }: { onOpen(u: string): void; onClose(): void; toast(t: string): void }) {
  const [list, setList] = useState<Visit[] | null>(null);
  const [q, setQ] = useState("");
  useEffect(() => { api.history().then(setList).catch((e) => toast(errText(e))); }, []);
  const shown = (list ?? []).filter((v) => !q || (v.title + " " + v.url).toLowerCase().includes(q.toLowerCase())).slice(0, 500);
  return (
    <Modal title="History" onClose={onClose} wide>
      <div className="scene-row">
        <input type="text" placeholder="Search history" value={q} onChange={(e) => setQ(e.target.value)} />
        <button className="btn ghost small" onClick={async () => { await api.clearHistory().catch((e) => toast(errText(e))); setList([]); toast("History cleared."); }}><Eraser className="icon" />Clear history</button>
      </div>
      {list && list.length === 0 ? <p className="hint">History is empty.</p> : null}
      <ul className="list">
        {shown.map((v, i) => (
          <li key={v.url + i}>
            <button className="list-main" onClick={() => onOpen(v.url)} title={v.url}><span className="ellipsis">{v.title || v.url}</span><span className="ellipsis muted small">{when(v.visited)} · {v.url}</span></button>
          </li>
        ))}
      </ul>
      <p className="hint">History is kept only on this PC and never sent anywhere.</p>
    </Modal>
  );
}

export function DownloadsPanel({ list, onClose, toast }: { list: DownloadView[]; onClose(): void; toast(t: string): void }) {
  return (
    <Modal title="Downloads" onClose={onClose} wide>
      <div className="row-btns"><button className="btn ghost small" onClick={() => api.showInFolder().catch((e) => toast(errText(e)))}><FolderOpen className="icon" />Open Downloads folder</button></div>
      {list.length === 0 ? <p className="hint">Nothing downloaded since TekBrowser started.</p> : (
        <ul className="list">
          {list.map((d) => (
            <li key={d.id}>
              <div className="list-main"><span className="ellipsis">{d.name}</span><span className={"ellipsis small " + (d.state === "failed" ? "danger" : "muted")}>{d.state === "running" ? "Downloading…" : d.state === "done" ? "Done" : "Failed"} · {d.path}</span></div>
              {d.state === "done" ? <button className="icon-btn ghost tiny" aria-label="Show in folder" title="Show in folder" onClick={() => api.showInFolder(d.path).catch((e) => toast(errText(e)))}><FolderOpen className="icon" /></button> : null}
            </li>
          ))}
        </ul>
      )}
    </Modal>
  );
}
