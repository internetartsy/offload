import { fileURLToPath, URL } from "node:url";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { paraglideVitePlugin } from "@inlang/paraglide-js";
import license from "rollup-plugin-license";

// Tauri expects a fixed dev port and serves the built files from dist/.
const host = process.env.TAURI_DEV_HOST;

// Licences that may ship inside the app's screens (see rollup-plugin-license below).
const OPEN_LICENCES =
  /^\(?(MIT|Apache-2\.0|BSD-2-Clause|BSD-3-Clause|ISC|0BSD|MPL-2\.0|CC0-1\.0|Zlib)( (OR|AND) (MIT|Apache-2\.0|BSD-2-Clause|BSD-3-Clause|ISC|0BSD|MPL-2\.0|CC0-1\.0|Zlib))*\)?$/;

export default defineConfig({
  plugins: [
    svelte(),
    tailwindcss(),
    // Turns messages/*.json into src/lib/paraglide (generated, not committed).
    // English only for now; the plugin is read from node_modules, never fetched.
    paraglideVitePlugin({
      project: "./project.inlang",
      outdir: "./src/lib/paraglide",
      strategy: ["baseLocale"],
    }),
    // Writes dist/licenses/web.txt: the licence of every npm package that ends
    // up inside the app (MIT, BSD and the rest ask for their notice to ship).
    // Settings > Open-source licences shows it next to licenses/rust.txt.
    {
      ...license({
        thirdParty: {
          includePrivate: false,
          // A package with an unknown licence stops the build. One old copy
          // of runed (pulled in by mode-watcher) has no licence field but ships
          // an MIT LICENSE file, so the file's text counts as its licence.
          allow: {
            test: (dep) =>
              dep.license
                ? OPEN_LICENCES.test(dep.license)
                : /^\s*MIT License/.test(dep.licenseText || ""),
            failOnUnlicensed: false,
            failOnViolation: true,
          },
          output: {
            file: fileURLToPath(new URL("./dist/licenses/web.txt", import.meta.url)),
            template: (deps) =>
              "Open-source software in Offload (screens)\n" +
              "=========================================\n\n" +
              "Offload's screens are built with the npm packages below.\n" +
              deps
                .map(
                  (d) =>
                    `\n${"-".repeat(79)}\n${d.name} ${d.version}\nLicence: ${d.license || "MIT (from its LICENSE file)"}\n${"-".repeat(79)}\n\n` +
                    (
                      d.licenseText ||
                      d.noticeText ||
                      `This package ships no licence file. Its licence is ${d.license}` +
                        (d.homepage ? `, as stated at ${d.homepage}.` : ".")
                    ).trim() +
                    "\n",
                )
                .join(""),
          },
        },
      }),
      apply: "build",
    },
  ],
  resolve: {
    alias: { $lib: fileURLToPath(new URL("./src/lib", import.meta.url)) },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  build: {
    target: "safari15",
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
