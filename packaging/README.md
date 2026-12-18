# packaging

Configuration for building the exe (`mise run exe`, `scripts/build-exe.sh`).

| File | What it is |
|---|---|
| `about.toml` | `cargo-about` settings: the accepted licences (the ones `deny.toml` allows, which stays the gate), the Windows target only, no dev or build-script dependencies, our own crates skipped. |
| `licenses.hbs` | Template of `/licenses/rust.txt`: each licence's text with the crates it covers, as plain text. |

The npm packages' notices come from Vite (`build.license` in
`web/vite.config.ts`), Postgres's own from its archive.
