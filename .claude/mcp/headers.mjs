#!/usr/bin/env node
/**
 * `headersHelper` of the `school` MCP server in `.mcp.json`: prints the
 * `Authorization` header with the app's worker token, read from the file the
 * server writes at its start. Claude Code runs it from the project folder at
 * each connection and again after a 401, so a new token is picked up without
 * a restart; the token itself is never written into the repository.
 *
 * The token file: `.data/ai-worker-token` (the server started with
 * `cargo run -p server` from this folder), else
 * `%LOCALAPPDATA%\EnglishSchool\ai-worker-token` (the exe).
 */
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";

const FILE = "ai-worker-token";
const candidates = [path.resolve(".data", FILE)];
if (process.env.LOCALAPPDATA) {
  candidates.push(path.join(process.env.LOCALAPPDATA, "EnglishSchool", FILE));
}

const found = candidates.find((candidate) => existsSync(candidate));
if (!found) {
  process.stderr.write(
    `no ${FILE} in ${candidates.join(" or ")}: start the app once, it writes the token\n`,
  );
  process.exit(1);
}
const token = readFileSync(found, "utf8").trim();
process.stdout.write(JSON.stringify({ Authorization: `Bearer ${token}` }));
