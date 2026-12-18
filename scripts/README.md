# scripts

Helper scripts that are run by hand through mise tasks, not by the gate.

- `compile-times.sh` (`mise run compile-times`): measures Rust compile times
  (clean debug and release builds, rebuilds after one source edit, the whole
  gate) and prints one Markdown row for `docs/compile-times.md`. How to run
  it and how to read the numbers is described there.
