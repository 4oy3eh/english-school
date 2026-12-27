#!/usr/bin/env node
/**
 * `headersHelper` of the app's MCP servers in `.mcp.json`: prints the
 * `Authorization` header with the app's worker token, read from a file.
 * Claude Code runs it from the project folder at each connection and again
 * after a 401, so a new token is picked up without a restart; the token
 * itself is never written into the repository.
 *
 * - `school` (no argument): the app on this PC. The token file is
 *   `.data/ai-worker-token` (the server started with `cargo run -p server`
 *   from this folder), else `%LOCALAPPDATA%\EnglishSchool\ai-worker-token`
 *   (the exe).
 * - `school-server` (`--server`): the app on a server, reached through an
 *   ssh tunnel. Its token, copied from the server, is in
 *   `SCHOOL_SERVER_TOKEN_FILE`, by default
 *   `~/.english-school/server-ai-worker-token` (outside the repository).
 */
import { existsSync, readFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";

const FILE = "ai-worker-token";

/** The token files to try for this server, first one first. */
function candidates() {
  if (process.argv.includes("--server")) {
    return [
      process.env.SCHOOL_SERVER_TOKEN_FILE ??
        path.join(os.homedir(), ".english-school", `server-${FILE}`),
    ];
  }
  const local = [path.resolve(".data", FILE)];
  if (process.env.LOCALAPPDATA) {
    local.push(path.join(process.env.LOCALAPPDATA, "EnglishSchool", FILE));
  }
  return local;
}

const tried = candidates();
const found = tried.find((candidate) => existsSync(candidate));
if (!found) {
  process.stderr.write(
    `no ${FILE} in ${tried.join(" or ")}: start the app once, it writes the token` +
      " (for a server, copy its token there)\n",
  );
  process.exit(1);
}
const token = readFileSync(found, "utf8").trim();
process.stdout.write(JSON.stringify({ Authorization: `Bearer ${token}` }));
