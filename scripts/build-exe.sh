#!/usr/bin/env bash
# Builds dist/english-school.exe, the one exe for a teacher's PC: the server
# with the Postgres archive and the built web app inside (feature `bundle`).
# Run it through `mise run exe`, on Windows.
#
# The build downloads the Postgres archive set by POSTGRESQL_VERSION in
# .cargo/config.toml once (cached in ~/.theseus/postgresql/); set
# GITHUB_TOKEN to lift GitHub's anonymous rate limit.

set -euo pipefail

# The web app, with the licences of its packages (vite.config.ts).
(cd web && pnpm run build)

# The licences of the Rust crates, next to them in the app.
cargo about generate --fail \
  --config packaging/about.toml \
  --manifest-path crates/server/Cargo.toml --features bundle \
  --output-file web/dist/licenses/rust.txt \
  packaging/licenses.hbs

# The gate lints the default build only; the bundle's code is linted here.
cargo clippy --locked -p server --all-targets --features bundle -- -D warnings
cargo build --locked --release -p server --features bundle

mkdir -p dist
cp target/release/server.exe dist/english-school.exe
echo "dist/english-school.exe: $(du -m dist/english-school.exe | cut -f1) MB"
