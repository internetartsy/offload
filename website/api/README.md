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

---

# Paid-plan checkout

A second Worker, `checkout/checkout.js` (own `checkout/wrangler.toml`), sells
the 3-month and 1-year plans and turns a payment into a licence the Offload
app can check offline. Stripe and Razorpay sit behind one adapter interface
(`checkout/gateways.js`); everything else is shared logic. Built and tested
before any payment account exists: without keys it answers 503 and charges
nothing.

## Flow

1. **Website** (pricing button) → `POST /checkout {plan, provider, currency, email}`
   - Stripe: answers `{url}`; the page redirects to Stripe's hosted checkout.
   - Razorpay: answers `{orderId, keyId, amount, currency}`; the page opens
     Razorpay Checkout, then posts its result to `POST /razorpay/verify`.
2. **Provider** → `POST /webhook/stripe` or `/webhook/razorpay` (signed).
   The Worker checks the signature on the raw body, matches the payment to the
   order it stored in step 1 (same amount and currency, or it is refused),
   grants or extends the licence once, and remembers the event so a re-sent
   webhook does nothing. The buyer is emailed the licence key (Resend, if set).
3. **Offload app** → `POST /licence {key}` → `{token, expires_at}`: an
   Ed25519-signed token the app verifies offline with the public key built
   into it. Buying again extends a running licence from its end date.

| Plan | USD | INR |
| --- | --- | --- |
| `3m` | $9 | `PRICE_INR_3M` (paise; not offered until set) |
| `1y` | $29 | `PRICE_INR_1Y` |

## Setup (needs your accounts)

1. **Licence key pair:** `node website/api/checkout/scripts/licence-keys.mjs`.
   Private key → `npx wrangler secret put LICENSE_SIGNING_KEY`; the public key
   goes into the Offload app. Keep the private key out of the repo.
2. **KV:** `npx wrangler kv namespace create CHECKOUT` → id into `checkout/wrangler.toml`.
3. **Stripe** (and/or Razorpay): API keys as Worker secrets; a webhook pointing
   at `/webhook/stripe` for `checkout.session.completed` (Razorpay:
   `/webhook/razorpay` for `payment.captured`).
4. `cd website/api/checkout && npx wrangler deploy`, then set the Worker URL in
   the website's pricing buttons.

Tests: `node --test website/api/checkout/checkout.test.mjs` (fakes only, real
signatures). CI runs them with the email Worker's tests.
