# student-review

A Claude Code skill (`SKILL.md`): a detailed review of one test for the
student to read, as one self-contained Russian HTML page per student. It
covers the Cambridge scale level, the time per part, every mistake with its
trap and a lifehack, Writing subscale by subscale, and three main tips.
Claude writes it in its own context window from the app's MCP tools. The
pages hold student data and private exam text, so they go only to the
private content repository, never here.

| File | What it holds |
|---|---|
| `SKILL.md` | The steps: what to check first (pipeline; no page for a student with anything annulled), what to gather and where, the signals to look for, how to find each mistake's cause, trap and lifehack, integrity on the page, Writing, the sections of a page, the checks before the build, the build and the report. |
| `scale.md` | The Cambridge English Scale from 2008 to 2026, the C1 Advanced and B2 First conversion points with sources, and the caveats every page repeats. |
| `scripts/build.py` | Builds the pages from a manifest: per student the saved `student_work` and the Markdown body. Draws the result table with a scale bar per paper and embeds the Geist font. Needs Python-Markdown, installed into the scratchpad. |
| `scripts/scale.py` | `Exam` per Cambridge exam (C1 Advanced, B2 First): the conversion points, the level names and how the bar is drawn. Raw mark to scale score (rounded as Cambridge does), the overall average and the level's name. |
| `scripts/page.css` | The page's style after `docs/DESIGN.md`: neutral greys and the teal accent, 18 px text, the score table stacked on phones, print rules. |

The planned MCP tools `review_page_data` and `propose_review_page`
(`docs/MCP.md`, group F) would replace the read-only SQL for answer
histories and let the teacher approve a page before the student sees it in
the app.
