import { useEffect, useRef, useState } from "react";
import { api } from "../api.js";
import { Button, Card, cx } from "./ui.jsx";
import { Check, Chevron, Folder } from "./icons.jsx";

/** Where footage is saved: the current folder, Show in Finder, and a switcher. */
export default function SaveFolder({ disabled }) {
  const [places, setPlaces] = useState(null);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(null);
  const menu = useRef(null);

  useEffect(() => {
    api.settings().then(setPlaces).catch((e) => setError(e.message));
  }, []);

  useEffect(() => {
    if (!open) return undefined;
    const close = (e) => {
      if (menu.current && !menu.current.contains(e.target)) setOpen(false);
    };
    const esc = (e) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const run = async (fn) => {
    setBusy(true);
    setError(null);
    setOpen(false);
    try {
      const next = await fn();
      if (next?.destination) setPlaces(next);
    } catch (e) {
      setError(e.message);
    } finally {
      setBusy(false);
    }
  };

  if (!places) return null;

  return (
    <Card className="p-3 sm:p-4">
      <div className="flex items-center gap-3">
        <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-neutral-100 dark:bg-neutral-800">
          <Folder className="h-[18px] w-[18px]" />
        </span>
        <div className="min-w-0 flex-1">
          <div className="text-[12px] text-neutral-500 dark:text-neutral-400">Save to</div>
          <div className="truncate font-mono text-[13px]" title={places.destination}>
            {places.display}
          </div>
        </div>
        <Button variant="ghost" size="sm" onClick={() => run(() => api.reveal())} disabled={busy}>
          Show in Finder
        </Button>
        <div className="relative" ref={menu}>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => setOpen((o) => !o)}
            disabled={disabled || busy}
            aria-haspopup="menu"
            aria-expanded={open}
          >
            Change…
            <Chevron className={cx("-mr-1 h-3.5 w-3.5 transition-transform", open ? "-rotate-90" : "rotate-90")} />
          </Button>
          {open && (
            <div
              role="menu"
              className="absolute right-0 z-30 mt-1.5 w-72 overflow-hidden rounded-xl border border-neutral-200 bg-white py-1 shadow-lg dark:border-neutral-800 dark:bg-neutral-900"
            >
              <div className="px-3 pb-1 pt-2 text-[11px] font-medium uppercase tracking-wide text-neutral-400">
                Recent folders
              </div>
              {places.recent.map((r) => (
                <button
                  key={r.path}
                  role="menuitem"
                  onClick={() => run(() => api.setDestination(r.path))}
                  className="flex w-full items-center gap-2 px-3 py-2 text-left text-[13px] hover:bg-neutral-50 dark:hover:bg-neutral-800"
                  title={r.path}
                >
                  <span className="w-4 shrink-0">
                    {r.path === places.destination && <Check className="h-4 w-4" />}
                  </span>
                  <span className="truncate font-mono">{r.display}</span>
                </button>
              ))}
              <div className="my-1 border-t border-neutral-100 dark:border-neutral-800" />
              {places.can_choose && (
                <button
                  role="menuitem"
                  onClick={() => run(() => api.chooseDestination())}
                  className="flex w-full items-center gap-2 px-3 py-2 text-left text-[13px] font-medium hover:bg-neutral-50 dark:hover:bg-neutral-800"
                >
                  <span className="w-4 shrink-0" />
                  Choose another folder…
                </button>
              )}
              {places.destination !== places.default && (
                <button
                  role="menuitem"
                  onClick={() => run(() => api.setDestination(places.default))}
                  className="flex w-full items-center gap-2 px-3 py-2 text-left text-[13px] text-neutral-500 hover:bg-neutral-50 dark:hover:bg-neutral-800"
                >
                  <span className="w-4 shrink-0" />
                  Back to ~/Movies/OsmoRelay
                </button>
              )}
            </div>
          )}
        </div>
      </div>
      {error && <p className="mt-2 text-[12px] text-red-600 dark:text-red-400" role="alert">{error}</p>}
    </Card>
  );
}
