import { useState } from "react";
import { Search, ShieldCheck } from "lucide-react";
import type { Bookmark } from "../lib/types";

/** The start page is part of TekBrowser itself, so opening a new tab loads nothing from the internet. */
export function StartPage({ bookmarks, blocking, onGo }: { bookmarks: Bookmark[]; blocking: boolean; onGo(input: string): void }) {
  const [q, setQ] = useState("");
  return (
    <div className="start">
      <div className="brand brand-xl"><span className="tek">Tek</span><span className="browser">Browser</span></div>
      <form className="start-search glass" onSubmit={(e) => { e.preventDefault(); if (q.trim()) onGo(q); }}>
        <Search className="icon" />
        <input autoFocus type="text" spellCheck={false} placeholder="Search or type a web address" value={q} onChange={(e) => setQ(e.target.value)} />
      </form>
      <p className="hint center"><ShieldCheck className="icon inline" /> {blocking ? "Tracker blocking is on." : "Tracker blocking is off."} No account, no sync, no telemetry.</p>
      {bookmarks.length ? (
        <div className="start-marks">
          {bookmarks.slice(0, 24).map((b) => (
            <button key={b.url} className="start-mark glass" onClick={() => onGo(b.url)} title={b.url}>
              <span className="mark-letter">{(b.title || b.url.replace(/^https?:\/\/(www\.)?/, "")).charAt(0).toUpperCase()}</span>
              <span className="ellipsis small">{b.title || b.url}</span>
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}
