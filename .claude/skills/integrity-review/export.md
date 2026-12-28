# Exporting attempts for `review.py`

The reports `behaviour_timeline` does not give yet (`writing`, `replay`,
`listening`, `timeline`, `devices`) need an export. Steps 12 and 13 of
`docs/MCP.md` move them into the app; until then:

Find the attempts: the suspect and every other attempt of the same test, since
the peers are the baseline. Read-only:

```sql
select a.id, a.assignment_id, u.username, a.started_at
from exam_attempts a join users u on u.id = a.student_id
order by a.assignment_id, a.id;
```

An attempt a reset replaced (`exam_attempts.replaced_at` set, step 7 of
`docs/MCP.md`) is kept for this review: review it on its own when asked,
but leave it out of the peers, it is no finished work. `student_work` with
`attempt` reads its answers.

Other groups often took the same Cambridge parts in a test of their own,
whose items have other ids. Add them to the export: they make the baseline
larger (nine peers instead of two). The attempts that share questions with
attempt `:a`, matched by content without the id:

```sql
begin read only;
with mine as (
  select i.content - 'id' as content
  from exam_attempts a
  join exam_sections s on s.version_id = a.version_id
  join exam_items i on i.section_id = s.id
  where a.id = :a
)
select a.id, a.assignment_id, count(*) as shared
from exam_attempts a
join exam_sections s on s.version_id = a.version_id
join exam_items i on i.section_id = s.id
where i.content - 'id' in (select content from mine) and a.id <> :a
group by a.id, a.assignment_id
order by shared desc, a.id;
rollback;
```

One or two shared questions is a generic prompt ("Write one word for gap
31."), not the same test. The reports match peers the same way: a question
by its content without the id, a part by sharing at least half its
questions, whatever the group or the version.

Then export them:

```bash
export ES_SSH="ssh -i ~/.ssh/<key> root@<server>"   # empty: local DATABASE_URL
bash .claude/skills/integrity-review/scripts/export.sh <scratchpad>/integrity 13,16,18
```

`export.sh` opens a read-only transaction and writes `attempts`, `items`,
`events`, `devices`, `sections`, `history`, `revisions`, `answers`, `seen`,
`marks`, `tracks` and `time` as CSV. An older export without
`revisions.csv`, `devices.csv`, `sections.csv` or the `para_*` columns still
loads. `sections` holds every part's text, which the paragraphs of `para`
are counted in. `devices` holds the `device_info` of the
attempts' browsers recorded in other attempts: a browser records it only
once.
