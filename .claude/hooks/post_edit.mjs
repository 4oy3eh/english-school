#!/usr/bin/env node
/**
 * PostToolUse hook: formats the file Claude just edited and reminds about docs.
 *
 * Rust files go through rustfmt, web files through oxfmt (from web/node_modules).
 * The tools come from mise, so the versions match `mise run check`.
 * A formatter failure is reported, never hidden; the hook itself always exits 0
 * so a missing tool does not block editing.
 */
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";

const projectDir = process.env.CLAUDE_PROJECT_DIR ?? process.cwd();
const input = JSON.parse(readFileSync(0, "utf8"));
const filePath = input?.tool_input?.file_path ?? "";
const messages = [];

/** Runs a command through `mise exec` and reports a failure. */
function run(label, args, cwd) {
  const result = spawnSync("mise", ["exec", "--", ...args], {
    cwd,
    encoding: "utf8",
    shell: process.platform === "win32",
    timeout: 20_000,
  });
  if (result.error) {
    messages.push(`[${label}] could not run: ${result.error.message}`);
  } else if (result.status !== 0) {
    messages.push(`[${label}] failed on ${path.basename(filePath)}:\n${result.stdout}${result.stderr}`.trim());
  }
}

const relative = path.relative(projectDir, filePath).split(path.sep).join("/");
if (filePath.endsWith(".rs")) {
  run("rustfmt", ["rustfmt", "--edition", "2024", filePath], projectDir);
} else if (relative.startsWith("web/") && /\.(tsx?|css|json|html)$/.test(filePath)) {
  run("oxfmt", ["pnpm", "exec", "oxfmt", path.relative(path.join(projectDir, "web"), filePath)], path.join(projectDir, "web"));
}

const isCode = /\.(rs|tsx?)$/.test(filePath);
if (isCode) {
  const folder = path.dirname(filePath);
  if (!existsSync(path.join(folder, "README.md")) && !existsSync(path.join(folder, "..", "README.md"))) {
    messages.push(`[docs] No README.md near ${relative}: every code folder needs one.`);
  }
  messages.push("[docs] Public API changed? Update the folder README.md and CHANGELOG.md.");
}

if (messages.length > 0) {
  console.log(messages.join("\n"));
}
process.exit(0);
