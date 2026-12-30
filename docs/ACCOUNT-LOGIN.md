# Account login

Offload can be gated behind an account: the person signs in with **Google** or
**Apple** before they reach the app, and stays signed in offline in the field.

This document is the contract between the two halves:

- **App side** (this repo, `desktop/`): the sign-in flow, the gate, and offline
  verification of a session token. Built and tested here.
- **Worker side** (`api/auth` in `internetartsy/offload-site`, **not deployed
  yet**): verifies the provider identity and signs the session token. Specced
  here, implemented there. Google only so far.

The app never trusts a provider token on its own; it trusts only a session
token the Worker has signed. That keeps the client secret server-side, gives one
account identity across providers, and leaves a seam for revocation later.

## The session token

Same scheme as a paid licence (`desktop/src-tauri/core/src/license.rs`), same
Ed25519 key, so the app already knows how to check it with no network:

```
token   = base64url(payload) "." base64url(signature-over-the-first-part)
payload = {
  "v":          1,
  "sub":        "<provider>:<provider's stable user id>",
  "email":      "person@example.com",
  "name":       "Sam Shooter",
  "provider":   "google" | "apple",
  "issued_at":  "2026-01-01T00:00:00Z",
  "expires_at": "2026-01-31T00:00:00Z"
}
```

- Signed with the Worker's Ed25519 key — the **same key** that signs licences
  (public half `license::PUBLIC_KEY`, private half the Worker secret
  `LICENSE_SIGNING_KEY` on the maintainer's Mac). One key, two token types; they
  never collide because the app checks each against its own route.
- `sub` is the provider's stable id, **not** the email (emails change). Prefix
  it with the provider so Google and Apple ids can't clash.
- `expires_at` is `issued_at + 30 days` (`account::OFFLINE_GRACE_DAYS`). This is
  the offline grace: the app trusts the cached token until then with **no
  network**, so an offload on location never needs a connection. Past it the app
  must refresh (below).
- The app verifies with `account::verify` — signature, then `provider` is one it
  knows, then the end date. Nothing else is trusted from the payload.

## Worker endpoints (in offload-site)

### `POST /auth/google`

Body: `{ "code": "<authorization code>", "code_verifier": "<pkce verifier>", "redirect_uri": "http://127.0.0.1:<port>" }`

1. Exchange the code at Google's token endpoint using the app's client id and
   **secret** (held by the Worker, not the app). PKCE `code_verifier` proves the
   caller started the flow.
2. Verify the returned **ID token** against Google's JWKS (`iss`, `aud` = the
   app's client id, `exp`). Pull `sub`, `email`, `email_verified`, `name`.
3. Upsert the account by `google:<sub>`.
4. Sign and return a session token: `200 { "token": "<session token>" }`.

Errors mirror the licence route: `{ "error": "<sentence>" }` with a 4xx/5xx the
app shows verbatim.

### `POST /auth/apple`

Same shape, against Apple's token endpoint and JWKS (`iss` =
`https://appleid.apple.com`, `aud` = the app's **Services ID**). Apple sends the
name only on first consent — the Worker must store it then, because later
sign-ins omit it.

### Why a code, not an ID token, from the app

Sending the authorization **code** (not a client-obtained ID token) keeps the
client secret on the Worker and lets the Worker be the single place that mints
accounts and can later refuse one. The app's loopback flow already produces a
code + verifier (the Drive flow in `cloud/gdrive.rs` is the template).

### Refresh (past 30 days)

Out of scope for the first cut. Options for the Worker: a refresh token held in
the OS keychain and swapped at `POST /auth/refresh`, or simply a fresh sign-in.
Until it exists, a lapsed session sends the person back to the login screen —
which is safe, just not seamless.

## App side (built here)

- `account.rs` — verify / save / `current` / `sign_out`, 30-day offline grace.
- Tauri commands `account_state`, `account_sign_in_google`,
  `account_sign_in_apple` (stub), `account_sign_out`.
- The gate: the window shows the login screen until `account_state` reports a
  valid session; the camera UI is never reachable signed-out.
- Google sign-in: `cloud::gdrive::begin_identity_sign_in` opens the browser and
  catches the redirect, then `account::complete_sign_in` posts the code to
  `<AUTH_ENDPOINT>/google`, verifies the token and saves it.
- `AUTH_ENDPOINT` is baked in like `LICENSE_ENDPOINT`; without it (and without
  the Google client built in) the Google button says sign-in isn't in this build
  yet, exactly as the Drive form does.

## Turning it on

1. Create a Google OAuth client of type **Desktop app** and deploy the Worker
   with that client id and secret.
2. Build the app with the **same** client (`OFFLOAD_GOOGLE_CLIENT_ID`,
   `OFFLOAD_GOOGLE_CLIENT_SECRET`); the Worker refuses another client's code.
3. Set `AUTH_ENDPOINT` to `https://auth.offload.live/auth`.

## Apple prerequisites (blockers)

The Apple button stays a disabled "coming soon" until all of these exist, none
of which is code:

1. An **Apple Developer Program** account.
2. A registered **Services ID** and an **HTTPS return URL** on a domain the
   project controls — Apple does **not** allow a loopback/localhost redirect for
   the web flow (Google does).
3. The app signed with that team's certificate for the native flow (the current
   self-signed "Offload Local Dev" build can't carry the Sign-in-with-Apple
   entitlement).

Google needs none of this beyond the existing baked-in client, so it ships
first.
