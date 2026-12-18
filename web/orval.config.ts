import { defineConfig } from "orval";

// Generates the API client from openapi.json, which `server openapi` writes.
// The output is never edited by hand: change the server, then regenerate with
// `mise run api-generate`.
export default defineConfig({
  api: {
    input: { target: "./openapi.json" },
    output: {
      target: "./src/api/generated/api.ts",
      client: "react-query",
      httpClient: "fetch",
      // Removes files of operations that no longer exist.
      clean: true,
    },
  },
});
