# exams

Cambridge exams as content (trial step 5a). An exam is imported from the
previous Python version's export, or from our own export, as a **draft**:
with `server import-exam` or through the browser. A teacher previews every
section with the answers and publishes it; only then may students get it
(domain rule 1). The lesson room of step 5b runs on published exams.

An exam has sections (a part of the paper: one stimulus such as a passage,
a recording, pictures or a pool of options) and items (the questions).
Exams belong to the school: every teacher sees and may publish them.

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The teacher routes with their OpenAPI operations. |
| `ASSETS_DIR` | `mod.rs` | `assets`, inside the server's data directory (`.data/` in development): where the pictures and recordings are kept. |
| `Level`, `Skill`, `ReportedSkill`, `Status` | `content.rs` | Cambridge level, the paper of a section, the skill its marks count for when not its paper's (Use of English), draft or published; stored as their serde names (`from_text`, `to_text`). |
| `Stimulus`, `PoolOption`, `Recording` | `content.rs` | Passage, gapped text, recording, pictures or matching pool (with its own recording in C1/C2 Listening Part 4); `assets`, `recording`, `pool_keys`. |
| `Item`, `ChoiceOption`, `KwtAnswer`, `GradeMode` | `item.rs` | Every item type of the old format with its key and points: single choice, gap fill, matching, key word transformation, open writing, colouring, mark the rows, drawing. `for_level` fills the key word transformation's word limits and splits its sentence at the gap; `check` refuses a broken key or limit; `check_answer` says whether an answer is right (`None` for what a person marks); `assets` lists its pictures. Tests: `item_tests.rs`. |
| `DrawingTarget`, `Zone`, `SquareBox`, `Segment` | `drawing.rs` | The key of a drawing: zones for the ink, or the lines dividing a square, in fractions of the picture; `check` keeps them on it. |
| `Paper`, `PaperMinutes`, `paper_for`, `papers_of`, `official_minutes`, `initial_minutes`, `check_minutes`, `split_minutes` | `papers.rs` | The paper a section is sat in (from the level and the section's skill, as in the old version), the official Cambridge minutes per paper, and the minutes an import gets: the file's `paper_minutes`, else its `duration_minutes` split by the official times (the parts add up exactly), else the official times. |
| `import_exam()`, `import_text()`, `AssetFiles` | `import.rs` | `import_exam` reads a file and the `assets` folder next to it; `import_text` takes the JSON text and its files as a folder or as uploads by name (`AssetFiles`), and reports uploads the exam does not use. Either checks the exam (every item through `Item::check` at the exam's level, every asset of every item type exists with an allowed extension) and stores it in one transaction with each section's reported skill; copies the assets, removing them again if the import fails. |
| `ImportError` | `import.rs` | Why an import was refused: unreadable file, wrong format, invalid content, imported before, database. |
| exams, preview, publish, files | `teacher.rs` | `GET /api/exams` (with year, papers and minutes, and whether students answered it), `GET /api/exams/{id}`, `POST /api/exams/{id}/publish`, `GET /api/exams/{id}/assets/{name}`. |
| import upload, `FILE_LIMIT`, `UPLOAD_LIMIT` | `upload.rs` | `POST /api/exams/import`: a multipart form of the `exam` file and `assets` files, matched by file name (a folder's path is dropped). Each file is streamed to a temporary folder in `ASSETS_DIR`, removed afterwards; 50 MB per file (`413`), 300 MB per request (`DefaultBodyLimit` on this route only). `201` with the unused files, `409` for a known exam, `422` with the reason. |
| export | `export.rs` | `GET /api/exams/{id}/export`: a `.zip` of `<source_id>.json` and `assets/<name>`, the layout `import_exam` reads. The JSON is rebuilt from the rows (stimulus and items verbatim, plus year and `paper_minutes`); the archive is stored without compression and streamed from a blocking thread through a bounded channel. |
| unpublish, delete, minutes | `manage.rs` | `POST /api/exams/{id}/unpublish` and `DELETE /api/exams/{id}` (both refused with `409` while a lesson on the exam is open; delete also once a student answered any item, and it removes the files), `PUT /api/exams/{id}/papers` (every paper once, 1–600 minutes; a published exam too). |

How content is stored:

- `exams.year` is the year of the paper: the file's `year`, else the
  first 19xx or 20xx standing alone in the title, else in the id (as the
  old version did). `exam_papers` has the minutes of each paper; the whole
  test takes their sum.
- `exam_items.content` and `exam_sections.stimulus` keep the JSON exactly
  as imported, answer key included. The server reads only the fields it
  uses; the rest (spelling rules, rejected forms, replay limits) stays for
  later steps without a new import. An unknown item type is refused.
- An asset is stored as `<exam_assets.id>.<extension>` in `ASSETS_DIR`,
  never under a name from the file. SVG is not accepted: it can carry
  script and is served from our own origin.
- Files are served with `tower-http`'s `ServeFile`, which answers Range
  requests: a browser needs them to seek in a recording.
- The server never unpacks an archive: an import takes the files one by
  one, so there are no zip bombs or paths leaving the folder.
- The Cambridge papers themselves are never committed (the repository is
  public); tests write a made-up exam at run time.
