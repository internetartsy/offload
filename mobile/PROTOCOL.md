# OsmoRelay upload protocol

Wire contract for native clients (iOS, Android). Version 1. This document is
normative: the Python server (`app.py`) and every client must agree on it.
When in doubt, the server wins and this file gets updated.

## Authentication

Every request carries the session token in one of:

- `Authorization: Bearer <token>`
- `X-Osmo-Token: <token>`
- `?token=<token>` query parameter
- `osmorelay_token` cookie (set automatically when `?token=` is used once)

Without it: `401 {"error": "missing or invalid token"}`. Comparison is
constant-time; prefixes and near-misses are rejected.

## Concepts

- An **upload** is one file, identified by a server-issued 16-hex-char `id`.
- The file is split into **chunks** (server suggests `chunk_size`, default
  2 MiB). Chunks may arrive in any order, more than once, or concurrently.
- The server tracks **received ranges** as inclusive `[start, end]` byte pairs
  and reports **missing ranges** (gaps) the client must still send.
- The **fingerprint** is an opaque client-generated string identifying a file
  across retries and page reloads. Recommended: `name:size:lastModified`.
  Same fingerprint + name + size re-attaches to the in-flight upload instead
  of starting over. Different content under the same fingerprint corrupts the
  result — the client must not reuse fingerprints across edited files.

## Endpoints

### Open or resume an upload

```
POST /api/upload/init
Content-Type: application/json

{"name": "DJI_0042.MP4", "size": 48212992, "fingerprint": "DJI_0042.MP4:48212992:1718035200"}
```

Success `200`:

```json
{"id": "43e7aae8e4934c20", "chunk_size": 2097152, "missing": [[0, 48212991]], "resumed": false}
```

`resumed: true` means the server already holds some bytes — send only `missing`.

Errors: `400` bad payload, `401` no token, `413` over the size limit
(`{"error": ..., "limit_bytes": N}`), `429` too many transfers or too fast
(`Retry-After` header, seconds).

### Check progress

```
GET /api/upload/<id>
```

Success `200`:

```json
{"id": "43e7aae8e4934c20", "name": "DJI_0042.MP4", "size": 48212992,
 "received_bytes": 4194304, "missing": [[4194304, 48212991]], "age_seconds": 12}
```

Errors: `401`, `404` unknown id.

### Send a chunk

```
POST /api/upload/<id>/chunk?offset=<N>
Content-Type: application/octet-stream

<raw bytes>
```

Success `200`:

```json
{"id": "43e7aae8e4934c20", "received_bytes": 6291456,
 "size": 48212992, "missing": [[6291456, 48212991]]}
```

`offset + len(body)` must be within `[0, size]`, else `416`. Empty body is
`400`. Errors: `401`, `404`, `429`.

### Finish

```
POST /api/upload/<id>/finalize
```

Success `201` with the file record:

```json
{"id": "63bf3c7626f9", "name": "DJI_0042.MP4", "original": "DJI_0042.MP4",
 "bytes": 48212992, "kind": "video", "mime": "video/mp4",
 "received_at": "2026-10-11T19:22:27+00:00", "elapsed": 41.2,
 "path": "/data/inbox/DJI_0042.MP4", "imported_to": "/Osmo/video/DJI_0042.MP4"}
```

`imported_to` is `null` when no library is configured. Incomplete uploads get
`409 {"error": "upload is incomplete", "missing": [...]}` — keep sending.
Finalizing twice: the second `POST` returns `404` (the partial is gone).

## Client algorithm

```
init(name, size, fingerprint) -> (id, chunk_size, missing)
rounds = 0
while missing is not empty and rounds < MAX_ROUNDS:
    for [start, end] in missing:
        for offset in start..end step chunk_size:
            PUT chunk[offset : min(offset+chunk_size, end+1)] with retry+backoff
            (a failed chunk aborts the round, not the upload)
    missing = GET state(id).missing
    rounds += 1
if missing is not empty: fail ("upload incomplete")
record = POST finalize(id)
```

- Retry a single chunk up to 4 times with exponential backoff (400ms × 2ⁿ).
- Re-read `missing` from the server between rounds; never trust local math
  alone — the server is the source of truth.
- `kind` is derived server-side from the extension
  (`video`/`photo`/`audio`/`other`); clients must not rely on their own mapping.

## Single-shot upload (scripts only)

```
POST /api/upload   (multipart/form-data, field "file")
```

No resume, no progress. For scripts and one-off transfers, not for apps.

## Rate limits and caps

- Reads 2/s (burst 20), chunks 8/s (burst 40), writes 0.5/s (burst 12),
  BLE scans 1/30s (burst 2). Over budget: `429` with `Retry-After`.
- Max file size, concurrent transfers, and reserved disk are server-configured
  and advertised at `GET /api/status` → `limits`. Oversize: `413`.
- `X-Forwarded-For` is ignored for rate limiting. Do not send it expecting
  per-device budgets.