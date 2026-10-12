import { useEffect, useRef, useState } from "react";
import { Badge, cx } from "./ui.jsx";
import { Gear } from "./icons.jsx";

/** Header menu with the Beta switches. Phone receiving is off until turned on here. */
export default function Settings({ phoneEnabled, onPhoneChange, busy, version }) {
  const [open, setOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState(null);
  const box = useRef(null);

  useEffect(() => {
    if (!open) return undefined;
    const close = (e) => box.current && !box.current.contains(e.target) && setOpen(false);
    const esc = (e) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const toggle = async () => {
    setSaving(true);
    setError(null);
    try {
      await onPhoneChange(!phoneEnabled);
    } catch (e) {
      setError(e.message);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="relative" ref={box}>
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-label="Settings"
        className="flex h-9 w-9 items-center justify-center rounded-full text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
      >
        <Gear className="h-[18px] w-[18px]" />
      </button>
      {open && (
        <div
          role="dialog"
          aria-label="Settings"
          className="absolute right-0 z-40 mt-2 w-80 rounded-[22px] border border-neutral-200 bg-white p-4 shadow-[0_20px_50px_-20px_rgb(0_0_0/0.35)] dark:border-neutral-800 dark:bg-neutral-900"
        >
          <div className="mb-3 flex items-center gap-2">
            <span className="text-sm font-semibold">Settings</span>
            <Badge tone="amber">Beta</Badge>
          </div>
          <label className="flex cursor-pointer items-start gap-3 rounded-2xl bg-neutral-100 p-3 dark:bg-neutral-800">
            <span className="min-w-0 flex-1">
              <span className="block text-[14px] font-medium">Receive from phone</span>
              <span className="mt-0.5 block text-[12.5px] leading-snug text-neutral-500 dark:text-neutral-400">
                Lets the Offload iPhone or Android app, or any phone browser on this Wi-Fi, send clips here. Opens one
                port on your local network while it's on. For internal testing.
              </span>
            </span>
            <span className="relative mt-0.5 inline-flex shrink-0">
              <input
                type="checkbox"
                role="switch"
                className="peer sr-only"
                checked={phoneEnabled}
                disabled={saving || busy}
                onChange={toggle}
                aria-label="Receive from phone"
              />
              <span
                className={cx(
                  "h-6 w-10 rounded-full transition-colors peer-focus-visible:ring-2 peer-focus-visible:ring-neutral-400",
                  phoneEnabled ? "bg-rec" : "bg-neutral-300 dark:bg-neutral-600",
                )}
              />
              <span
                className={cx(
                  "absolute top-0.5 left-0.5 h-5 w-5 rounded-full bg-white shadow transition-transform",
                  phoneEnabled && "translate-x-4",
                )}
              />
            </span>
          </label>
          {busy && <p className="mt-2 text-[12px] text-neutral-500">Finish the current copy to change this.</p>}
          {error && <p className="mt-2 text-[12px] text-red-600 dark:text-red-400" role="alert">{error}</p>}
          {version && (
            <p className="mt-3 border-t border-neutral-100 pt-3 text-[12px] tabular-nums text-neutral-500 dark:border-neutral-800">
              Offload {version}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
