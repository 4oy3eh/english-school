#!/usr/bin/env bash
# Measures the Rust rebuild time after one source edit ("edit + build") and
# prints one Markdown row for docs/compile-times.md. Run it through
# `mise run compile-times`.
#
#   RUNS=3        how many runs per measurement; the median is reported
#   EDIT_FILE=... the file edited for the incremental measurements
#   STEP=...      the label of the row (for example "0 skeleton")
#
# The incremental measurements append a small function to EDIT_FILE and put
# the original file back when the script ends, also on failure or Ctrl+C.

set -euo pipefail
# Without this, a failing build inside "$(...)" would still be timed and
# reported as if it had passed.
shopt -s inherit_errexit

RUNS="${RUNS:-3}"
EDIT_FILE="${EDIT_FILE:-crates/server/src/lib.rs}"
STEP="${STEP:-unnamed}"
BACKUP="$(mktemp)"
EDIT_COUNTER=0

cp "$EDIT_FILE" "$BACKUP"
trap 'cp "$BACKUP" "$EDIT_FILE"; rm -f "$BACKUP"' EXIT

# Seconds since the epoch with milliseconds.
now() {
  date +%s.%N
}

# Runs the given command quietly and prints how long it took, in seconds.
time_command() {
  local start end
  start="$(now)"
  "$@" >/dev/null 2>&1
  end="$(now)"
  awk -v start="$start" -v end="$end" 'BEGIN { printf "%.1f\n", end - start }'
}

# Prints every run to stderr, so the spread is visible, and the median of the
# runs to stdout. The first argument is the label of the measurement.
report() {
  local label="$1"
  shift
  echo "$label: $* s" >&2
  printf '%s\n' "$@" | sort -n | awk '{ values[NR] = $1 }
    END { if (NR % 2) print values[(NR + 1) / 2];
          else printf "%.1f\n", (values[NR / 2] + values[NR / 2 + 1]) / 2 }'
}

# Changes the code the way a developer would: a new function in EDIT_FILE.
edit_source() {
  EDIT_COUNTER=$((EDIT_COUNTER + 1))
  cp "$BACKUP" "$EDIT_FILE"
  printf '\n/// Added by the compile-time benchmark.\npub fn benchmark_edit_%s() -> u32 {\n    %s\n}\n' \
    "$EDIT_COUNTER" "$EDIT_COUNTER" >>"$EDIT_FILE"
}

# Median time of a rebuild after one source edit, starting from a warm cache.
measure_incremental() {
  local label="$1" results=()
  shift
  "$@" >/dev/null 2>&1
  for _ in $(seq "$RUNS"); do
    edit_source
    results+=("$(time_command "$@")")
  done
  report "$label" "${results[@]}"
}

main() {
  local incremental_build
  incremental_build="$(measure_incremental "edit + build" cargo build --workspace --locked)"
  echo "| $STEP | $incremental_build |"
}

main
