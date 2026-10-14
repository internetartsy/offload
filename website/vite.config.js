import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  base: "./",
  plugins: [svelte()],
  // The dev server is a development tool, not something to put on a network.
  // Several Vite advisories (arbitrary file read over the HMR WebSocket, the
  // server.fs.deny bypasses) are only reachable by someone who can connect to
  // it, so it stays on the loopback address and serves only this project.
  // Both are Vite's defaults; they are written out so that a later `--host`
  // is a deliberate choice rather than an accident.
  server: {
    host: "127.0.0.1",
    fs: { strict: true },
  },
  preview: {
    host: "127.0.0.1",
  },
});
