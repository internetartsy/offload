// A pretend camera for designing the screens (step 2). It walks the same
// phases as the real job and returns the same snapshot shape as the Python
// API (desktop/camera/offload.py, Offload.snapshot), so swapping in the Rust
// engine later changes no screen code.
//
// Three cameras show up in a scan:
//   Osmo Pocket 4 Pro   the happy path: approve on camera, choose, copy
//   GoPro HERO          stays silent over Bluetooth, to design the error screen
//   Osmo 360            not supported
// The file list is generated here, not captured from a camera.

const STEPS = [
  ["pair", "Pair over Bluetooth"],
  ["wifi", "Join camera Wi-Fi"],
  ["list", "Read the card"],
  ["copy", "Copy chosen files"],
];
const TERMINAL = new Set(["done", "error", "cancelled"]);
const RATE = 180e6; // pretend bytes per second, so a big clip takes a couple of seconds

export const CAMERAS = [
  { id: "mock-pocket4p", name: "OsmoPocket4P-715B", model: "Osmo Pocket 4 Pro", rssi: -54, supported: true, verified: true, brand: "dji" },
  { id: "mock-gopro", name: "GoPro 4821", model: "GoPro HERO", rssi: -71, supported: true, verified: false, brand: "gopro", silent: true },
  { id: "mock-osmo360", name: "Osmo360-2A1C", model: "Osmo 360", rssi: -83, supported: false, verified: false, brand: "dji" },
];

function resolutionLabel(w, h) {
  const long = Math.max(w, h);
  const short = Math.min(w, h);
  if (long >= 3800) return "4K";
  if (long >= 2600) return "2.7K";
  if (short >= 1080) return "1080p";
  return `${short}p`;
}

function orientation(w, h) {
  return w > h ? "Landscape" : h > w ? "Portrait" : "Square";
}

/** A believable card: 4K and 1080p clips, a few slow-motion ones, some photos. */
function makeFiles() {
  const kinds = [
    [3840, 2160, 60, 9], [3840, 2160, 30, 6], [1080, 1920, 30, 7],
    [1920, 1080, 120, 3], [1080, 1920, 240, 1], [2688, 1512, 30, 2],
  ];
  const files = [];
  let n = 64;
  let day = 1;
  for (const [w, h, fps, count] of kinds) {
    for (let i = 0; i < count; i += 1) {
      n += 1;
      day = (day % 27) + 1;
      const stamp = `202609${String(day).padStart(2, "0")}${String(10 + (n % 12)).padStart(2, "0")}${String(n % 60).padStart(2, "0")}00`;
      const name = `DJI_${stamp}_${String(n).padStart(4, "0")}_D.MP4`;
      const label = resolutionLabel(w, h);
      const slow = fps >= 100;
      files.push({
        name,
        path: `DCIM/DJI_001/${name}`,
        ext: "MP4",
        kind: "video",
        size: Math.round((w * h * fps) / 2.1e3) * (4 + (n % 9)) * 1000,
        storage: 0,
        resolution: `${w}x${h}`,
        resolution_label: label,
        fps,
        slow_motion: slow,
        category: [slow ? "Slow motion" : null, label, `${fps}fps`, orientation(w, h)].filter(Boolean).join(" "),
      });
    }
  }
  for (let i = 0; i < 4; i += 1) {
    n += 1;
    const name = `DJI_20260918${String(140000 + i * 7).padStart(6, "0")}_${String(n).padStart(4, "0")}_D.JPG`;
    files.push({ name, path: `DCIM/DJI_001/${name}`, ext: "JPG", kind: "photo", size: 4.2e6 + i * 310e3, storage: 0,
      resolution: null, resolution_label: null, fps: null, slow_motion: false, category: "Photos" });
  }
  return files.map((f, i) => ({ ...f, status: i % 11 === 3 ? "skipped" : "queued", received: i % 11 === 3 ? f.size : 0,
    local: i % 11 === 3 ? `/Users/you/Movies/Offload/${f.category}/${f.name}` : null, error: null }));
}

class MockJob {
  constructor(camera, destination, sortByQuality) {
    this.camera = camera;
    this.destination = destination;
    this.sortByQuality = sortByQuality;
    this.phase = "starting";
    this.error = null;
    this.steps = STEPS.map(([key, label]) => ({ key, label, status: "pending", detail: "" }));
    this.files = [];
    this.wifi = { ssid: null, password: null };
    this.log = [];
    this.startedAt = Date.now() / 1000;
    this.finishedAt = null;
    this.rate = 0;
    this.paused = false;
    this.t = 0;
    this.timer = setInterval(() => this.tick(0.2), 200);
    this.say(`ble: connecting to ${camera.name}`);
  }

  say(line) {
    const stamp = new Date().toTimeString().slice(0, 8);
    this.log.push(`${stamp} ${line}`);
  }

  step(key, status, detail = "") {
    const s = this.steps.find((x) => x.key === key);
    s.status = status;
    if (detail || status === "active" || status === "done") s.detail = detail;
  }

  finish(phase, error = null) {
    this.phase = phase;
    this.error = error;
    this.finishedAt = Date.now() / 1000;
    this.rate = 0;
    clearInterval(this.timer);
  }

  at(seconds) {
    return this.t >= seconds && this.t - 0.2 < seconds;
  }

  tick(dt) {
    this.t += dt;
    if (this.phase === "choosing" || TERMINAL.has(this.phase)) return;
    if (this.phase === "copying") return this.copy(dt);
    if (this.at(0.2)) { this.phase = "pairing"; this.step("pair", "active", `Connecting to ${this.camera.name}…`); }
    if (this.at(1.2)) { this.say("ble: connected"); this.step("pair", "active", "Connected. Asking the camera to pair…"); }
    if (this.camera.silent) {
      if (this.at(6)) {
        this.say("ble: sent 4 frames, heard nothing back");
        this.step("pair", "error", "The camera never answered.");
        this.finish("error", "Bluetooth connected, but the camera never answered. Close the camera's phone app (or turn the phone's Bluetooth off), restart the camera, then connect again.");
      }
      return;
    }
    if (this.at(2.2)) { this.phase = "approve"; this.say("ble: approve"); this.step("pair", "active", "Tap ✓ on the camera screen to allow this computer."); }
    if (this.at(5.2)) {
      this.phase = "pairing"; this.say("ble: paired");
      this.wifi.ssid = this.camera.name;
      this.step("pair", "done", `Paired · network ${this.camera.name}`);
    }
    if (this.at(5.6)) { this.phase = "joining"; this.step("wifi", "active", `Joining ${this.camera.name}…`); }
    if (this.at(7.6)) { this.say("wifi: joined"); this.step("wifi", "done", `On ${this.camera.name}`); }
    if (this.at(7.8)) { this.phase = "listing"; this.step("list", "active", "Opening a session with the camera…"); }
    if (this.at(8.8)) this.step("list", "active", "Found 18 files…");
    if (this.at(9.8)) {
      this.files = makeFiles();
      const fresh = this.files.filter((f) => f.status !== "skipped").length;
      this.say(`datalink: listed ${this.files.length} files`);
      this.step("list", "done", `${this.files.length} files on the card · ${fresh} new`);
      this.phase = "choosing";
      this.step("copy", "active", "Choose the files to download");
    }
  }

  select(paths) {
    if (this.phase !== "choosing") throw new Error("not waiting for a choice");
    const wanted = new Set(paths);
    let count = 0;
    for (const f of this.files) {
      if (f.status === "queued" || f.status === "unselected") {
        f.status = wanted.has(f.path) ? "queued" : "unselected";
        if (f.status === "queued") count += 1;
      }
    }
    this.phase = "copying";
    if (!count) {
      this.step("copy", "done", "Nothing chosen");
      this.finish("done");
    }
    return count;
  }

  pause() {
    if (this.phase !== "copying") throw new Error("Nothing is copying.");
    this.paused = true;
    this.rate = 0;
    this.say("paused by you");
  }

  resume() {
    if (this.phase !== "copying") throw new Error("Nothing to resume.");
    this.paused = false;
    this.say("resumed");
  }

  copy(dt) {
    if (this.paused) return; // the current file keeps its bytes; resume carries on from there
    const f = this.files.find((x) => x.status === "copying") || this.files.find((x) => x.status === "queued");
    if (!f) {
      const copied = this.files.filter((x) => x.status === "done").length;
      const stopped = this.files.filter((x) => x.status === "stopped").length;
      this.step("copy", "done", `${copied} copied${stopped ? ` · ${stopped} stopped` : ` to ${this.destination}`}`);
      this.say("offload finished");
      return this.finish("done");
    }
    f.status = "copying";
    f.received = Math.min(f.size, f.received + RATE * dt);
    this.rate = RATE;
    const index = this.files.filter((x) => x.status === "done").length + 1;
    const total = index + this.files.filter((x) => x.status === "queued").length;
    this.step("copy", "active", `${index} of ${total} · ${f.name}`);
    if (f.received >= f.size) {
      f.status = "done";
      const folder = this.sortByQuality ? `${this.destination}/${f.category}` : this.destination;
      f.local = `${folder}/${f.name}`;
      this.say(`copied ${f.name} (${f.size} bytes)`);
    }
  }

  stopFile(path) {
    const f = this.files.find((x) => x.path === path);
    if (!f || !["queued", "copying"].includes(f.status)) throw new Error("That file has already finished.");
    if (f.status === "copying") this.say(`${f.name}: stopped at ${Math.round(f.received)} bytes; resume picks up from there`);
    f.status = "stopped";
  }

  resumeFile(path) {
    const f = this.files.find((x) => x.path === path);
    if (!f || !["stopped", "unselected", "error"].includes(f.status) || this.phase !== "copying") {
      throw new Error("That file can't be resumed now; connect again to get it.");
    }
    f.status = "queued";
    f.error = null;
  }

  cancel() {
    const current = this.steps.find((s) => s.status === "active");
    if (current) this.step(current.key, "error", "Cancelled");
    this.say("offload cancelled");
    this.finish("cancelled");
  }

  snapshot() {
    const files = this.files.map((f) => ({ ...f, received: Math.round(f.received) }));
    const wanted = files.filter((f) => ["queued", "copying", "done", "error"].includes(f.status));
    const count = (s) => files.filter((f) => f.status === s).length;
    return {
      phase: this.phase,
      paused: this.paused,
      error: this.error,
      camera: { id: this.camera.id, name: this.camera.name, model: this.camera.model, verified: this.camera.verified },
      steps: this.steps.map((s) => ({ ...s })),
      wifi: { ...this.wifi },
      files,
      totals: {
        files: files.length,
        new: wanted.length,
        stopped: count("stopped"),
        unselected: count("unselected"),
        copied: count("done"),
        skipped: count("skipped"),
        failed: count("error"),
        bytes: wanted.reduce((n, f) => n + f.size, 0),
        received: wanted.reduce((n, f) => n + f.received, 0),
        rate: this.rate,
      },
      destination: this.destination,
      started_at: this.startedAt,
      finished_at: this.finishedAt,
      log: this.log.slice(-120),
    };
  }
}

// ---- the pretend backend: same calls as the Python API ----------------------

const HOME = "/Users/you";
const places = {
  default: `${HOME}/Movies/Offload`,
  destination: `${HOME}/Movies/Offload`,
  recent: [`${HOME}/Movies/Offload`, `${HOME}/Pictures/osmo`],
  sort_by_quality: true,
};
let job = null;
let phoneOn = false;
let phoneFiles = [];
let phoneTimer = null;

const display = (p) => p.replace(HOME, "~");
const settingsView = () => ({
  can_choose: true,
  default: places.default,
  destination: places.destination,
  display: display(places.destination),
  recent: places.recent.map((path) => ({ path, display: display(path) })),
  sort_by_quality: places.sort_by_quality,
});
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

export const mock = {
  async capabilities() {
    return { bluetooth: true, platform: "mock", demo: false, destination: places.destination, models: [] };
  },
  async scan() {
    await wait(1600);
    return { cameras: CAMERAS.map(({ silent, ...c }) => c), error: null };
  },
  async offload() {
    return job ? job.snapshot() : { phase: "idle" };
  },
  async start({ id }) {
    if (job && !TERMINAL.has(job.phase)) throw new Error("an offload is already running");
    const camera = CAMERAS.find((c) => c.id === id);
    if (!camera || !camera.supported) throw new Error("That camera is not supported.");
    job = new MockJob(camera, places.destination, places.sort_by_quality);
    return job.snapshot();
  },
  async cancel() {
    if (!job || TERMINAL.has(job.phase)) throw new Error("nothing is running");
    job.cancel();
    return { cancelling: true };
  },
  async pause() {
    job.pause();
    return { paused: true };
  },
  async resume() {
    job.resume();
    return { paused: false };
  },
  async select(paths) {
    return { selected: job.select(paths) };
  },
  async stopFile(path) {
    job.stopFile(path);
    return { stop: path };
  },
  async resumeFile(path) {
    job.resumeFile(path);
    return { resume: path };
  },
  async settings() {
    return settingsView();
  },
  async setDestination(path) {
    places.destination = path;
    places.recent = [path, ...places.recent.filter((p) => p !== path)].slice(0, 5);
    if (!places.recent.includes(places.default)) places.recent.push(places.default);
    return settingsView();
  },
  async setSorting(enabled) {
    places.sort_by_quality = Boolean(enabled);
    return settingsView();
  },
  async phone() {
    if (!phoneOn) return { enabled: false, running: false };
    return { enabled: true, running: true, url: "http://192.168.1.24:8788/send#k=mock-link", host: "192.168.1.24:8788",
      code: "482913", files: phoneFiles };
  },
  async setPhone(enabled) {
    phoneOn = Boolean(enabled);
    clearInterval(phoneTimer);
    if (phoneOn) {
      // A pretend phone sends a clip every few seconds while the beta is on.
      phoneTimer = setInterval(() => {
        if (phoneFiles.length < 4) {
          const n = phoneFiles.length + 1;
          phoneFiles = [{ id: `p${n}`, name: `IMG_48${20 + n}.MOV`, bytes: 84e6 * n }, ...phoneFiles];
        }
      }, 4000);
    }
    return mock.phone();
  },
};
