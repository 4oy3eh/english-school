#!/usr/bin/env bash
# Regenerates web/openapi.json and the API client (mise run api-generate) and
# fails when that changed anything: the committed files must match the
# server's handlers. Run from the repository root.
set -euo pipefail

generated=(web/openapi.json web/src/api/generated)

mise run api-generate

changes=$(git status --porcelain --untracked-files=all -- "${generated[@]}")
if [ -n "$changes" ]; then
  echo "The OpenAPI document or the generated API client is out of date:" >&2
  echo "$changes" >&2
  git --no-pager diff --stat -- "${generated[@]}" >&2
  echo "Run 'mise run api-generate' and commit the result." >&2
  exit 1
fi
echo "OpenAPI document and API client are up to date."
