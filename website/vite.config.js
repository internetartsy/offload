import { sveltekit } from "@sveltejs/kit/vite";
import adapter from "@sveltejs/adapter-vercel";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [
    sveltekit({
      adapter: adapter(),
      files: {
        assets: "public",
      },
    }),
  ],
  server: {
    host: "127.0.0.1",
    fs: { strict: true },
  },
  preview: {
    host: "127.0.0.1",
  },
});
