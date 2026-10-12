import { useCallback, useEffect, useRef, useState } from "react";
import { api, boot } from "./api.js";
import CameraPicker from "./components/CameraPicker.jsx";
import OffloadView from "./components/OffloadView.jsx";
import SaveDialog from "./components/SaveDialog.jsx";
import Settings from "./components/Settings.jsx";
import PhonePanel from "./components/PhonePanel.jsx";
import { Button } from "./components/ui.jsx";
import { Moon, Power, Sun } from "./components/icons.jsx";

const TERMINAL = new Set(["done", "error", "cancelled"]);

function useTheme() {
  const [dark, setDark] = useState(() => {
    try {
      const saved = localStorage.getItem("osmo-theme");
      if (saved) return saved === "dark";
    } catch {
      /* storage blocked */
    }
    return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
  });
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    try {
      localStorage.setItem("osmo-theme", dark ? "dark" : "light");
    } catch {
      /* storage blocked */
    }
  }, [dark]);
  return [dark, setDark];
}

export default function App() {
  const [dark, setDark] = useTheme();
  const [capabilities, setCapabilities] = useState(null);
  const [offload, setOffload] = useState({ phase: "idle" });
  const [dismissed, setDismissed] = useState(false);
  const [error, setError] = useState(null);
  const [cancelling, setCancelling] = useState(false);
  const [stopped, setStopped] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const timer = useRef(null);

  const poll = useCallback(async () => {
    try {
      const state = await api.offload();
      setOffload(state);
      setError(null);
      return state;
    } catch (e) {
      setError(e.status === 401 ? "This page needs the link with its token. Reopen it from the app." : e.message);
      return null;
    }
  }, []);

  useEffect(() => {
    api.capabilities().then(setCapabilities).catch(() => setCapabilities({ bluetooth: false, demo: true }));
    poll();
  }, [poll]);

  // Beta: receive from phone. Off unless switched on in Settings.
  const [phoneEnabled, setPhoneEnabled] = useState(false);
  useEffect(() => {
    api.phone().then((p) => setPhoneEnabled(Boolean(p.enabled))).catch(() => {});
  }, []);
  const changePhone = async (enabled) => {
    const p = await api.setPhone(enabled);
    setPhoneEnabled(Boolean(p.enabled));
  };

  useEffect(() => {
    const running = offload.phase !== "idle" && !TERMINAL.has(offload.phase);
    clearTimeout(timer.current);
    if (running) timer.current = setTimeout(poll, 800);
    return () => clearTimeout(timer.current);
  }, [offload, poll]);

  // Every real transfer starts by asking where to save. The demo camera's fake
  // files always go to their own demo folder, so it skips the question.
  const [asking, setAsking] = useState(null);

  const start = async (cam) => {
    setError(null);
    setDismissed(false);
    setLeaving(false);
    setAsking(null);
    try {
      setOffload(await api.start({ id: cam.id, name: cam.name, model: cam.model }));
    } catch (e) {
      setError(e.message);
    }
  };

  const connect = (cam) => (cam.demo ? start(cam) : setAsking(cam));

  const cancel = async () => {
    setCancelling(true);
    try {
      await api.cancel();
      await poll();
    } catch (e) {
      setError(e.message);
    } finally {
      setCancelling(false);
    }
  };

  // Back from a connect step: show the camera list at once and let the job
  // wind down behind it; Connect stays disabled until it has.
  const back = async () => {
    setLeaving(true);
    try {
      await api.cancel();
    } catch {
      /* already finished */
    }
    poll();
  };

  const stopReceiver = async () => {
    try {
      await api.shutdown();
    } finally {
      setStopped(true);
    }
  };

  if (stopped) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-neutral-500">
        Offload has stopped. You can close this window.
      </div>
    );
  }

  const showOffload =
    offload.phase !== "idle" && !leaving && !(dismissed && TERMINAL.has(offload.phase));
  const busy = offload.phase !== "idle" && !TERMINAL.has(offload.phase);

  return (
    <div className="relative flex min-h-full flex-col">
      <div className="hero-sky pointer-events-none absolute inset-x-0 top-0 h-[620px]" aria-hidden="true" />
      <header className="sticky top-3 z-20 px-4">
        <div className="mx-auto flex h-14 max-w-3xl items-center gap-2 rounded-[18px] bg-white/90 px-3 shadow-[0_1px_0_rgb(0_0_0/0.06),0_12px_32px_-14px_rgb(0_0_0/0.3)] backdrop-blur dark:bg-neutral-900/90">
          <div className="flex items-center gap-2.5 pl-1">
            <span className="relative h-7 w-7 rounded-lg bg-neutral-900 dark:bg-white" aria-hidden="true">
              <span className="absolute right-1.5 top-1.5 h-2 w-2 rounded-full bg-rec" />
            </span>
            <span className="text-[16px] font-semibold tracking-tight">Offload</span>
          </div>
          {phoneEnabled && (
            <span className="rounded-full bg-amber-50 px-2 py-0.5 text-[11px] font-medium text-amber-800 dark:bg-amber-500/10 dark:text-amber-300">
              Phone beta on
            </span>
          )}
          <div className="flex-1" />
          <Settings phoneEnabled={phoneEnabled} onPhoneChange={changePhone} busy={busy} version={capabilities?.version} />
          <Button variant="ghost" size="sm" onClick={() => setDark((d) => !d)} aria-label="Toggle dark mode" className="w-9 px-0">
            {dark ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
          </Button>
          {boot.allow_shutdown && (
            <Button variant="ghost" size="sm" onClick={stopReceiver} aria-label="Quit Offload" className="w-9 px-0" id="stop">
              <Power className="h-4 w-4" />
            </Button>
          )}
        </div>
      </header>

      <main className="relative mx-auto w-full max-w-3xl flex-1 px-4 py-8 sm:py-12">
        {error && (
          <div className="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-[13px] text-red-700 dark:border-red-500/20 dark:bg-red-500/10 dark:text-red-300" role="alert">
            {error}
          </div>
        )}
        {showOffload ? (
          <OffloadView
            state={offload}
            onCancel={cancel}
            onBack={back}
            onReset={() => setDismissed(true)}
            cancelling={cancelling}
          />
        ) : (
          <>
            {leaving && busy && (
              <div className="mb-4 text-center text-[13px] text-neutral-500" role="status">
                Stopping the last connection…
              </div>
            )}
            <CameraPicker capabilities={capabilities} onConnect={connect} busy={busy} />
            {phoneEnabled && <div className="mt-6"><PhonePanel /></div>}
            {asking && (
              <SaveDialog camera={asking} onConfirm={() => start(asking)} onCancel={() => setAsking(null)} />
            )}
          </>
        )}
      </main>

      <footer className="relative mx-auto w-full max-w-3xl px-4 pb-6 text-[12px] text-neutral-400">
        Files are only read from the camera, never changed or deleted.
        {capabilities?.destination && <> New files land in <code className="font-mono">{capabilities.destination}</code>.</>}
      </footer>
    </div>
  );
}
