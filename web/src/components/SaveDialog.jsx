import { useEffect, useState } from "react";
import { api } from "../api.js";
import { Button, Spinner, cx } from "./ui.jsx";
import { Check, Folder } from "./icons.jsx";

/**
 * Asked before every transfer: where should this camera's files go?
 * Recent folders are one tap; "Choose another folder…" opens the system picker.
 */
export default function SaveDialog({ camera, onConfirm, onCancel }) {
  const [places, setPlaces] = useState(null);
  const [selected, setSelected] = useState(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(null);

  useEffect(() => {
    api
      .settings()
      .then((p) => {
        setPlaces(p);
        setSelected(p.destination);
      })
      .catch((e) => setError(e.message));
  }, []);

  useEffect(() => {
    const esc = (e) => e.key === "Escape" && !busy && onCancel();
    document.addEventListener("keydown", esc);
    return () => document.removeEventListener("keydown", esc);
  }, [busy, onCancel]);

  const chooseOther = async () => {
    setBusy(true);
    setError(null);
    try {
      const next = await api.chooseDestination();
      setPlaces(next);
      if (!next.cancelled) setSelected(next.destination);
    } catch (e) {
      setError(e.message);
    } finally {
      setBusy(false);
    }
  };

  const confirm = async () => {
    setBusy(true);
    setError(null);
    try {
      if (selected !== places.destination) await api.setDestination(selected);
      await onConfirm();
    } catch (e) {
      setError(e.message);
      setBusy(false);
    }
  };

  const options = places ? places.recent : [];

  return (
    <div
      className="fixed inset-0 z-40 flex items-end justify-center bg-neutral-950/40 p-4 backdrop-blur-[2px] sm:items-center"
      role="dialog"
      aria-modal="true"
      aria-labelledby="save-title"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onCancel()}
    >
      <div className="w-full max-w-md overflow-hidden rounded-2xl border border-neutral-200 bg-white shadow-xl dark:border-neutral-800 dark:bg-neutral-900">
        <div className="px-5 pb-3 pt-5">
          <h2 id="save-title" className="text-[17px] font-semibold tracking-tight">Where should the files go?</h2>
          <p className="mt-1 text-[13px] text-neutral-500 dark:text-neutral-400">
            New files from {camera.model || camera.name} are copied here. Files already in the folder are skipped.
          </p>
        </div>

        <div className="max-h-72 overflow-y-auto px-2" role="radiogroup" aria-label="Save folder">
          {!places && !error && (
            <div className="flex justify-center py-6 text-neutral-400"><Spinner className="h-5 w-5" /></div>
          )}
          {options.map((o, i) => {
            const active = o.path === selected;
            return (
              <button
                key={o.path}
                role="radio"
                aria-checked={active}
                onClick={() => setSelected(o.path)}
                className={cx(
                  "flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left transition-colors",
                  active ? "bg-neutral-100 dark:bg-neutral-800" : "hover:bg-neutral-50 dark:hover:bg-neutral-800/60",
                )}
                title={o.path}
              >
                <Folder className="h-4 w-4 shrink-0 text-neutral-500" />
                <span className="min-w-0 flex-1">
                  <span className="flex items-baseline gap-2">
                    <span className="truncate text-[14px] font-medium">{o.path.split("/").filter(Boolean).pop()}</span>
                    <span className="shrink-0 text-[11px] text-neutral-400">
                      {i === 0 ? "Last used" : o.path === places.default ? "Default" : "Recent"}
                    </span>
                  </span>
                  <span className="block truncate font-mono text-[11.5px] text-neutral-500" style={{ direction: "rtl", textAlign: "left" }}>
                    {/* rtl keeps the END of a long path visible; the bdi stops it reordering */}
                    <bdi>{o.display}</bdi>
                  </span>
                </span>
                <span
                  className={cx(
                    "flex h-5 w-5 shrink-0 items-center justify-center rounded-full border",
                    active
                      ? "border-neutral-900 bg-neutral-900 text-white dark:border-white dark:bg-white dark:text-neutral-900"
                      : "border-neutral-300 dark:border-neutral-700",
                  )}
                >
                  {active && <Check className="h-3 w-3" />}
                </span>
              </button>
            );
          })}
          {places?.can_choose && (
            <button
              onClick={chooseOther}
              disabled={busy}
              className="mt-1 flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-[13px] font-medium hover:bg-neutral-50 disabled:opacity-50 dark:hover:bg-neutral-800/60"
            >
              <span className="flex h-4 w-4 shrink-0 items-center justify-center text-base leading-none">+</span>
              Choose another folder…
            </button>
          )}
        </div>

        {error && <p className="px-5 pt-2 text-[12px] text-red-600 dark:text-red-400" role="alert">{error}</p>}

        <div className="mt-3 flex justify-end gap-2 border-t border-neutral-100 bg-neutral-50 px-5 py-3 dark:border-neutral-800 dark:bg-neutral-950">
          <Button variant="ghost" onClick={onCancel} disabled={busy}>Cancel</Button>
          <Button onClick={confirm} loading={busy} disabled={!selected}>Start copying</Button>
        </div>
      </div>
    </div>
  );
}
