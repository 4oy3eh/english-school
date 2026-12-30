// Impeccable's detector on the rendered page, logged in as the test's role.
// Each worker's Chromium opens a DevTools port; the detector attaches to the
// test's page through it (`impeccable detect --cdp`) and scans it as shown,
// at the viewport of the project. Telemetry is off (DO_NOT_TRACK and
// `.impeccable/config.json`); docs/DECISIONS.md, "Impeccable".
import { execFile } from "node:child_process";
import { createRequire } from "node:module";
import { createServer } from "node:net";
import path from "node:path";
import type { Page } from "@playwright/test";
import { test as base } from "./accounts.ts";

/** The npm launcher of the pinned detector; it runs the platform's engine. */
const LAUNCHER = createRequire(import.meta.url).resolve("impeccable/cli/bin/cli.js");

/** The repository root: the detector reads `.impeccable/config.json` there. */
const REPO_DIR = path.resolve(import.meta.dirname, "../..");

/** One finding of the detector's JSON output (the fields we print). */
interface Finding {
  /** The rule id, for example `gradient-text`. */
  antipattern: string;
  /** The element, as a CSS selector. */
  selector?: string;
  /** What the detector saw, for example `9px body text`. */
  snippet?: string;
}

/** A free local port, for Chromium's DevTools endpoint. */
function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      server.close(() =>
        typeof address === "object" && address !== null
          ? resolve(address.port)
          : reject(new Error("no port for the DevTools endpoint")),
      );
    });
  });
}

/**
 * Playwright's `test` with each worker's Chromium on a DevTools port
 * (`cdpPort`), so the detector can attach to the page under test.
 */
export const test = base.extend<object, { cdpPort: number }>({
  cdpPort: [
    // oxlint-disable-next-line no-empty-pattern -- Playwright reads a fixture's dependencies from this pattern; this one has none
    async ({}, use) => {
      await use(await freePort());
    },
    { scope: "worker" },
  ],
  browser: [
    async ({ playwright, browserName, launchOptions, cdpPort }, use) => {
      if (browserName !== "chromium") {
        throw new Error(`the detector attaches to Chromium only, not ${browserName}`);
      }
      const browser = await playwright.chromium.launch({
        ...launchOptions,
        args: [...(launchOptions.args ?? []), `--remote-debugging-port=${cdpPort}`],
      });
      await use(browser);
      await browser.close();
    },
    // As Playwright's own `browser` fixture (playwright/lib/index.js): launch
    // and close are not a test's work, so the 30 s test timeout does not
    // bound them (the launch has its own). With it, closing every worker's
    // browser at once under the gate's load failed the run ("Fixture
    // browser timeout of 30000ms exceeded during teardown", 2026-12-26).
    { scope: "worker", timeout: 0 },
  ],
});

/** Runs the launcher; resolves with its exit code and output, whatever the code. */
function detect(args: string[]): Promise<{ code: number; stdout: string; stderr: string }> {
  return new Promise((resolve) => {
    const env = {
      ...process.env,
      DO_NOT_TRACK: "1",
      // The launcher would copy the engine into ~/.impeccable; it runs it
      // from node_modules as it is.
      IMPECCABLE_NO_ENGINE_CONSOLIDATION: "1",
    };
    execFile(
      process.execPath,
      [LAUNCHER, ...args],
      { cwd: REPO_DIR, env },
      (error, stdout, stderr) => {
        const code = error === null ? 0 : typeof error.code === "number" ? error.code : -1;
        resolve({ code, stdout, stderr });
      },
    );
  });
}

/**
 * The detector's findings on `page` as `rule: element (what it saw)`; an
 * empty list when it is clean. Throws when the page could not be scanned,
 * so a broken scan fails the test instead of passing it.
 */
export async function impeccableFindings(page: Page, cdpPort: number): Promise<string[]> {
  const args = ["detect", "--cdp", String(cdpPort), "--target", page.url(), "--json"];
  const { code, stdout, stderr } = await detect(args);
  if (code === 0) {
    return [];
  }
  if (code !== 2) {
    throw new Error(`impeccable could not scan ${page.url()} (exit ${code}): ${stderr.trim()}`);
  }
  return (JSON.parse(stdout) as Finding[]).map(
    (finding) =>
      `${finding.antipattern}: ${finding.selector ?? "?"}` +
      (finding.snippet === undefined ? "" : ` (${finding.snippet})`),
  );
}
