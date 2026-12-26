# scripts

Helper scripts behind mise tasks.

- `api-codegen-check.sh` (`mise run api-codegen-check`, part of the gate):
  regenerates `web/openapi.json` and the orval client in
  `web/src/api/generated/`, then fails if the committed files differ or a
  file appeared or vanished.

Run by hand, not by the gate:

- `build-exe.sh` (`mise run exe`, Windows): builds the web app, writes the
  Rust crates' licence notices with `cargo-about` (`packaging/`), lints and
  builds the server with the `bundle` feature and copies it to
  `dist/english-school.exe`. CI runs it on Windows.
- `exe-smoke-test.sh` (`mise run exe-smoke-test`, after `mise run exe`):
  starts the exe with `LOCALAPPDATA` pointing at an empty temporary folder,
  checks `/health`, the app, its routes, the API and the licence files,
  waits for its first backup (about a minute), kills it and starts it again
  with its Postgres left running, then kills it again, restores that backup
  with `restore` and starts it once more; prints the exe's size and the
  start times. CI runs it on Windows.
- `compile-times.sh` (`mise run compile-times`): measures the rebuild after
  one source edit (edit + build, median of three) and prints one Markdown
  row for `docs/compile-times.md`, which describes how to run it.
