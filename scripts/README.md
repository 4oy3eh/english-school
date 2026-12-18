# scripts

Helper scripts behind mise tasks.

- `api-codegen-check.sh` (`mise run api-codegen-check`, part of the gate):
  regenerates `web/openapi.json` and the orval client in
  `web/src/api/generated/`, then fails if the committed files differ or a
  file appeared or vanished.

Run by hand, not by the gate:

- `compile-times.sh` (`mise run compile-times`): measures Rust compile times
  (clean debug and release builds, rebuilds after one source edit, the whole
  gate) and prints one Markdown row for `docs/compile-times.md`. How to run
  it and how to read the numbers is described there.
