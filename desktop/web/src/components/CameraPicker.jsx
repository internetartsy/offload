import { useState } from "react";
import { api } from "../api.js";
import { signal } from "../format.js";
import { Badge, Button, Card, SignalBars, cx } from "./ui.jsx";
import { Bluetooth, Camera, Chevron } from "./icons.jsx";
import SaveFolder from "./SaveFolder.jsx";

export default function CameraPicker({ capabilities, onConnect, busy }) {
  const [scanning, setScanning] = useState(false);
  const [cameras, setCameras] = useState(null);
  const [error, setError] = useState(null);

  const scan = async () => {
    setScanning(true);
    setError(null);
    try {
      const res = await api.scan(6);
      setCameras(res.cameras);
      if (res.error) setError(res.error);
    } catch (e) {
      setError(e.retryAfter ? `${e.message}. Try again in ${Math.ceil(e.retryAfter)}s.` : e.message);
    } finally {
      setScanning(false);
    }
  };

  const real = (cameras || []).filter((c) => !c.demo);
  const demo = (cameras || []).filter((c) => c.demo);
  const bluetooth = capabilities?.bluetooth;

  return (
    <div className="space-y-6">
      <section className="pt-2 text-center">
        <div className="relative mx-auto mb-6 flex h-16 w-16 items-center justify-center">
          {scanning && (
            <>
              <span className="absolute inset-0 rounded-full bg-neutral-900/10 animate-pulse-ring dark:bg-white/10" />
              <span className="absolute inset-0 rounded-full bg-neutral-900/10 animate-pulse-ring [animation-delay:0.8s] dark:bg-white/10" />
            </>
          )}
          <span className="relative flex h-16 w-16 items-center justify-center rounded-2xl border border-neutral-200 bg-white shadow-sm dark:border-neutral-800 dark:bg-neutral-900">
            <Camera className="h-7 w-7" />
          </span>
        </div>
        <h1 className="text-balance text-[26px] font-semibold tracking-tight sm:text-3xl">Bring your footage home</h1>
        <p className="mx-auto mt-2 max-w-md text-pretty text-[15px] leading-relaxed text-neutral-500 dark:text-neutral-400">
          Switch on your camera and keep it close. Clips copy straight to this computer over the camera's own
          Wi-Fi: no cable, no phone, no cloud.
        </p>
        <div className="mt-6 flex justify-center">
          <Button size="lg" onClick={scan} loading={scanning} disabled={busy}>
            <Bluetooth className="h-[18px] w-[18px]" />
            {cameras ? "Search again" : "Find my camera"}
          </Button>
        </div>
      </section>

      {bluetooth === false && (
        <div className="rounded-xl border border-amber-200 bg-amber-50 p-4 text-[13px] leading-relaxed text-amber-900 dark:border-amber-500/20 dark:bg-amber-500/5 dark:text-amber-200">
          <strong className="font-semibold">Bluetooth is off in this build.</strong> macOS only lets the packaged
          OsmoRelay.app use Bluetooth, so a real camera won't appear when running from source. The demo camera
          runs the full flow.
        </div>
      )}

      {error && bluetooth !== false && (
        <p className="text-center text-[13px] text-red-600 dark:text-red-400" role="alert">{error}</p>
      )}

      {cameras && (
        <Card className="divide-y divide-neutral-100 overflow-hidden dark:divide-neutral-800">
          <div className="flex items-center justify-between px-4 py-2.5">
            <span className="text-[12px] font-medium uppercase tracking-wide text-neutral-500">Nearby</span>
            <span className="text-[12px] text-neutral-400">
              {real.length} camera{real.length === 1 ? "" : "s"} found
            </span>
          </div>
          {real.length === 0 && (
            <div className="px-4 py-6 text-center text-[13px] text-neutral-500 dark:text-neutral-400">
              No camera yet. Turn it on, wake the screen, and search again.
            </div>
          )}
          {[...real, ...demo].map((cam) => (
            <CameraRow key={cam.id} cam={cam} onConnect={() => onConnect(cam)} disabled={busy || !cam.supported} />
          ))}
        </Card>
      )}

      <SaveFolder disabled={busy} />
      <HowItWorks />
    </div>
  );
}

function CameraRow({ cam, onConnect, disabled }) {
  return (
    <div className="flex items-center gap-3 px-4 py-3">
      <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-neutral-100 dark:bg-neutral-800">
        <Camera className="h-[18px] w-[18px]" />
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate text-sm font-medium">{cam.model || cam.name}</span>
          {cam.demo ? (
            <Badge tone="blue">Simulated</Badge>
          ) : cam.supported ? (
            cam.verified ? <Badge tone="green">Tested</Badge> : <Badge tone="amber">Untested</Badge>
          ) : (
            <Badge tone="red">Not supported</Badge>
          )}
        </div>
        <div className="mt-0.5 truncate text-[12px] text-neutral-500 dark:text-neutral-400">
          {cam.demo ? "Built-in stand-in for trying the flow" : cam.name}
        </div>
      </div>
      {!cam.demo && <SignalBars level={signal(cam.rssi)} />}
      <Button variant={cam.demo ? "secondary" : "primary"} size="sm" onClick={onConnect} disabled={disabled}>
        Connect
        <Chevron className="-mr-1 h-3.5 w-3.5" />
      </Button>
    </div>
  );
}

function HowItWorks() {
  const steps = [
    ["Pair", "Approve once on the camera's screen."],
    ["Join", "This computer joins the camera's Wi-Fi."],
    ["Copy", "New clips land in your save folder, full quality."],
  ];
  return (
    <div className="grid gap-px overflow-hidden rounded-xl border border-neutral-200 bg-neutral-200 sm:grid-cols-3 dark:border-neutral-800 dark:bg-neutral-800">
      {steps.map(([title, text], i) => (
        <div key={title} className="bg-white p-4 dark:bg-neutral-900">
          <div className="flex items-center gap-2">
            <span className="flex h-5 w-5 items-center justify-center rounded-full bg-neutral-900 text-[11px] font-semibold text-white dark:bg-white dark:text-neutral-900">
              {i + 1}
            </span>
            <span className="text-sm font-medium">{title}</span>
          </div>
          <p className={cx("mt-1.5 text-[13px] leading-snug text-neutral-500 dark:text-neutral-400")}>{text}</p>
        </div>
      ))}
    </div>
  );
}
