#!/usr/bin/env bash
# Prints which gate a change needs: `docs` when every changed file is
# Markdown (`*.md`), `full` otherwise. The reason goes to stderr.
#
# The change is the working tree (staged, unstaged and untracked files that
# are not ignored) against a base commit: CHECK_BASE when set (CI passes the
# pull request's base, or the commit before a push), else the merge base with
# origin/main. Anything unclear means `full`: no base, a base git does not
# know, no changed file at all.
#
# A rename counts as a deletion plus an addition (--no-renames), so turning
# code into a .md file still needs the full gate.
set -euo pipefail

# Prints `full` with its reason and stops.
full() {
  echo "changed-scope: $1 -> full gate" >&2
  echo full
  exit 0
}

base="${CHECK_BASE:-}"
if [ -z "$base" ]; then
  base="$(git merge-base origin/main HEAD 2>/dev/null)" ||
    full "no merge base with origin/main"
fi
git rev-parse --quiet --verify "$base^{commit}" >/dev/null ||
  full "unknown base commit '$base'"

# core.quotePath=false: a non-ASCII name comes out as is, not quoted.
changed="$(
  git -c core.quotePath=false diff --name-only --no-renames "$base" &&
    git -c core.quotePath=false ls-files --others --exclude-standard
)" || full "git could not list the changed files"
[ -n "$changed" ] || full "no changed files"

count=0
while IFS= read -r file; do
  case "$file" in
    *.md) count=$((count + 1)) ;;
    *) full "$file is not Markdown" ;;
  esac
done <<<"$changed"

echo "changed-scope: $count changed files, all Markdown -> docs gate" >&2
echo docs
