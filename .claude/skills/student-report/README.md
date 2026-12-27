# student-report

A Claude Code skill (`SKILL.md`): the short Russian reports the owner
sends each student or parent by Telegram after a test, one block per
student, grouped by group. Claude writes them in its own context window,
after Writing is graded, the integrity verdicts are applied, the answers
missing from the key are decided and the feedback is written. What it reads
is student data and stays in the scratchpad, never here.

| File | What it holds |
|---|---|
| `SKILL.md` | The four steps before a report, the export, the shape of a block (marks, Хорошо, Над чем работать, Время, Списывание, На халяву), the style rules, the Russian names of the tasks, the output and two made-up examples. |
| `scripts/export.sh` | Exports some tests' attempts (time plan and stop), marked items (answer, key, marks, teacher's marks) and newest feedback, as CSV. It reads in a read-only transaction, over ssh or on a local `DATABASE_URL`. |
| `scripts/gather.py` | Builds one JSON per attempt from the CSV: group, name, exam, marks per skill, minutes used and allotted, each paper's answers and minutes, the feedback and whether it is stale. |

The Python script needs only the standard library (Python 3.11 or newer).
