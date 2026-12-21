#!/bin/sh
# Rebuild the list of open-source Rust crates shipped in Offload
# (public/licenses/rust.txt). Run after changing Cargo.toml. The screens'
# list (web.txt) is written by `npm run build` itself.
# Needs cargo-about: cargo install cargo-about --locked --features cli
set -eu
cd "$(dirname "$0")/../src-tauri"
mkdir -p ../public/licenses
cargo about generate --workspace -m Cargo.toml about.hbs -o ../public/licenses/rust.txt
echo "Wrote public/licenses/rust.txt"
