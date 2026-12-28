#!/usr/bin/env bash
# Exports what the integrity review reads about some attempts, as CSV files,
# from a read-only session: nothing on the server changes.
#
#   export.sh OUT_DIR ATTEMPT_ID[,ATTEMPT_ID...]
#
# ES_SSH: how to reach the server, e.g. "ssh -i ~/.ssh/key root@host"; the
# app's database is then read there as its service user. Empty: psql runs
# here on DATABASE_URL.
#
# OUT_DIR holds student data: keep it in the scratchpad, never in a repo.
set -euo pipefail

out=${1:?OUT_DIR}
ids=${2:?ATTEMPT_IDS, comma separated}
[[ $ids =~ ^[0-9]+(,[0-9]+)*$ ]] || { echo "attempt ids: digits and commas" >&2; exit 2; }
mkdir -p "$out"

run() {
  local sql="COPY ($1) TO STDOUT WITH CSV HEADER;"
  if [[ -n ${ES_SSH:-} ]]; then
    # The query goes on stdin, so no quoting crosses ssh.
    $ES_SSH "sudo -u english-school env PGOPTIONS='-c default_transaction_read_only=on' \
      psql -X -q -v ON_ERROR_STOP=1 'postgres:///english_school?host=/var/run/postgresql'" <<<"$sql"
  else
    PGOPTIONS='-c default_transaction_read_only=on' \
      psql -X -q -v ON_ERROR_STOP=1 "${DATABASE_URL:?DATABASE_URL}" <<<"$sql"
  fi
}

run "select a.id as attempt_id, a.assignment_id, a.student_id, u.username, a.started_at, a.minutes
     from exam_attempts a join users u on u.id = a.student_id
     where a.id in ($ids) order by a.id" >"$out/attempts.csv"

# Every item of each attempt's exam version, in the order the student met them.
run "select a.id as attempt_id, s.id as section_id, s.position as spos, s.title, s.skill,
            i.id as item_id, i.position as ipos, i.content::text as content
     from exam_attempts a
     join exam_sections s on s.version_id = a.version_id
     join exam_items i on i.section_id = s.id
     where a.id in ($ids) order by a.id, s.position, i.position" >"$out/items.csv"

# Moves between parts (`part`, `section_id`; none: the review), questions
# opened (`open`) and a browser's screen and model (`device_info`, once per
# browser: maybe in another attempt, joined by `device`), since step 3.5b.
# Paragraphs of a part's long text on screen (`para`, `section_id`,
# `para_from`..`para_to` from 0, counted in `sections.csv`'s text), since
# step 3.5c. The text of a refused paste (`paste_blocked`, `refused_text`,
# the first 4000 code points), the browser's translation of the page
# (`translated` with `translated_to` and `detected_by`, then `untranslated`),
# and how a field's text arrived (`input_stats`, a JSON array of seven
# counts; `review.py`, STATS), since 2026-12-28: read through `to_jsonb`, so
# a server not updated yet gives empty columns instead of an error.
run "select attempt_id, page, seq, kind, page_ms, item_id, chars, input_type, scripted,
            device, user_agent, section_id, model, screen_w, screen_h, dpr_pct, para_from, para_to,
            to_jsonb(e)->>'refused_text' as refused_text,
            to_jsonb(e)->>'translated_to' as translated_to,
            to_jsonb(e)->>'detected_by' as detected_by,
            to_jsonb(e)->>'input_stats' as input_stats, received_at
     from integrity_events e where attempt_id in ($ids) order by attempt_id, page, seq" >"$out/events.csv"

# The device info of the browsers these attempts used, recorded in any
# attempt (a browser records it once), in the same columns.
run "select attempt_id, page, seq, kind, page_ms, item_id, chars, input_type, scripted,
            device, user_agent, section_id, model, screen_w, screen_h, dpr_pct, para_from, para_to,
            to_jsonb(e)->>'refused_text' as refused_text,
            to_jsonb(e)->>'translated_to' as translated_to,
            to_jsonb(e)->>'detected_by' as detected_by,
            to_jsonb(e)->>'input_stats' as input_stats, received_at
     from integrity_events e
     where kind = 'device_info' and attempt_id not in ($ids)
       and device in (select device from integrity_events where attempt_id in ($ids))" >"$out/devices.csv"

# Every part of each attempt's exam version with its text (none for a
# recording or pictures), which the paragraphs of `para` events count in.
run "select distinct s.id as section_id, s.position as spos, s.title, s.skill,
            s.stimulus->>'text' as text
     from exam_attempts a join exam_sections s on s.version_id = a.version_id
     where a.id in ($ids) order by s.id" >"$out/sections.csv"

# The answer events grading wrote: one per item at the hand-in (and a
# teacher's change of a mark), not every save.
run "select attempt_id, exam_item_id as item_id, answer, correct, response_ms, answered_at, replaces
     from answer_events where attempt_id in ($ids) order by attempt_id, id" >"$out/history.csv"

# Every save of an answer as one splice in code points (step 3.5a):
# text[:pos] + ins + text[pos + del:], replayed from "" in revision order.
run "select attempt_id, item_id, revision, at, pos, del, ins
     from answer_revisions where attempt_id in ($ids) order by attempt_id, item_id, revision" >"$out/revisions.csv"

run "select attempt_id, item_id, answer, revision, first_answered_at, answered_at
     from attempt_answers where attempt_id in ($ids)" >"$out/answers.csv"

run "select attempt_id, section_id, first_seen_at
     from attempt_sections_seen where attempt_id in ($ids)" >"$out/seen.csv"

run "select attempt_id, item_id, awarded, max_marks, by_key
     from attempt_marks where attempt_id in ($ids)" >"$out/marks.csv"

run "select attempt_id, section_id, plays_started, phase, position_ms, errors, changed_at
     from attempt_tracks where attempt_id in ($ids)" >"$out/tracks.csv"

run "select attempt_id, kind, minutes, at
     from attempt_time_events where attempt_id in ($ids) order by attempt_id, id" >"$out/time.csv"

wc -l "$out"/*.csv
