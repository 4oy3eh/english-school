import { fileURLToPath } from "node:url";
import { lingui } from "@lingui/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { cssLicenses } from "./cssLicenses.ts";

/** Where the licence notices of the bundled packages go. */
const LICENSE_FILE = "licenses/frontend.txt";

// https://vite.dev/config/
export default defineConfig({
  // `macroTransform`: Lingui's native (SWC) transform of its macros, so no
  // Babel config is needed. https://lingui.dev/ref/vite-plugin
  plugins: [
    react(),
    lingui({ macroTransform: true }),
    tailwindcss(),
    // Packages that reach the app only through `@import` in src/index.css:
    // build.license (JS bundle only) would leave their notices out.
    cssLicenses(LICENSE_FILE, ["tailwindcss", "tw-animate-css", "shadcn"]),
  ],
  resolve: {
    // `@/` is `src/`, as in tsconfig.app.json (shadcn/ui imports use it).
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  build: {
    // The licences of the packages bundled into the app, shipped with the
    // exe and served at /licenses/frontend.txt (Markdown inside; `.txt` so a
    // browser shows it instead of downloading it).
    license: { fileName: LICENSE_FILE },
  },
  server: {
    // The dev server forwards the API to `cargo run -p server`, so the page
    // and the API share one origin and the session cookie is sent as in
    // production.
    // `ws` forwards the lesson rooms' WebSockets too. `vite preview` uses
    // the same proxy; the end-to-end tests point it at their own server
    // with `API_TARGET` (web/e2e/README.md).
    proxy: {
      "/api": { target: process.env["API_TARGET"] ?? "http://127.0.0.1:8080", ws: true },
    },
  },
});
