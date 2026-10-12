import { useMemo, useState } from "react";
import { api } from "../api.js";
import { bytes } from "../format.js";
import { Badge, Card, Progress, cx } from "./ui.jsx";

const FILTERS = [
  ["all", "All"],
  ["new", "New"],
  ["done", "Copied"],
  ["skipped", "Already here"],
];

const STATUS = {
  queued: ["Waiting", "neutral"],
  copying: ["Copying", "blue"],
  done: ["Copied", "green"],
  skipped: ["Already here", "neutral"],
  error: ["Failed", "red"],
};

// Resolution and frame rate come from the camera's own file list. Colour
// profile (Normal / D-Log …) is not in it, so it is not offered as a filter.
function formatOf(f) {
  return [f.resolution_label, f.fps ? `${f.fps} fps` : null].filter(Boolean).join(" · ");
}

function facetValues(files, key, order) {
  const values = [...new Set(files.map((f) => f[key]).filter((v) => v != null))];
  return values.sort(order);
}

const RES_ORDER = ["4K", "3K", "2.7K", "1080p"];
const byResolution = (a, b) =>
  (RES_ORDER.indexOf(a) + 1 || 99) - (RES_ORDER.indexOf(b) + 1 || 99) || String(a).localeCompare(String(b));

export default function FileList({ files }) {
  const [filter, setFilter] = useState("all");
  const [resolution, setResolution] = useState(null);
  const [fps, setFps] = useState(null);
  const resolutions = useMemo(() => facetValues(files, "resolution_label", byResolution), [files]);
  const rates = useMemo(() => facetValues(files, "fps", (a, b) => a - b), [files]);
  const counts = useMemo(
    () => ({
      all: files.length,
      new: files.filter((f) => f.status !== "skipped").length,
      done: files.filter((f) => f.status === "done").length,
      skipped: files.filter((f) => f.status === "skipped").length,
    }),
    [files],
  );
  const shown = files.filter(
    (f) =>
      (filter === "all" ? true : filter === "new" ? f.status !== "skipped" : f.status === filter) &&
      (resolution == null || f.resolution_label === resolution) &&
      (fps == null || f.fps === fps),
  );

  return (
    <Card className="overflow-hidden">
      <div className="flex items-center gap-1 overflow-x-auto border-b border-neutral-100 px-2 py-1.5 dark:border-neutral-800">
        {FILTERS.map(([key, label]) => (
          <button
            key={key}
            onClick={() => setFilter(key)}
            className={cx(
              "whitespace-nowrap rounded-md px-2.5 py-1 text-[13px] font-medium transition-colors",
              filter === key
                ? "bg-neutral-100 text-neutral-900 dark:bg-neutral-800 dark:text-neutral-100"
                : "text-neutral-500 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100",
            )}
          >
            {label}
            <span className="ml-1.5 tabular-nums text-neutral-400">{counts[key]}</span>
          </button>
        ))}
      </div>
      {(resolutions.length > 0 || rates.length > 0) && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5 border-b border-neutral-100 px-3 py-2 dark:border-neutral-800">
          <Facet label="Resolution" values={resolutions} value={resolution} onChange={setResolution} />
          <Facet label="Frame rate" values={rates} value={fps} onChange={setFps} format={(v) => `${v} fps`} />
        </div>
      )}
      <ul className="max-h-[360px] divide-y divide-neutral-100 overflow-y-auto dark:divide-neutral-800">
        {shown.length === 0 && (
          <li className="px-4 py-8 text-center text-[13px] text-neutral-500">Nothing here.</li>
        )}
        {shown.map((f) => {
          const [label, tone] = STATUS[f.status] || STATUS.queued;
          const pct = f.size ? (f.received / f.size) * 100 : 0;
          return (
            <li key={`${f.storage}:${f.path}`} className="px-4 py-2.5">
              <div className="flex items-center gap-3">
                <span
                  className={cx(
                    "w-10 shrink-0 rounded-md py-0.5 text-center font-mono text-[10px] font-medium uppercase",
                    f.kind === "video"
                      ? "bg-neutral-900 text-white dark:bg-white dark:text-neutral-900"
                      : "bg-neutral-100 text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300",
                  )}
                >
                  {f.ext || "file"}
                </span>
                <span className="min-w-0 flex-1 truncate font-mono text-[12.5px]" title={f.path}>
                  {f.name}
                </span>
                {formatOf(f) && (
                  <span className="hidden whitespace-nowrap text-[12px] tabular-nums text-neutral-500 md:block">
                    {formatOf(f)}
                  </span>
                )}
                <span className="hidden w-20 text-right text-[12px] tabular-nums text-neutral-500 sm:block">
                  {bytes(f.size)}
                </span>
                <Badge tone={tone} className="w-[88px] justify-center">{label}</Badge>
                {f.local && (f.status === "done" || f.status === "skipped") ? (
                  <button
                    onClick={() => api.reveal(f.local).catch(() => {})}
                    className="w-10 shrink-0 text-right text-[12px] font-medium text-neutral-500 hover:text-neutral-900 dark:hover:text-neutral-100"
                    title="Show in Finder"
                  >
                    Show
                  </button>
                ) : (
                  <span className="w-10 shrink-0" />
                )}
              </div>
              {f.status === "copying" && <Progress value={pct} className="mt-2" />}
              {f.error && <div className="mt-1 text-[12px] text-red-600 dark:text-red-400">{f.error}</div>}
            </li>
          );
        })}
      </ul>
    </Card>
  );
}

function Facet({ label, values, value, onChange, format = (v) => v }) {
  if (values.length === 0) return null;
  const chip = (active) =>
    cx(
      "rounded-md border px-2 py-0.5 text-[12px] font-medium tabular-nums transition-colors",
      active
        ? "border-neutral-900 bg-neutral-900 text-white dark:border-white dark:bg-white dark:text-neutral-900"
        : "border-neutral-200 text-neutral-600 hover:border-neutral-400 dark:border-neutral-800 dark:text-neutral-400 dark:hover:border-neutral-600",
    );
  return (
    <div className="flex items-center gap-1.5" role="group" aria-label={label}>
      <span className="mr-0.5 text-[12px] text-neutral-400">{label}</span>
      <button className={chip(value == null)} onClick={() => onChange(null)} aria-pressed={value == null}>
        Any
      </button>
      {values.map((v) => (
        <button key={v} className={chip(value === v)} onClick={() => onChange(value === v ? null : v)} aria-pressed={value === v}>
          {format(v)}
        </button>
      ))}
    </div>
  );
}
