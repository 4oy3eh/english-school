# server

The HTTP server of the platform (Axum on Tokio).

| Item | Where | What it does |
|---|---|---|
| `router()` | `src/lib.rs` | Builds the application router with every route. |
| `main` | `src/main.rs` | Sets up logging, binds `SERVER_ADDR` (default `127.0.0.1:8080`), serves until Ctrl+C. |

Routes:

| Route | Answer |
|---|---|
| `GET /health` | `ok` while the process can serve requests |

Logging level: `RUST_LOG` (default `info`).
