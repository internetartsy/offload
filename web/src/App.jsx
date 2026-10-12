import { useCallback, useEffect, useRef, useState } from "react";
import { api, boot } from "./api.js";
import CameraPicker from "./components/CameraPicker.jsx";
import OffloadView from "./components/OffloadView.jsx";
import SaveDialog from "./components/SaveDialog.jsx";
import { Button } from "./components/ui.jsx";
import { Moon, Phone, Power, Sun } from "./components/icons.jsx";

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
        OsmoRelay has stopped. You can close this window.
      </div>
    );
  }

  const showOffload =
    offload.phase !== "idle" && !leaving && !(dismissed && TERMINAL.has(offload.phase));
  const busy = offload.phase !== "idle" && !TERMINAL.has(offload.phase);

  return (
    <div className="flex min-h-full flex-col">
      <header className="sticky top-0 z-20 border-b border-neutral-200/80 bg-neutral-50/80 backdrop-blur dark:border-neutral-800/80 dark:bg-neutral-950/80">
        <div className="mx-auto flex h-14 max-w-3xl items-center gap-3 px-4">
          <div className="flex items-center gap-2">
            <span className="flex h-6 w-6 items-center justify-center rounded-md bg-neutral-900 text-[11px] font-bold text-white dark:bg-white dark:text-neutral-900">
              O
            </span>
            <span className="text-[15px] font-semibold tracking-tight">OsmoRelay</span>
          </div>
          <span className="rounded-full border border-neutral-200 px-2 py-0.5 text-[11px] font-medium text-neutral-500 dark:border-neutral-800">
            Live test
          </span>
          <div className="flex-1" />
          <a
            href="/classic"
            className="hidden items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-[13px] font-medium text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 sm:inline-flex dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
          >
            <Phone className="h-4 w-4" />
            Phone upload
          </a>
          <Button variant="ghost" size="sm" onClick={() => setDark((d) => !d)} aria-label="Toggle dark mode" className="w-8 px-0">
            {dark ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
          </Button>
          {boot.allow_shutdown && (
            <Button variant="ghost" size="sm" onClick={stopReceiver} aria-label="Stop receiver" className="w-8 px-0" id="stop">
              <Power className="h-4 w-4" />
            </Button>
          )}
        </div>
      </header>

      <main className="mx-auto w-full max-w-3xl flex-1 px-4 py-8 sm:py-12">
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
            {asking && (
              <SaveDialog camera={asking} onConfirm={() => start(asking)} onCancel={() => setAsking(null)} />
            )}
          </>
        )}
      </main>

      <footer className="mx-auto w-full max-w-3xl px-4 pb-6 text-[12px] text-neutral-400">
        Files are only read from the camera, never changed or deleted.
        {capabilities?.destination && <> New files land in <code className="font-mono">{capabilities.destination}</code>.</>}
      </footer>
    </div>
  );
}
