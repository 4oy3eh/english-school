// Where the end-to-end run puts things: ports, paths, accounts and the
// seeded ids. Shared by the config, the seed and the tests.
import { readFileSync } from "node:fs";
import path from "node:path";

/** `web/e2e/`. */
const E2E_DIR = import.meta.dirname;

/** The repository root. */
const REPO_DIR = path.resolve(E2E_DIR, "../..");

/**
 * The server's port: not 8080, so a developer's `cargo run -p server` keeps
 * running during the gate.
 */
export const SERVER_PORT = 18080;

/** The `vite preview` port: not 5173 (`pnpm dev`) nor 4173 (its default). */
export const WEB_PORT = 14173;

/** The address of the app under test. */
export const WEB_URL = `http://127.0.0.1:${WEB_PORT}`;

/** The debug `server` binary, built by `mise run web-e2e`. */
export const SERVER_BINARY = path.join(
  process.env["CARGO_TARGET_DIR"] ?? path.join(REPO_DIR, "target"),
  "debug",
  process.platform === "win32" ? "server.exe" : "server",
);

/**
 * The working directory of the server and its commands: the server keeps
 * the exams' files in `.data/assets` under it. Gitignored.
 */
export const SERVER_DIR = path.join(E2E_DIR, ".server");

/** Saved sessions per role and the seeded ids. Gitignored. */
const AUTH_DIR = path.join(E2E_DIR, ".auth");

/** The seeded ids the tests open pages with. */
export const SEED_FILE = path.join(AUTH_DIR, "seed.json");

/** The two roles, each a seeded account of the same name. */
export type Role = "teacher" | "student";

/** The file with the logged-in session (cookie and `localStorage`) of `role`. */
export function storageStateOf(role: Role): string {
  return path.join(AUTH_DIR, `${role}.json`);
}

/** Ids the seed created. */
export interface Seed {
  /** The made-up exam, published. */
  examId: number;
  /** The made-up Movers exam of the runner's layouts (movers.ts), published. */
  moversId: number;
  /** An open lesson on it, with the student invited. */
  lessonId: number;
  /** A test of it, open now, given to the student. */
  testId: number;
}

/** Reads the seeded ids; the setup project wrote them. */
export function readSeed(): Seed {
  return JSON.parse(readFileSync(SEED_FILE, "utf8")) as Seed;
}
