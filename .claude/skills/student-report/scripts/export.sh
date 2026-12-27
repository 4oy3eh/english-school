#!/usr/bin/env bash
# Exports what the reports to students read about some tests (groups), as
# CSV files, from a read-only session: nothing in the database changes.
#
#   export.sh OUT_DIR ASSIGNMENT_ID[,ASSIGNMENT_ID...]
#
# ES_SSH: how to reach the server, e.g. "ssh -i ~/.ssh/key root@host"; the
# app's database is then read there as its service user. Empty: psql runs
# here on DATABASE_URL.
#
# OUT_DIR holds student data: keep it in the scratchpad, never in a repo.
set -euo pipefail

out=${1:?OUT_DIR}
ids=${2:?ASSIGNMENT_IDS, comma separated}
[[ $ids =~ ^[0-9]+(,[0-9]+)*$ ]] || { echo "assignment ids: digits and commas" >&2; exit 2; }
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

ms() { echo "(extract(epoch FROM $1) * 1000)::bigint"; }

# One row per attempt: the group, the student, the level, the plan of its
# time (as `src/attempts/ledger.rs` reads it) and when it stopped.
run "select t.id as attempt_id, t.assignment_id, a.title as grp, u.username, v.level,
            $(ms t.started_at) as started_ms, t.minutes as test_minutes, s.extra_minutes,
            $(ms a.closes_at) as closes_ms,
            (select coalesce(sum(e.minutes), 0) from attempt_time_events e
              where e.attempt_id = t.id and e.kind = 'grant') as granted_minutes,
            (select $(ms 'min(e.at)') from attempt_time_events e
              where e.attempt_id = t.id and e.kind = 'submit') as submit_ms,
            g.stopped_ms
     from exam_attempts t
     join assignments a on a.id = t.assignment_id
     join assignment_students s on s.assignment_id = t.assignment_id and s.student_id = t.student_id
     join users u on u.id = t.student_id
     join exam_versions v on v.id = t.version_id
     left join attempt_gradings g on g.attempt_id = t.id
     where t.assignment_id in ($ids) order by t.assignment_id, u.username" >"$out/attempts.csv"

# Every marked item of those attempts with its answer, the key (in the
# item's content), the marks that count, the key's own marks and whether
# the teacher set them by hand.
run "select m.attempt_id, m.item_id, sec.position as spos, sec.title as section,
            coalesce(sec.reported_skill, sec.skill) as skill, i.position as ipos,
            i.content::text as content, aa.answer,
            $(ms aa.first_answered_at) as first_ms, $(ms aa.answered_at) as last_ms,
            m.awarded, m.by_key, m.max_marks, m.choice,
            (o.item_id is not null) as overridden
     from attempt_marks m
     join exam_attempts t on t.id = m.attempt_id
     join exam_items i on i.id = m.item_id
     join exam_sections sec on sec.id = i.section_id
     left join attempt_answers aa on aa.attempt_id = m.attempt_id and aa.item_id = m.item_id
     left join mark_overrides o on o.attempt_id = m.attempt_id and o.item_id = m.item_id
     where t.assignment_id in ($ids) order by m.attempt_id, sec.position, i.position" >"$out/items.csv"

# Per attempt: the status of its newest feedback job, and the newest done
# one with what it was shown (`basis`), its result and the teacher's
# approved text when it was approved from that job.
run "select t.id as attempt_id,
            (select j.status from feedback_jobs f join ai_jobs j on j.id = f.job_id
              where f.attempt_id = t.id order by f.job_id desc limit 1) as newest_status,
            d.job_id, d.basis::text as basis, d.result::text as result,
            p.feedback::text as approved
     from exam_attempts t
     left join lateral (
       select f.job_id, f.basis, j.result from feedback_jobs f join ai_jobs j on j.id = f.job_id
       where f.attempt_id = t.id and j.status = 'done' order by f.job_id desc limit 1
     ) d on true
     left join feedback_approvals p on p.attempt_id = t.id and p.job_id = d.job_id
     where t.assignment_id in ($ids) order by t.id" >"$out/feedback.csv"

wc -l "$out"/*.csv
