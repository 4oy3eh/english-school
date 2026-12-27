# student-report

A Claude Code skill (`SKILL.md`): the short Russian reports the owner
sends each student or parent by Telegram after a test, one block per
student, grouped by group. Claude writes them in its own context window,
after Writing is graded, the integrity verdicts are applied, the answers
missing from the key are decided and the feedback is written. What it reads
is student data and stays in the scratchpad, never here.

| File | What it holds |
|---|---|
| `SKILL.md` | The four steps before a report (each read from `next` of the MCP tool `student_report_data`), gathering with `list_tests`, `pipeline_status` and `student_report_data`, the shape of a block (marks, Хорошо, Над чем работать, Время, Списывание, На халяву), the style rules, the Russian names of the tasks, the output and two made-up examples. |

The data comes from the app's MCP server (`docs/MCP.md`, step 8), which
replaced the skill's SQL export and its Python script.
