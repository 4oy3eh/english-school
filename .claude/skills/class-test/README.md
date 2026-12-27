# class-test

A Claude Code skill (`SKILL.md`): a test for one class from the teacher's
ChatGPT answer about it, mixing real Cambridge tasks with short tasks
Claude writes on the class's words (owner, 2026-12-24; `docs/DECISIONS.md`,
"Mixed tests"). What it makes lives in the private content repository, never
here.

| File | What it holds |
|---|---|
| `SKILL.md` | The steps: the answer saved verbatim, books for the level (or a request for them), which parts Claude writes and which come from a book, the notice pictures, the exam file imported into the app as a draft with the MCP tools `import_exam_draft` and `edit_exam_draft` (a throwaway import only without the app), the exam's README, the hand-over. |
| `scripts/render_pages.py` | `render`: PDF pages to PNG at 110 dpi, to read scanned books. |
| `scripts/crop_pages.py` | `crop`: pictures cut from PDF pages at 220 dpi, boxes measured on the 110-dpi renders. |
| `scripts/exam_items.py` | `Exam`: builds the importer's JSON (choice, a choice Claude wrote with its options in a seeded random order, gap, writing task, stimuli, sections) and writes it as a draft. |
| `scripts/shoot_cards.mjs` | Each card of a notice-cards file to a transparent PNG named by its `data-name`, with Playwright from `web/`. |
| `templates/notice-cards.html` | Six kinds of notice drawn like the real paper: a pinned notice, a phone message, a sign, an email window, a flyer, a handwritten note. |

The Python scripts need PyMuPDF (`fitz`) and Pillow.
