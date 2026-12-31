import { fileURLToPath, URL } from "node:url";
import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Component tests (`npm run test:components`): Svelte components and the
// modules that need a DOM, in jsdom. They are named *.spec.js so the
// `node --test` layout tests (*.test.js) stay separate. Nothing here touches
// the computer: no Tauri, no files outside the repo, no network.
export default defineConfig({
  plugins: [svelte({ compilerOptions: { hmr: false } })],
  resolve: {
    alias: { $lib: fileURLToPath(new URL("./src/lib", import.meta.url)) },
    conditions: ["browser"],
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.spec.js"],
    // `npm run coverage`: which screen code the component tests run. A
    // report only, with no minimum yet, so it never blocks a change.
    coverage: {
      provider: "v8",
      include: ["src/**/*.{js,svelte}"],
      exclude: ["src/**/*.{test,spec}.js", "src/lib/paraglide/**", "src/lib/components/ui/**"],
      reporter: ["text-summary", "html"],
      reportsDirectory: "coverage",
    },
  },
});
