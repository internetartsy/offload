#!/bin/sh
# Tauri's --runner calls this in place of cargo: build with cargo-auditable,
# which records the exact crate list inside each installer's binary, so a
# shipped build can be checked against advisories published later
# (`cargo audit bin <path to the app binary>`).
# Needs `cargo install cargo-auditable --locked`.
exec cargo auditable "$@"
