# Download-email service

A Cloudflare Worker (`download-link.js`) that emails a visitor the installer
link for their computer. The website's Download form calls it. It is not an
open relay: every request needs a listed origin and a Turnstile token, and
sending is rate-limited. Anything not configured fails closed, so nothing is
sent.

## Endpoint

`POST https://<worker>.workers.dev/` (set in `website/src/lib/content.js` →
`downloads.mailEndpoint`)

**Request**

```http
POST / HTTP/1.1
Origin: https://offload-osmo.vercel.app
Content-Type: application/json

{"email": "you@example.com", "system": "mac", "turnstile": "<token>"}
```

| Field | Values |
| --- | --- |
| `email` | Recipient. Lower-cased; max 254 characters |
| `system` | `mac`, `windows` or `ubuntu` (anything else is treated as `mac`) |
| `turnstile` | Single-use token from the Cloudflare Turnstile widget on the form |

**Response:** `200 {"sent": true}`, or an error with `{"error": "<message for the visitor>"}`.

| Status | Meaning |
| --- | --- |
| 403 | Origin not in `ALLOWED_ORIGINS`, or the Turnstile check failed |
| 400 | Not JSON, or the email doesn't look valid |
| 413 | Body over 4 KB |
| 415 | `Content-Type` isn't `application/json` |
| 429 | Over the per-IP limit (3 a minute) or the per-recipient cap (2 a day) |
| 503 | A secret, variable or binding is missing |
| 502 | Resend refused or failed |

CORS answers only listed origins, never `*`.

## Limits

- **Per IP:** 3 requests a minute. Workers rate-limiting binding `IP_LIMITER`
  in `wrangler.toml`.
- **Per recipient:** 2 emails a day, however many IPs ask. KV namespace
  `SENT`, keyed by a SHA-256 of the address; entries expire after 24 h.
  `PER_RECIPIENT_PER_DAY` in `download-link.js`.

## Setup

1. **Resend:** verify a sending domain, create an API key.
2. **Turnstile** (Cloudflare dashboard → Turnstile): add a widget for the
   website's hostname. Put the **site key** in `content.js` →
   `downloads.turnstileSiteKey`; keep the secret key for step 4.
3. **KV:** `npx wrangler kv namespace create SENT`, then paste the id into
   `wrangler.toml`.
4. **Secrets:**
   ```bash
   cd website/api
   npx wrangler secret put RESEND_API_KEY
   npx wrangler secret put TURNSTILE_SECRET
   ```
5. **Variables** in `wrangler.toml`: `FROM_EMAIL` (a verified Resend sender),
   `DOWNLOAD_BASE` (public installer location), `ALLOWED_ORIGINS`
   (comma-separated website origins).
6. **Deploy:** `npx wrangler deploy`, then set `downloads.mailEndpoint` to the
   Worker URL and redeploy the website.

The `api/` folder is excluded from the Vercel deploy (`website/.vercelignore`).

## Tests

```bash
node --test website/api/download-link.test.mjs
```

Seven tests run the Worker against fake Resend, Turnstile, rate limiter and KV.
They cover a valid send, bad origins, missing configuration, Turnstile
failures, per-IP and per-recipient limits, and bad input.
