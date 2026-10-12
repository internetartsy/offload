# OsmoRelay

Copies DJI Osmo footage to your computer over Wi-Fi. No cloud, no cables, no
driver install.

Works on macOS, Windows, and Ubuntu — it is a Python process and a web page.

---

## Direct from the camera (live test)

The main screen now pulls straight from the camera, with no phone involved:

```
  Camera ── Bluetooth: pair, hand over Wi-Fi name + password ──▶ Computer
  Camera ◀── computer joins the camera's own Wi-Fi (192.168.2.1) ── Computer
  Camera ── UDP media list, then HTTP file downloads ──────────▶ ~/…/inbox
```

Find camera → Connect → (first time) tap ✓ on the camera → files copy. Only
new files are copied; nothing on the camera is changed. The protocol is a
port of the reverse-engineered work in
[Osmosis](https://github.com/KonradIT/osmosis) (MIT, see
`THIRD_PARTY_NOTICES.md`), which lists the Osmo Action 4/5 Pro/6, Nano,
Pocket 3 and Pocket 4/4 Pro as working on hardware. A built-in **demo camera**
runs the whole flow without hardware.

- Code: `camera/` (protocol, Wi-Fi join, offload job, demo camera), UI in `web/`
  (React + Tailwind, built into `static/app`; `cd web && npm run build`).
- Bluetooth needs the packaged app on macOS: `./packaging/build.sh`.
- How to run a live test and what to report: [LIVE_TEST.md](LIVE_TEST.md).

The phone-upload flow below still works; it moved to `/classic` ("Phone
upload" in the header).

---

## How the phone upload moves the bytes

This matters, because it is the part that is usually misunderstood.

DJI only supports media over Wi-Fi through the DJI Mimo app on a phone, and
Bluetooth carries no bulk data — it is used for the remote control and the
handshake. (The direct mode above speaks that handshake itself; this section
describes the phone fallback.)

With the phone in the loop, the *desktop* still needs nothing installed, and
nothing goes through DJI's servers or a cloud bucket:

```
  Osmo camera
      │  Wi-Fi, DJI Mimo app on the phone
      ▼
  Phone  ── post /api/upload ──▶  OsmoRelay  ──▶  ~/Osmo/imported/video/
      │      (same LAN, LAN       (this repo)
      │       or phone hotspot)      ▲
      └──────── BLE handshake ───────┘
```

Bluetooth is used for what it is good at: **proving the camera is nearby.**
`ble_scan.py` surfaces the Osmo over BLE so the console can confirm which
camera is in range before you start pulling files. Bulk media always goes over
Wi-Fi, because BLE throughput is measured in kilobytes and clips are gigabytes.

---

## Running it

### As an app

```bash
python desktop.py
```

Opens a window showing the pairing QR. No terminal afterwards — the window has
a **Stop receiver** button.

The window uses whatever webview your operating system already ships: WebKit on
macOS, WebView2 on Windows, GTK WebKit on Linux. Nothing browser-sized is
bundled.

To build a standalone binary:

```bash
./packaging/build.sh           # macOS / Linux, fast (~10s, incremental)
./packaging/build.sh release   # clean + UPX, for shipping
packaging\build.bat            # Windows, same two modes
```

The script creates the venv if needed, installs dependencies, runs the full
test suite, and then packages. It stops before packaging if any test fails —
a red build never ships.

The fast build reuses PyInstaller's cache and skips UPX compression, which is
why it takes seconds instead of minutes. Use `release` when the size of the
download matters more than your time.

macOS gets `dist/OsmoRelay.app`, Windows and Linux a folder with a single
executable. Around 38 MB, most of which is the Python runtime.

A packaged build never stores footage inside the bundle — that directory is
replaced on every upgrade. Files go to the per-user data directory instead:

| Platform | Location |
| --- | --- |
| macOS | `~/Library/Application Support/OsmoRelay/` |
| Windows | `%LOCALAPPDATA%\OsmoRelay\` |
| Linux | `~/.local/share/OsmoRelay/` |

Set `OSMORELAY_HOME` to override.

If two copies run at once, the second one takes a different port rather than
refusing to start.

### From the command line

```bash
python3 -m venv venv
source venv/bin/activate          # Windows: venv\Scripts\activate
pip install -r requirements.txt
python app.py
```

It prints something like:

```
  OsmoRelay listening on http://192.168.1.5:8787
  Desktop: http://192.168.1.5:8787/?token=oVOeXeiBPxGUyjxMupuClb4Hs6ayv7Fq
  Phone:   http://192.168.1.5:8787/send?token=oVOeXeiBPxGUyjxMupuClb4Hs6ayv7Fq
  Pairing code 864364  ·  token oVOeXeiBPxGUyjxMupuClb4Hs6ayv7Fq
```

Open the desktop URL on the computer. It shows the pairing URL, a scannable QR
code, and a live table of incoming files.

On the phone: connect to the **camera's** Wi-Fi network, then open the send URL
in the browser. Browsers accept uploads natively, so the phone needs no app at
all — just a page. Pick files or a whole folder and they stream straight to disk.

Both devices must be able to reach each other. Either join them to one router,
or turn on the phone's hotspot and let the computer join it.

### Access control

Every route — pages, API, and the QR image — requires the session token.
Requests without it get `401`, so the bare LAN address is not enough.

```
GET /api/status     (no token)          401
GET /api/status     (8-char prefix)     401
GET /api/status     (wrong token)       401
GET /api/status     (query token)       200
GET /api/status     (bearer)            200
GET /api/status     (cookie reuse)      200
```

The token is accepted as `?token=`, `Authorization: Bearer`, `X-Osmo-Token`, or
an `HttpOnly` cookie. Presenting it in the query string sets the cookie, so the
browser stops sending it and it stops appearing in shared screenshots. The QR
encodes the full pairing URL, so scanning it pairs in one step.

Tokens are compared with `secrets.compare_digest`, so the check does not leak
the value through timing. Leading and trailing whitespace is stripped, because
people copy tokens with stray spaces.

The token is regenerated on every start. To move to a different machine, or to
shut someone out, restart the server.

**Treat the QR as a password.** Anyone who photographs it can send files to
your machine for the lifetime of that server run.

### Transfers survive a dropped link

Clips are sent in 2 MiB chunks. If the connection dies — which it will, over a
phone hotspot — the server keeps everything it already received and the next
attempt picks up from the gap rather than starting over.

Re-picking the same file re-attaches to the in-flight upload automatically; the
phone identifies it by name, size, and modification time. Progress survives a
page reload and a server restart. Abandoned uploads are swept after 24 hours,
so a half-sent file cannot quietly eat the disk.

```
sent 2/10 chunks  ->  DROPPED
same upload: True  resumed: True
still needed: 16 MB (79%)  -- 4 MB already banked
finalized BIG.MP4  20.0 MB  sha256 match: True
```

### Abuse limits

The token is the only credential, so anyone holding it can send whatever they
like. These bounds keep that from becoming a problem. They are per client
address, and enforced before any work happens.

| Limit | Env var | Default | Why |
| --- | --- | --- | --- |
| Max file size | `OSMORELAY_MAX_UPLOAD` | 64 GiB | Stops one request filling the disk |
| Max reserved disk | `OSMORELAY_MAX_PENDING` | 200 GiB | Stops many concurrent files doing the same |
| Max concurrent transfers | `OSMORELAY_MAX_CONCURRENT` | 8 | Stops file-descriptor and memory pressure |
| Max connections | `OSMORELAY_MAX_CONNECTIONS` | 64 | Bounds threads doing work at once |

Requests are served by [waitress](https://github.com/Pylons/waitress), a
production WSGI server, not the Flask development server. Three of the limits
are enforced by it rather than by the application:

- `connection_limit` caps how many connections are processed simultaneously.
  Extra connections wait in the accept queue rather than being refused — it
  bounds resource use, it does not turn clients away.
- `max_request_body_size` enforces the file ceiling on the **byte stream**, not
  just the declared `Content-Length`. An oversized request is cut mid-flight
  with `413 Request Entity Too Large` and never reaches the disk.
- `clear_untrusted_proxy_headers` is on because the server binds `0.0.0.0` and
  identifies clients by socket address. Honouring `X-Forwarded-For` here would
  let any caller forge its identity and walk around the rate limiter.

Verified with a 20 MB upload against a 2 MB ceiling — waitress answered `413`,
reported `exceeds max_body of 2008192`, and the inbox stayed at 0 KiB.

Request rate is budgeted per class, because the costs differ by orders of
magnitude:

| Class | Rate | Burst | Covers |
| --- | --- | --- | --- |
| `read` | 2/s | 20 | `/api/status`, `/api/files` |
| `chunk` | 8/s | 40 | chunk pushes during a transfer |
| `write` | 0.5/s | 12 | init, finalize, import, upload |
| `scan` | 1/30s | 2 | BLE scans, which pin the radio |

`X-Forwarded-For` is deliberately ignored when identifying a client, at both
the application and server layer. It is attacker-controlled unless you front
the server with a proxy you trust, and honouring it would let anyone reset
their own bucket by inventing an address.

Size is enforced three times: by waitress on the byte stream, by
`Content-Length` before the handler runs, and again per chunk in the
application. The last two are belt-and-braces; waitress is what actually holds
the line.

`OSMORELAY_THREADS` caps worker threads and is clamped to
`MAX_CONNECTIONS` so the two can never disagree.

Over-capacity responses are `413` for size and `429` for everything else, with
a `Retry-After` header.

```
init #1                     200
init #2                     200
init #3 (max 2)             429
12 inits w/ spoofed XFF     12 × 429   <- bucket not reset
```

### Encrypted transport (optional)

```bash
OSMORELAY_TLS=1 python app.py
```

Serves HTTPS with a self-signed certificate. There is no certificate authority
on a home network, so verification works the way SSH host keys do —
**trust on first use**:

1. First run mints a certificate and prints its SHA-256 fingerprint, in
   `AA:BB:CC:…` form, in the terminal and on the desktop console.
2. On your phone, open the pairing URL. The browser warns about the
   certificate — that warning is expected exactly once.
3. Before accepting, compare the fingerprint the browser shows with the one on
   the desktop. If they match, accept. If they differ, stop: someone is in the
   middle.

The certificate is kept in the data directory (`tls/cert.pem`, `tls/key.pem`)
and reused on every restart, so the fingerprint stays stable. It is only
replaced when your network addresses change (DHCP gave you a new IP), and the
server says so loudly when that happens — a changed fingerprint without an
announced renewal is the signal to stop.

The phone must re-accept after a renewal, and the exact taps differ by browser
and OS version. The principle does not: compare first, accept once.

`GET /api/fingerprint` (token required) returns the fingerprint for
out-of-band checks. Plain HTTP against a TLS port is refused at the handshake.

### Restricting who can reach it

By default the server binds `0.0.0.0`, so every device on the network can reach
it. To limit it to this machine — useful if you are only importing over a
cable — bind loopback:

```bash
OSMORELAY_BIND=127.0.0.1 python app.py
```

There is no firewall rule generation and no per-subnet allowlist. `OSMORELAY_BIND`
is the coarse control; the token is the fine one.

### Auto-filing

By default clips land in `inbox/`. To have them sorted into your library the
moment they arrive:

```bash
export OSMORELAY_LIBRARY=~/Osmo        # then video/ photo/ audio/ appear under it
python app.py
```

Point `OSMORELAY_LIBRARY` at your Final Cut / Premiere / Photos drop folder and
the import step disappears.

---

## Bluetooth scan

```bash
python ble_scan.py
```

Or press **Scan for DJI devices** in the console. Results are sorted DJI-first,
matched on advertised name, known DJI service UUIDs, and the DJI Bluetooth
SIG company identifier.

Permissions:

| Platform | What to allow |
| --- | --- |
| macOS | System Settings → Privacy & Security → Bluetooth |
| Windows | Settings → Privacy → Bluetooth |
| Ubuntu | `sudo apt install bluez` |

If the stack is missing or permission is refused the endpoint returns `503` with
the reason rather than failing the page — transfers do not depend on BLE.

---

## API

| Method | Route | Purpose |
| --- | --- | --- |
| `GET` | `/` | Desktop console |
| `GET` | `/send` | Phone upload page |
| `GET` | `/api/status` | Session code, LAN URL, received files |
| `POST` | `/api/upload` | Single-shot whole-file upload (field `file`) |
| `POST` | `/api/upload/init` | Open/re-attach an upload; returns missing byte ranges |
| `GET` | `/api/upload/<id>` | Progress for an in-flight upload |
| `POST` | `/api/upload/<id>/chunk?offset=N` | Raw bytes at a byte offset |
| `POST` | `/api/upload/<id>/finalize` | Assemble and register a complete upload |
| `GET` | `/api/files` | Received files |
| `GET` | `/api/files/<id>` | Download a file |
| `POST` | `/api/files/<id>/import` | File it into the library now |
| `POST` | `/api/scan` | BLE scan (`?seconds=6`) |
| `POST` | `/api/shutdown` | Stop the receiver (desktop mode only, else `403`) |
| `GET` | `/qr.png` | Pairing QR code |

`OSMORELAY_PORT` overrides the default `8787`. The server refuses to start on a
busy port and tells you how to find the process holding it.

The phone client uses the chunked endpoints. `/api/upload` remains for scripts
and one-off transfers where resumability is pointless. Every call needs the
token: `-H "Authorization: Bearer $TOKEN"`.

---

## Tests

```bash
python -m pytest tests -q
```

225 tests covering streaming writes, partial-file cleanup, extension
classification, filename collisions, path-traversal rejection, download
integrity, deleted-file handling, library routing, byte-range arithmetic
(coalescing, holes, out-of-order and duplicate chunks), resume after a dropped
connection and after a server restart, lock/code-concurrency regressions,
access control (every route refused without the token, all four credential
forms accepted, prefixes and near-misses rejected, no token leakage in error
bodies or the QR), abuse limits (burst exhaustion and refill, per-client
isolation, header-spoofing resistance, size caps on both the declared and
streamed length, concurrency and disk-reservation caps, capacity rehydration
after restart, bind failures reported clearly), the WSGI server policy
(connection limit, body ceiling, proxy-header handling), LAN encryption
(certificate lifecycle, fingerprint stability, verified TLS serving, plaintext
refusal), the desktop
wrapper (port selection, launch plan, readiness detection, and the shutdown
gate), and live-browser smoke tests (dashboard rendering, lock page, and a
real file picked in Chrome arriving exactly once with no JS errors).

---

## Limitations

- **The phone is required.** The camera has no desktop transfer mode. This tool
  replaces the desktop half of the workflow, not the phone half.
- **Same network required.** Wi-Fi transfer does not cross networks. Use a
  hotspot if there is no shared router.
- **Session state is in memory.** Restarting the server clears the file table.
  Files already on disk are untouched, and in-flight chunked uploads resume.
- **Resume matches on name, size, and modification time.** Renaming or editing
  a file mid-transfer starts a new upload rather than corrupting the old one.
- **The token is the whole access control.** There is no user model, no
  revocation list. One bearer token per server run. The abuse limits bound the
  damage; they do not replace authentication.
- **Stop receiver is a network endpoint.** The desktop wrapper enables
  `/api/shutdown`, which means anyone holding the token can stop the server
  while it runs. It stays off by default, and only `desktop.py` turns it on.
  Use `app.py` directly if that bothers you.
- **Limits are per process and in memory.** Restarting resets the rate limiter
  and the reservation table, which is rehydrated from the partials on disk.
- **`OSMORELAY_MAX_CONNECTIONS` bounds concurrency, not admission.** Waitress
  queues excess connections instead of rejecting them, so a flood is slowed,
  not refused.
- **TLS is trust-on-first-use, and the human is part of it.** The server keeps
  the certificate stable and the fingerprint visible, but no code can force
  the phone owner to actually compare before accepting. A renewed fingerprint
  without an announced renewal means stop.
- **No certificate means no encryption.** TLS is off by default to avoid
  training users to click through warnings. On a network you fully control
  with a strong token, that is a defensible posture; on shared Wi-Fi, turn
  `OSMORELAY_TLS=1` on.
- **Bluetooth is discovery only.** No media crosses BLE.

## Licence

MIT