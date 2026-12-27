# .claude/mcp

What Claude Code needs to reach the app's MCP server (`docs/MCP.md`,
`crates/server/src/mcp/`).

| File | What it does |
|---|---|
| `headers.mjs` | The `headersHelper` of both servers in `.mcp.json`: prints `{"Authorization": "Bearer <token>"}` with the worker token. `school` (the app on this PC): from `.data/ai-worker-token` (the server run from this folder), else `%LOCALAPPDATA%\EnglishSchool\ai-worker-token` (the exe). `school-server` (`--server`): from `SCHOOL_SERVER_TOKEN_FILE`, by default `~/.english-school/server-ai-worker-token`. |

Why a helper and not `${VAR}` in `.mcp.json`: Claude Code expands variables
in `url` and `headers` but reads no file, and it removes variables named with
`TOKEN`, `KEY` or `AUTH` before a project's server sees them
(<https://code.claude.com/docs/en/mcp.md>). The helper runs only once the
project folder is trusted.

## The app on a server: `school-server`

`/mcp` answers only requests from the machine it runs on, so Claude Code
reaches an app on a server through an ssh tunnel: the request leaves the
tunnel on the server itself.

1. Open the tunnel and keep it open while working (port 8099 here, the
   server's app on its own `127.0.0.1:8080`):

   ```bash
   ssh -N -L 8099:127.0.0.1:8080 root@<server>
   ```

2. Copy the server's worker token out of the repository, once (and again if
   the server makes a new one):

   ```bash
   mkdir -p ~/.english-school
   scp root@<server>:/var/lib/english-school/.data/ai-worker-token \
     ~/.english-school/server-ai-worker-token
   ```

3. Reconnect `school-server` in Claude Code (`/mcp`). Its tools are named
   `mcp__school-server__<tool>`.

Another port or address: `SCHOOL_SERVER_MCP_URL`; another token file:
`SCHOOL_SERVER_TOKEN_FILE`. Without the tunnel `school-server` shows as failed
in `/mcp`; that is expected.
