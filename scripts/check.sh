#!/usr/bin/env bash
# The gate behind `mise run check`: the docs gate (`mise run check-docs`) when
# the change touches only Markdown, the full gate (`mise run check-full`)
# otherwise. scripts/changed-scope.sh decides; CI runs this same command.
set -euo pipefail

scope="$(bash scripts/changed-scope.sh)"
exec mise run "check-$scope"
