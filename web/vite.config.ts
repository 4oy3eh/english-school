import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  server: {
    // The dev server forwards the API to `cargo run -p server`, so the page
    // and the API share one origin and the session cookie is sent as in
    // production.
    // `ws` forwards the lesson rooms' WebSockets too.
    proxy: { "/api": { target: "http://127.0.0.1:8080", ws: true } },
  },
});
