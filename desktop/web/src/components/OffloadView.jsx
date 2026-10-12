import { useState } from "react";
import { api } from "../api.js";
import { bytes, duration, rate } from "../format.js";
import FileList from "./FileList.jsx";
import Stepper from "./Stepper.jsx";
import { Badge, Button, Card, CopyField, Progress, cx } from "./ui.jsx";
import { ArrowLeft, Camera, Folder } from "./icons.jsx";

const PHASE_TITLE = {
  starting: "Starting…",
  pairing: "Pairing with your camera",
  approve: "Check your camera",
  joining: "Joining the camera's Wi-Fi",
  manual_join: "One step for you",
  listing: "Reading the card",
  choosing: "Choose what to download",
  copying: "Copying",
  done: "All done",
  error: "That didn't work",
  cancelled: "Stopped",
};

// Before any file moves, backing out is free: nothing is half-copied yet.
const CONNECT_PHASES = new Set(["starting", "pairing", "approve", "joining", "manual_join", "listing", "choosing"]);

export default function OffloadView({ state, onCancel, onReset, onBack, cancelling }) {
  const { phase, camera, steps, files, totals, wifi } = state;
  const finished = ["done", "error", "cancelled"].includes(phase);
  const copying = phase === "copying";
  const pct = totals.bytes ? (totals.received / totals.bytes) * 100 : 0;
  const elapsed = (state.finished_at || Date.now() / 1000) - state.started_at;
  const eta = totals.rate > 0 ? (totals.bytes - totals.received) / totals.rate : NaN;

  return (
    <div className="space-y-4">
      <Card className="p-5">
        <div className="flex items-start gap-3">
          {CONNECT_PHASES.has(phase) ? (
            <Button
              variant="ghost"
              size="md"
              onClick={onBack}
              className="h-10 w-10 shrink-0 px-0"
              aria-label="Back to camera list"
              title="Back to camera list"
            >
              <ArrowLeft className="h-5 w-5" />
            </Button>
          ) : (
            <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-neutral-100 dark:bg-neutral-800">
              <Camera className="h-5 w-5" />
            </span>
          )}
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-[17px] font-semibold tracking-tight">{PHASE_TITLE[phase] || phase}</h2>
              {phase === "done" && <Badge tone="green">Finished</Badge>}
              {phase === "error" && <Badge tone="red">Error</Badge>}
            </div>
            <div className="mt-0.5 truncate text-[13px] text-neutral-500 dark:text-neutral-400">
              {camera.model}
              {camera.name && camera.name !== camera.model ? ` · ${camera.name}` : ""}
            </div>
          </div>
          {!finished ? (
            <Button variant="secondary" size="sm" onClick={onCancel} loading={cancelling}>
              Cancel
            </Button>
          ) : (
            <Button size="sm" onClick={onReset}>
              {phase === "done" ? "Done" : "Start over"}
            </Button>
          )}
        </div>

        {phase === "approve" && <ApproveCallout />}
        {phase === "manual_join" && wifi.password && <ManualJoin wifi={wifi} />}

        <div className="mt-5 border-t border-neutral-100 pt-5 dark:border-neutral-800">
          <Stepper steps={steps} />
        </div>

        {(copying || (finished && totals.files > 0)) && (
          <div className="mt-5 rounded-lg border border-neutral-100 bg-neutral-50 p-4 dark:border-neutral-800 dark:bg-neutral-950">
            <div className="flex items-baseline justify-between gap-3">
              <div className="text-sm font-medium tabular-nums">
                {totals.copied} of {totals.new} chosen files
                {totals.skipped > 0 && (
                  <span className="font-normal text-neutral-500"> · {totals.skipped} already here</span>
                )}
                {totals.stopped > 0 && (
                  <span className="font-normal text-neutral-500"> · {totals.stopped} stopped</span>
                )}
              </div>
              <div className="text-[13px] tabular-nums text-neutral-500">
                {bytes(totals.received)} / {bytes(totals.bytes)}
              </div>
            </div>
            <Progress
              value={pct}
              className="mt-3"
              tone={phase === "done" ? "green" : phase === "error" ? "red" : "neutral"}
            />
            <div className="mt-2 flex justify-between text-[12px] tabular-nums text-neutral-500">
              <span>{copying ? rate(totals.rate) : `Took ${duration(elapsed)}`}</span>
              <span>{copying ? `${duration(eta)} left` : totals.failed ? `${totals.failed} failed` : ""}</span>
            </div>
          </div>
        )}

        {phase === "done" && <Destination path={state.destination} />}
        {phase === "error" && state.error && <ErrorHelp error={state.error} />}
      </Card>

      {files.length > 0 && <FileList files={files} phase={phase} />}
      <TechLog lines={state.log} />
    </div>
  );
}

function ApproveCallout() {
  return (
    <div className="mt-4 flex items-center gap-4 rounded-lg border border-neutral-900 bg-neutral-900 p-4 text-white dark:border-white dark:bg-white dark:text-neutral-900">
      <div className="relative flex h-12 w-9 shrink-0 items-center justify-center rounded-md border-2 border-current">
        <span className="text-lg font-semibold">✓</span>
        <span className="absolute -inset-1 animate-ping rounded-md border border-current opacity-30" />
      </div>
      <div>
        <div className="text-[15px] font-semibold">Tap ✓ on the camera's screen</div>
        <div className="mt-0.5 text-[13px] opacity-75">
          It asks once whether to trust this computer. Next time it connects without asking.
        </div>
      </div>
    </div>
  );
}

function ManualJoin({ wifi }) {
  return (
    <div className="mt-4 rounded-lg border border-amber-200 bg-amber-50/60 p-4 dark:border-amber-500/20 dark:bg-amber-500/5">
      <div className="text-sm font-medium text-amber-900 dark:text-amber-200">
        Join this network from the Wi-Fi menu. Offload carries on by itself once you're connected.
      </div>
      <div className="mt-3 grid gap-3 sm:grid-cols-2">
        <CopyField label="Network" value={wifi.ssid} />
        <CopyField label="Password" value={wifi.password} secret />
      </div>
    </div>
  );
}

function Destination({ path }) {
  return (
    <div className="mt-4 flex items-center gap-3 rounded-lg border border-neutral-100 py-1.5 pl-3 pr-1.5 dark:border-neutral-800">
      <Folder className="h-4 w-4 shrink-0 text-neutral-500" />
      <code className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-neutral-600 dark:text-neutral-300" title={path}>
        {path}
      </code>
      <Button variant="secondary" size="sm" onClick={() => api.reveal(path).catch(() => {})}>
        Show in Finder
      </Button>
    </div>
  );
}

function ErrorHelp({ error }) {
  const tips = [
    "Keep the camera awake and within a metre or two.",
    "If another phone has the camera open in DJI Mimo, close it there.",
    "Turn the camera off and on, then connect again; finished files are not copied twice.",
  ];
  return (
    <div className="mt-4 rounded-lg border border-red-200 bg-red-50/60 p-4 dark:border-red-500/20 dark:bg-red-500/5">
      <div className="text-sm font-medium text-red-800 dark:text-red-300">{error}</div>
      <ul className="mt-2 list-disc space-y-1 pl-5 text-[13px] text-red-900/80 dark:text-red-200/80">
        {tips.map((t) => <li key={t}>{t}</li>)}
      </ul>
    </div>
  );
}

function TechLog({ lines }) {
  const [open, setOpen] = useState(false);
  const [copied, setCopied] = useState(false);
  if (!lines?.length) return null;
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(lines.join("\n"));
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      /* clipboard blocked; the text is selectable */
    }
  };
  return (
    <div>
      <div className="flex items-center justify-between">
        <button
          onClick={() => setOpen((o) => !o)}
          className="text-[13px] font-medium text-neutral-500 hover:text-neutral-900 dark:hover:text-neutral-100"
          aria-expanded={open}
        >
          {open ? "Hide" : "Show"} technical log
        </button>
        {open && (
          <button onClick={copy} className="text-[12px] text-neutral-500 hover:text-neutral-900 dark:hover:text-neutral-100">
            {copied ? "Copied" : "Copy log"}
          </button>
        )}
      </div>
      {open && (
        <pre
          className={cx(
            "mt-2 max-h-64 overflow-auto rounded-lg border border-neutral-200 bg-white p-3 font-mono text-[11.5px] leading-relaxed text-neutral-600",
            "dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-400",
          )}
        >
          {lines.join("\n")}
        </pre>
      )}
    </div>
  );
}
