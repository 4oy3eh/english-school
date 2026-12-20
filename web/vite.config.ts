import { fileURLToPath } from "node:url";
import { lingui } from "@lingui/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// https://vite.dev/config/
export default defineConfig({
  // `macroTransform`: Lingui's native (SWC) transform of its macros, so no
  // Babel config is needed. https://lingui.dev/ref/vite-plugin
  plugins: [react(), lingui({ macroTransform: true }), tailwindcss()],
  resolve: {
    // `@/` is `src/`, as in tsconfig.app.json (shadcn/ui imports use it).
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  build: {
    // The licences of the packages bundled into the app, shipped with the
    // exe and served at /licenses/frontend.txt (Markdown inside; `.txt` so a
    // browser shows it instead of downloading it).
    license: { fileName: "licenses/frontend.txt" },
  },
  server: {
    // The dev server forwards the API to `cargo run -p server`, so the page
    // and the API share one origin and the session cookie is sent as in
    // production.
    // `ws` forwards the lesson rooms' WebSockets too.
    proxy: { "/api": { target: "http://127.0.0.1:8080", ws: true } },
  },
});
