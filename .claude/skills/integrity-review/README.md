# integrity-review

A Claude Code skill (`SKILL.md`): an integrity review of finished test
attempts, run by Claude Code in its own context window, beside the app
(`docs/IDEAS.md`, "Integrity analysis by Claude Code"). The app holds no
LLM key for it. What it reads is student data and stays in the scratchpad,
never here.

The skill learns from the owner. The owner's verdicts on past cases and the
rules distilled from them name students, so they live in the private
content repository, in `../english-school-content/students/integrity/`
(`cases.md`, `rules.md`). The skill reads them before it weighs any sign
and appends each new verdict there. Without that folder it says so and
uses its default signs.

| File | What it holds |
|---|---|
| `SKILL.md` | The steps: read the owner's past verdicts and rules first, screen the test with `integrity_flags` and inspect the flagged students, export, the reports, the signs (strong, medium, honest work), a pointer to `limits.md`, the report with a confidence level, the review recorded in the app (`flag_student`, `withdraw_flag` through MCP), the oral checks, and recording the owner's verdict on a new case. |
| `export.md` | Finding the attempts and their peers of other tests (read-only SQL), and running `export.sh`, on an app older than step 13 whose `behaviour_timeline` lacks some reports (the exam server's build). |
| `listening.md` | The `listening` report against the clue files of the content repository (before, in time, far; during, right after, late and far after the end; batches after the part; the chance of guessing) and its sign. |
| `limits.md` | The known limits of the data, read before the report: what the events cannot show (a page translation included). |
| `scripts/export.sh` | Exports some attempts' events, answers, answer events, answer revisions, marks, parts seen, tracks and time, as CSV. It reads in a read-only transaction, over ssh or on a local `DATABASE_URL`. |
| `scripts/review.py` | `Data`, `Event`, `Step` (a revision replayed) and the reports: `away` (each leave and the minute after return), `parts` (pace and marks against the peers), `writing` (speed, saves and pauses placed in the text, exactly from the revisions), `replay` (every save of an answer, the text at each pause), `listening` (answers while the recording played or after, and each answer against the moments its answer is heard, from the content repository's clue files, matched by content: before, in time or far, counted during, right after, late and far after the recording, with batches after the part and the chance of guessing the right before and far ones), `timeline` (answers given while the page was translated marked), `where`, `devices`, `translated` (each translation of the page by the browser and the questions answered during it, annulled since the app blocks translation), `returns` (answers right after a return, faster than the question can be read) and `pace` (each read part's time against the same part in other attempts, other groups and versions included, and a pace inversion). Peers are matched by a question's content without its id (`content_key`), a part by sharing half its questions (`same_parts`). |

The Python script needs only the standard library (Python 3.11 or newer).
