# exams

Cambridge exams as content (trial step 5a). An exam is imported from the
previous Python version's export as a **draft**. A teacher previews every
section with the answers and publishes it; only then may students get it
(domain rule 1). The lesson room of step 5b runs on published exams.

An exam has sections (a part of the paper: one stimulus such as a passage,
a recording, pictures or a pool of options) and items (the questions).
Exams belong to the school: every teacher sees and may publish them.

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The teacher routes with their OpenAPI operations. |
| `ASSETS_DIR` | `mod.rs` | `assets`, inside the server's data directory (`.data/` in development): where the pictures and recordings are kept. |
| `Level`, `Skill`, `Status` | `content.rs` | Cambridge level, the paper of a section, draft or published; stored as their serde names (`from_text`, `to_text`). |
| `Stimulus` | `content.rs` | Passage, gapped text, recording, pictures or matching pool. |
| `Item`, `ChoiceOption`, `PoolOption` | `content.rs` | Single choice, gap fill, matching, and `Unsupported` for types not shown yet (writing, colouring); `Item::parse` reads a stored item. |
| `import_exam()` | `import.rs` | Checks a file (answer keys name real options, every asset exists with an allowed extension) and stores it in one transaction; copies the assets, removing them again if the import fails. |
| `ImportError` | `import.rs` | Why an import was refused: unreadable file, wrong format, invalid content, imported before, database. |
| exams, preview, publish, files | `teacher.rs` | `GET /api/exams`, `GET /api/exams/{id}`, `POST /api/exams/{id}/publish`, `GET /api/exams/{id}/assets/{name}`. |

How content is stored:

- `exam_items.content` and `exam_sections.stimulus` keep the JSON exactly
  as imported, answer key included. The server reads only the fields it
  uses; the rest (points, spelling rules, replay limits) stays for later
  steps without a new import.
- An asset is stored as `<exam_assets.id>.<extension>` in `ASSETS_DIR`,
  never under a name from the file. SVG is not accepted: it can carry
  script and is served from our own origin.
- Files are served with `tower-http`'s `ServeFile`, which answers Range
  requests: a browser needs them to seek in a recording.
- The Cambridge papers themselves are never committed (the repository is
  public); tests write a made-up exam at run time.
