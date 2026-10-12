// The page is opened with ?token=… once; the server answers with a cookie, so
// same-origin requests carry it. The header only matters under `npm run dev`.
const token = new URLSearchParams(location.search).get("token");

async function call(method, path, body) {
  const headers = { Accept: "application/json" };
  if (token) headers["X-Osmo-Token"] = token;
  if (body !== undefined) headers["Content-Type"] = "application/json";
  const res = await fetch(path, {
    method,
    headers,
    credentials: "same-origin",
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  let data = null;
  const type = res.headers.get("Content-Type") || "";
  if (type.includes("application/json")) data = await res.json();
  if (!res.ok) {
    const error = new Error((data && data.error) || `Request failed (${res.status})`);
    error.status = res.status;
    error.retryAfter = Number(res.headers.get("Retry-After")) || null;
    throw error;
  }
  return data;
}

export const api = {
  capabilities: () => call("GET", "/api/camera/capabilities"),
  scan: (seconds = 6) => call("POST", `/api/camera/scan?seconds=${seconds}`),
  offload: () => call("GET", "/api/camera/offload"),
  start: (camera) => call("POST", "/api/camera/offload", camera),
  cancel: () => call("POST", "/api/camera/offload/cancel"),
  select: (paths) => call("POST", "/api/camera/offload/select", { paths }),
  stopFile: (path) => call("POST", "/api/camera/offload/file/stop", { path }),
  resumeFile: (path) => call("POST", "/api/camera/offload/file/resume", { path }),
  status: () => call("GET", "/api/status"),
  settings: () => call("GET", "/api/settings"),
  setDestination: (path) => call("POST", "/api/settings/destination", { path }),
  chooseDestination: () => call("POST", "/api/settings/destination/choose"),
  setSorting: (enabled) => call("POST", "/api/settings/sorting", { enabled }),
  reveal: (path) => call("POST", "/api/reveal", path ? { path } : {}),
  shutdown: () => call("POST", "/api/shutdown"),
  phone: () => call("GET", "/api/beta/phone"),
  setPhone: (enabled) => call("POST", "/api/beta/phone", { enabled }),
};

export const boot = window.__OSMO__ || { allow_shutdown: false };
