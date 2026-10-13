// Emails a download link for the visitor's system. A Cloudflare Worker that
// sends through Resend (https://resend.com); the website's Download form
// POSTs {email, system} here (set downloads.mailEndpoint in content.js).
//
// Settings (Cloudflare dashboard → Worker → Settings → Variables):
//   RESEND_API_KEY   secret; from resend.com, on a verified sending domain
//   FROM_EMAIL       e.g. "Offload <downloads@yourdomain.com>"
//   DOWNLOAD_BASE    where the installers are, e.g.
//                    https://github.com/<owner>/offload/releases/latest/download
//                    (the repository must be public for visitors to download)
//   ALLOWED_ORIGIN   the website's address, e.g. https://offload.app
//
// Deploy: npx wrangler deploy website/api/download-link.js --name offload-download

const FILES = {
  mac: { name: "macOS", files: ["Offload.dmg"] },
  windows: { name: "Windows", files: ["Offload-Setup.exe"] },
  ubuntu: { name: "Ubuntu", files: ["offload_amd64.deb", "Offload.AppImage"] },
};
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/;

function cors(env) {
  return {
    "Access-Control-Allow-Origin": env.ALLOWED_ORIGIN || "*",
    "Access-Control-Allow-Methods": "POST, OPTIONS",
    "Access-Control-Allow-Headers": "Content-Type",
  };
}

function json(body, status, env) {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json", ...cors(env) } });
}

function escape(s) {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

export default {
  async fetch(request, env) {
    if (request.method === "OPTIONS") return new Response(null, { headers: cors(env) });
    if (request.method !== "POST") return json({ error: "POST only" }, 405, env);

    let body;
    try {
      body = await request.json();
    } catch {
      return json({ error: "Send JSON." }, 400, env);
    }
    const email = String(body.email || "").trim().slice(0, 254);
    const system = FILES[body.system] ? body.system : "mac";
    if (!EMAIL.test(email)) return json({ error: "That email address doesn't look right." }, 400, env);
    if (!env.RESEND_API_KEY || !env.FROM_EMAIL || !env.DOWNLOAD_BASE) {
      return json({ error: "Email delivery isn't set up yet." }, 503, env);
    }

    const { name, files } = FILES[system];
    const links = files.map((f) => `${env.DOWNLOAD_BASE.replace(/\/$/, "")}/${f}`);
    const html = `
      <p>Here's Offload for ${name}.</p>
      ${links.map((l, i) => `<p><a href="${escape(l)}">Download ${escape(files[i])}</a></p>`).join("")}
      <p>Open it, allow Bluetooth when asked, then Find my camera → Connect.</p>
      <p style="color:#6b7178">You're getting this because this address asked for the download on the Offload website.</p>`;
    const text = `Here's Offload for ${name}.\n\n${links.join("\n")}\n\nOpen it, allow Bluetooth when asked, then Find my camera → Connect.`;

    const sent = await fetch("https://api.resend.com/emails", {
      method: "POST",
      headers: { Authorization: `Bearer ${env.RESEND_API_KEY}`, "Content-Type": "application/json" },
      body: JSON.stringify({ from: env.FROM_EMAIL, to: [email], subject: `Your Offload download for ${name}`, html, text }),
    });
    if (!sent.ok) return json({ error: "That didn't send. Try again in a minute." }, 502, env);
    return json({ sent: true }, 200, env);
  },
};
