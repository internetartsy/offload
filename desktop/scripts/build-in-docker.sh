#!/bin/sh
# Build the Ubuntu and Windows installers on a Mac (or any machine with
# Docker), in throwaway Ubuntu x86-64 containers:
#   Ubuntu   offload_amd64.deb + Offload.AppImage
#   Windows  Offload-Setup.exe (NSIS; cross-compiled with cargo-xwin)
# The repo is mounted read-only and copied inside, so the host's
# node_modules and target folders are never touched. Installers land in
# desktop/dist-installers/. CI (build.yml) remains the source of signed
# release builds; these are unsigned local builds for testing.
#
#   npm run installers            # both
#   npm run installers:linux      # Ubuntu only
#   npm run installers:windows    # Windows only
set -e
cd "$(dirname "$0")/.."
WHAT="${1:-all}"
OUT="$PWD/dist-installers"
mkdir -p "$OUT"
REPO="$(cd .. && pwd)"

# Ubuntu installers are built on 22.04 (oldest supported, see above); the
# Windows installer on 24.04, whose NSIS (3.09) has the Win\RestartManager.nsh
# Tauri's installer script needs (22.04 ships 3.08 without it). Each gets its
# own cache volumes so the two toolchains never mix.
build() {
docker run --rm --platform linux/amd64 \
  -v "$REPO":/src:ro -v "$OUT":/out \
  -v "offload-cargo-home-$2":/root/.cargo -v "offload-rustup-$2":/root/.rustup -v "offload-target-$2":/work/src-tauri/target \
  -e WHAT="$2" -e APPIMAGE_EXTRACT_AND_RUN=1 \
  "$1" bash -euo pipefail -c '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq curl ca-certificates build-essential pkg-config file rsync xz-utils \
      libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libdbus-1-dev libssl-dev \
      nsis lld llvm clang >/dev/null
    curl -fsSL https://deb.nodesource.com/setup_24.x | bash - >/dev/null
    apt-get install -y -qq nodejs >/dev/null
    # Rust, its downloads and the compiled output live in Docker volumes, so a
    # second run neither re-downloads nor recompiles from scratch.
    [ -x "$HOME/.cargo/bin/cargo" ] || curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
    . "$HOME/.cargo/env"

    rsync -a --exclude node_modules --exclude src-tauri/target --exclude dist-installers /src/desktop/ /work/
    cd /work && npm ci --no-audit --no-fund

    if [ "$WHAT" = all ] || [ "$WHAT" = linux ]; then
      # Each installer is copied as soon as it exists, so one failing step
      # never throws away another that worked.
      # The target folder is a cache volume kept between runs, so clear old
      # packages first: two versions side by side make cp fail.
      rm -rf src-tauri/target/release/bundle
      npm run tauri build -- --bundles deb
      cp src-tauri/target/release/bundle/deb/*.deb /out/offload_amd64.deb
      # The AppImage step downloads its tools from GitHub, which can time
      # out; try it three times, and keep the .deb either way.
      for try in 1 2 3; do
        if npm run tauri build -- --bundles appimage; then
          cp src-tauri/target/release/bundle/appimage/*.AppImage /out/Offload.AppImage
          break
        fi
        echo "AppImage attempt $try failed; retrying" >&2
        sleep 10
      done
    fi

    if [ "$WHAT" = all ] || [ "$WHAT" = windows ]; then
      rustup target add x86_64-pc-windows-msvc >/dev/null
      command -v cargo-xwin >/dev/null || cargo install --locked cargo-xwin >/dev/null
      rm -rf src-tauri/target/x86_64-pc-windows-msvc/release/bundle
      npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
      cp src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/*-setup.exe /out/Offload-Setup.exe
    fi
    ls -la /out
  '
}

case "$WHAT" in
  linux) build ubuntu:22.04 linux ;;
  windows) build ubuntu:24.04 windows ;;
  *) build ubuntu:22.04 linux && build ubuntu:24.04 windows ;;
esac
