// Playwright with axe on the main pages, against the production build and
// the real server. Run it with `mise run web-e2e` (web/e2e/README.md).
import { existsSync, mkdirSync } from "node:fs";
import path from "node:path";
import { defineConfig, devices } from "@playwright/test";
import { SERVER_BINARY, SERVER_DIR, SERVER_PORT, WEB_PORT, WEB_URL } from "./env.ts";

// `dev-db` owns the database: without it the server would start an
// embedded Postgres of its own, which Playwright's kill would orphan on
// Windows.
if (process.env["DATABASE_URL"] === undefined) {
  throw new Error("DATABASE_URL is not set: run the tests with `mise run web-e2e`");
}
if (!existsSync(SERVER_BINARY)) {
  throw new Error(`${SERVER_BINARY} is missing: run the tests with \`mise run web-e2e\``);
}
mkdirSync(SERVER_DIR, { recursive: true });

/** Each page at a phone's width and at a desktop's. */
const VIEWPORTS = {
  phone: { width: 375, height: 812 },
  desktop: { width: 1440, height: 900 },
};

export default defineConfig({
  testDir: ".",
  outputDir: "../test-results",
  fullyParallel: true,
  forbidOnly: process.env["CI"] !== undefined,
  reporter: process.env["CI"] === undefined ? "list" : [["list"], ["github"]],
  use: {
    baseURL: WEB_URL,
    locale: "en-US",
    trace: "retain-on-failure",
  },
  projects: [
    { name: "seed", testMatch: "seed.setup.ts" },
    ...Object.entries(VIEWPORTS).map(([name, viewport]) => ({
      name,
      testMatch: "*.spec.ts",
      dependencies: ["seed"],
      use: { ...devices["Desktop Chrome"], viewport },
    })),
  ],
  webServer: [
    {
      name: "server",
      command: `"${SERVER_BINARY}"`,
      cwd: SERVER_DIR,
      env: { SERVER_ADDR: `127.0.0.1:${SERVER_PORT}` },
      url: `http://127.0.0.1:${SERVER_PORT}/health`,
      reuseExistingServer: false,
      stdout: "ignore",
    },
    {
      name: "web",
      // The build in dist/ (`vite build`), with /api forwarded to the
      // server above (`API_TARGET`, vite.config.ts).
      command: `pnpm exec vite preview --host 127.0.0.1 --port ${WEB_PORT} --strictPort`,
      cwd: path.resolve(import.meta.dirname, ".."),
      env: { API_TARGET: `http://127.0.0.1:${SERVER_PORT}` },
      url: WEB_URL,
      reuseExistingServer: false,
    },
  ],
});
