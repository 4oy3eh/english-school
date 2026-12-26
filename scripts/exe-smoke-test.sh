#!/usr/bin/env bash
# Starts dist/english-school.exe as on a clean Windows machine and checks it
# serves the app and waits for its first backup; then kills it and starts
# it again, as after a crash, with its Postgres left running; then kills it
# again, restores that backup with `restore` and starts it once more: the
# shipped pg_dump and pg_restore and their DLLs work. Prints the start
# times. Run it through `mise run exe-smoke-test` after `mise run exe`.
#
# LOCALAPPDATA points to an empty temporary folder, so the exe unpacks
# Postgres and creates its database from scratch, and nothing of an earlier
# run is reused. SERVER_ADDR keeps it off a development server's port.

set -euo pipefail

EXE="$PWD/dist/english-school.exe"
ADDR="127.0.0.1:18080"
BASE="http://$ADDR"
DATA_ROOT="$(mktemp -d)"
LOG="$DATA_ROOT/server.log"
SERVER_PID=""
# Seconds the last start took until /health answered.
STARTUP=0

# Stops the exe and the Postgres it started, whatever happened; shows the
# exe's log when the test failed, then deletes the temporary folder.
cleanup() {
  local status=$?
  if [[ -n "$SERVER_PID" ]]; then
    kill "$SERVER_PID" 2>/dev/null || true
  fi
  # The exe's Postgres outlives a killed exe; it is the only one started
  # from this folder.
  local pg_ctl
  pg_ctl="$(find "$DATA_ROOT" -name pg_ctl.exe -print -quit 2>/dev/null || true)"
  if [[ -n "$pg_ctl" ]]; then
    "$pg_ctl" stop -D "$DATA_ROOT/EnglishSchool/postgres" -m fast >/dev/null 2>&1 || true
  fi
  if ((status != 0)) && [[ -f "$LOG" ]]; then
    echo "the exe's log:" >&2
    cat "$LOG" >&2
  fi
  # Best effort: a browser the exe started (none was running, as on CI)
  # inherits LOCALAPPDATA, keeps its new profile here and holds it open.
  rm -rf "$DATA_ROOT" 2>/dev/null || true
}
trap cleanup EXIT

# Starts the exe and waits until /health answers; sets SERVER_PID and
# STARTUP (not printed: a "$(start)" subshell would lose SERVER_PID).
start() {
  local started=$SECONDS
  LOCALAPPDATA="$DATA_ROOT" SERVER_ADDR="$ADDR" "$EXE" >>"$LOG" 2>&1 &
  SERVER_PID=$!
  until curl -fsS "$BASE/health" >/dev/null 2>&1; do
    if ! kill -0 "$SERVER_PID" 2>/dev/null; then
      echo "the exe stopped before it answered" >&2
      exit 1
    fi
    if ((SECONDS - started > 180)); then
      echo "no answer from /health after 180 s" >&2
      exit 1
    fi
    sleep 1
  done
  STARTUP=$((SECONDS - started))
}

# Fails unless GET $1 answers status $2 with a body containing $3.
expect() {
  local body status
  body="$(curl -sS -w '\n%{http_code}' "$BASE$1")"
  status="${body##*$'\n'}"
  if [[ "$status" != "$2" || "$body" != *"$3"* ]]; then
    echo "GET $1: expected $2 with \"$3\", got $status" >&2
    exit 1
  fi
}

# The app, its routes, the API and the licence notices.
check_app() {
  expect /health 200 ok
  expect / 200 '<div id="root">'
  expect /lessons/1 200 '<div id="root">'
  expect /api/me 401 ''
  expect /api/no-such-route 404 ''
  expect /licenses/rust.txt 200 'Third-party Rust crates'
  expect /licenses/frontend.txt 200 'react'
}

echo "exe: $(du -m "$EXE" | cut -f1) MB"
start
echo "first start (unpack Postgres, create the database): $STARTUP s"
check_app

# The first backup comes about a minute after the start.
BACKUPS="$DATA_ROOT/EnglishSchool/backups"
waited=$SECONDS
until compgen -G "$BACKUPS/english_school-*-hourly.dump" >/dev/null; do
  if ((SECONDS - waited > 240)); then
    echo "no backup after 240 s" >&2
    exit 1
  fi
  sleep 2
done
DUMP="$(compgen -G "$BACKUPS/english_school-*-hourly.dump" | head -n 1)"
echo "first backup after $((SECONDS - waited)) s: $(basename "$DUMP")"

# A crash: the exe dies without stopping its Postgres.
kill -9 "$SERVER_PID"
wait "$SERVER_PID" 2>/dev/null || true
SERVER_PID=""
start
echo "start after a crash (Postgres left running): $STARTUP s"
check_app

# Another crash, then the restore of the exe's own backup, which stops the
# Postgres left running first.
kill -9 "$SERVER_PID"
wait "$SERVER_PID" 2>/dev/null || true
SERVER_PID=""
LOCALAPPDATA="$DATA_ROOT" "$EXE" restore "$DUMP" >>"$LOG" 2>&1
grep -q "database restored" "$LOG"
start
echo "start after a restore: $STARTUP s"
check_app
echo "smoke test passed"
