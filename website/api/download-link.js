// Emails a download link for the visitor's system. A Cloudflare Worker that
// sends through Resend (https://resend.com); the website's Download form
// POSTs {email, system, turnstile} here (set downloads.mailEndpoint and
// downloads.turnstileSiteKey in content.js).
//
// Not an open relay: every request must come from a listed origin, pass a
// Cloudflare Turnstile check, and stay under a per-IP rate limit and a
// per-recipient daily cap. Anything unconfigured fails closed (nothing sent).
//
// Settings (wrangler.toml next to this file; secrets via `wrangler secret put`):
//   RESEND_API_KEY    secret; from resend.com, on a verified sending domain
//   TURNSTILE_SECRET  secret; the Turnstile widget's secret key
//   FROM_EMAIL        e.g. "Offload <downloads@yourdomain.com>"
//   DOWNLOAD_BASE     where the installers are, e.g.
//                     https://github.com/<owner>/offload/releases/latest/download
//   ALLOWED_ORIGINS   comma-separated site origins, e.g.
//                     "https://offload-osmo.vercel.app,https://offload.app"
//   IP_LIMITER        rate-limit binding (per IP)
//   SENT              KV namespace (per-recipient daily cap)
//
// Deploy: cd website/api && npx wrangler deploy

const FILES = {
  mac: { name: "macOS", files: ["Offload.dmg"] },
  windows: { name: "Windows", files: ["Offload-Setup.exe"] },
  ubuntu: { name: "Ubuntu", files: ["offload_amd64.deb", "Offload.AppImage"] },
};

export function modelDetails(model) {
  if (!model) {
    return {
      tip: "Open it, allow Bluetooth when asked, then Find my camera → Connect.",
      label: "",
    };
  }
  const m = model.toLowerCase();
  if (m.includes("pocket 4") || m.includes("pocket 4 pro")) {
    return {
      tip: "Power on your Pocket 4, allow Bluetooth & Local Network on your computer, then tap Connect. Tap approve on the camera screen the first time.",
      label: ` · ready for ${model}`,
    };
  }
  if (m.includes("pocket 3") && !m.includes("feiyu")) {
    return {
      tip: "Power on your Pocket 3, tap Connect in Offload, and approve on the camera touchscreen.",
      label: ` · ready for ${model}`,
    };
  }
  if (m.includes("hoverair") || m.includes("versa") || m.includes("hover air")) {
    return {
      tip: `Power on your ${model}, keep it close to your computer with Wi-Fi enabled, and tap Connect in Offload.`,
      label: ` · ready for ${model}`,
    };
  }
  if (m.includes("feiyu") || m.includes("feiyutech")) {
    return {
      tip: `Power on your ${model} (camera head attached or detached), enable Wi-Fi in settings, then connect from Offload.`,
      label: ` · ready for ${model}`,
    };
  }
  if (m.includes("agfa") || m.includes("realishot")) {
    return {
      tip: `Power on your ${model}, activate Wi-Fi mode on the camera, then pair and import clips in Offload.`,
      label: ` · ready for ${model}`,
    };
  }
  if (m.includes("action") || m.includes("nano")) {
    return {
      tip: `Power on your ${model} and keep it close. Offload pairs over Bluetooth and copies over the camera's own Wi-Fi.`,
      label: ` · ready for ${model}`,
    };
  }
  if (m.includes("insta360") || m.includes("osmo 360")) {
    return {
      tip: `Because ${model} uses proprietary Wi-Fi, save clips to your phone first, then Offload relays them straight to your computer at original quality.`,
      label: ` · ${model} relay`,
    };
  }
  if (m.includes("gopro") || m.includes("hero")) {
    return {
      tip: `Put your ${model} in Wireless Connections → Connect Device, then connect from Offload.`,
      label: ` · ready for ${model}`,
    };
  }
  return {
    tip: `Power on your ${model}, allow Bluetooth when asked, then Find my camera → Connect.`,
    label: ` · ${model}`,
  };
}
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/;
/** Emails one address may receive per day, whoever asks. */
export const PER_RECIPIENT_PER_DAY = 2;
const DAY_SECONDS = 24 * 60 * 60;
const MAX_BODY_BYTES = 4096;

function allowedOrigins(env) {
  return String(env.ALLOWED_ORIGINS || "")
    .split(",")
    .map((o) => o.trim().replace(/\/$/, ""))
    .filter(Boolean);
}

/** CORS for a listed origin only; never "*". */
function cors(origin) {
  const headers = { Vary: "Origin" };
  if (origin) {
    headers["Access-Control-Allow-Origin"] = origin;
    headers["Access-Control-Allow-Methods"] = "POST, OPTIONS";
    headers["Access-Control-Allow-Headers"] = "Content-Type";
    headers["Access-Control-Max-Age"] = "600";
  }
  return headers;
}

function json(body, status, origin) {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json", ...cors(origin) } });
}

function escape(s) {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

async function sha256(text) {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** Cloudflare Turnstile server-side check; the token is single use. */
async function turnstileOk(token, ip, env, origin) {
  if (typeof token !== "string" || !token || token.length > 2048) return false;
  const form = new FormData();
  form.append("secret", env.TURNSTILE_SECRET);
  form.append("response", token);
  if (ip) form.append("remoteip", ip);
  const res = await fetch("https://challenges.cloudflare.com/turnstile/v0/siteverify", { method: "POST", body: form });
  if (!res.ok) return false;
  const out = await res.json().catch(() => ({}));
  // The token must have been issued on the page that is asking.
  return out.success === true && (!out.hostname || out.hostname === new URL(origin).hostname);
}

function configured(env) {
  return Boolean(
    env.RESEND_API_KEY && env.TURNSTILE_SECRET && env.FROM_EMAIL && env.DOWNLOAD_BASE &&
      allowedOrigins(env).length && env.IP_LIMITER && env.SENT,
  );
}

export default {
  async fetch(request, env) {
    const requestOrigin = (request.headers.get("Origin") || "").replace(/\/$/, "");
    const origin = allowedOrigins(env).includes(requestOrigin) ? requestOrigin : null;

    if (request.method === "OPTIONS") return new Response(null, { status: origin ? 204 : 403, headers: cors(origin) });
    if (!origin) return json({ error: "Not allowed from this site." }, 403, null);
    if (request.method !== "POST") return json({ error: "POST only" }, 405, origin);
    if (!configured(env)) return json({ error: "Email delivery isn't set up yet." }, 503, origin);
    if (!(request.headers.get("Content-Type") || "").startsWith("application/json")) {
      return json({ error: "Send JSON." }, 415, origin);
    }

    const ip = request.headers.get("CF-Connecting-IP") || "";
    const { success: underLimit } = await env.IP_LIMITER.limit({ key: ip || "unknown" });
    if (!underLimit) return json({ error: "Too many requests. Try again in a minute." }, 429, origin);

    const raw = await request.text();
    if (raw.length > MAX_BODY_BYTES) return json({ error: "Too large." }, 413, origin);
    let body;
    try {
      body = JSON.parse(raw);
    } catch {
      return json({ error: "Send JSON." }, 400, origin);
    }
    const email = String(body.email || "").trim().toLowerCase().slice(0, 254);
    const system = FILES[body.system] ? body.system : "mac";
    // Sanitize model: strip CRLF and control characters to prevent email header injection
    const rawModel = typeof body.model === "string" ? body.model.replace(/[\r\n\t\x00-\x1f\x7f]/g, "").trim().slice(0, 64) : "";
    const model = /^[\w\s\-\.\(\)\/]{1,64}$/.test(rawModel) ? rawModel : "";
    if (!EMAIL.test(email)) return json({ error: "That email address doesn't look right." }, 400, origin);

    if (!(await turnstileOk(body.turnstile, ip, env, origin))) {
      return json({ error: "Please complete the check and try again." }, 403, origin);
    }

    // Per-recipient cap: stops one inbox being flooded from many IPs.
    const key = `to:${await sha256(email)}`;
    const count = Number((await env.SENT.get(key)) || 0);
    if (count >= PER_RECIPIENT_PER_DAY) {
      return json({ error: "We've already sent this address the link today. Check your inbox and spam." }, 429, origin);
    }
    await env.SENT.put(key, String(count + 1), { expirationTtl: DAY_SECONDS });

    const { name, files } = FILES[system];
    const { tip, label } = modelDetails(model);
    const links = files.map((f) => `${env.DOWNLOAD_BASE.replace(/\/$/, "")}/${f}`);
    const modelHeader = model ? `<p style="font-weight:600; color:#18181b">Configured for ${escape(model)}</p>` : "";
    const html = `
      <p>Here's Offload for ${escape(name)}.</p>
      ${modelHeader}
      ${links.map((l, i) => `<p><a href="${escape(l)}">Download ${escape(files[i])}</a></p>`).join("")}
      <p>${escape(tip)}</p>
      <p style="color:#6b7178">You're getting this because this address asked for the download on the Offload website.</p>`;
    const text = `Here's Offload for ${name}.${model ? `\nConfigured for ${model}` : ""}\n\n${links.join("\n")}\n\n${tip}`;

    const sent = await fetch("https://api.resend.com/emails", {
      method: "POST",
      headers: { Authorization: `Bearer ${env.RESEND_API_KEY}`, "Content-Type": "application/json" },
      body: JSON.stringify({ from: env.FROM_EMAIL, to: [email], subject: `Your Offload download for ${name}${label}`, html, text }),
    });
    if (!sent.ok) return json({ error: "That didn't send. Try again in a minute." }, 502, origin);
    return json({ sent: true }, 200, origin);
  },
};
