# .claude/mcp

What Claude Code needs to reach the app's MCP server (`docs/MCP.md`,
`crates/server/src/mcp/`).

| File | What it does |
|---|---|
| `headers.mjs` | The `headersHelper` of the `school` server in `.mcp.json`: prints `{"Authorization": "Bearer <token>"}` with the worker token from `.data/ai-worker-token` (the server run from this folder), else `%LOCALAPPDATA%\EnglishSchool\ai-worker-token` (the exe). |

Why a helper and not `${VAR}` in `.mcp.json`: Claude Code expands variables
in `url` and `headers` but reads no file, and it removes variables named with
`TOKEN`, `KEY` or `AUTH` before a project's server sees them
(<https://code.claude.com/docs/en/mcp.md>). The helper runs only once the
project folder is trusted.
