import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Built into ../static/app and served by Flask; `npm run dev` proxies the API
// to a receiver running on :8787 (start it with OSMORELAY_ALLOW_SHUTDOWN=0 python app.py).
export default defineConfig({
  base: "/static/app/",
  plugins: [react(), tailwindcss()],
  build: { outDir: "../static/app", emptyOutDir: true },
  server: { proxy: { "/api": "http://localhost:8787", "/qr.png": "http://localhost:8787" } },
});
