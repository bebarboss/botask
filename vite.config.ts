import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Everything is bundled locally (fonts included) — the app never loads from a CDN.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: "es2021", chunkSizeWarningLimit: 1500, assetsInlineLimit: 0 },
});
