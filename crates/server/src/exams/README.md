# exams

Cambridge exams as content (trial step 5a). An exam is imported from the
previous Python version's export, or from our own export, as a **draft**:
with `server import-exam`, through the browser, or from the school's
content folder (step 2.2a). A teacher edits it,
previews every section with the answers and publishes it; only then may
students get it (domain rule 1). The lesson room of step 5b runs on the
published version.

An exam has **content versions** (step 2.4): a draft (edited, at most
one), the published one (at most one) and retired ones (were published).
A version once published never changes: an edit of a published exam goes
to a new draft copied from it, with new section and item ids, so an
answer always points to the item as the student saw it.

An exam has sections (a part of the paper: one stimulus such as a passage,
a recording, pictures or a pool of options) and items (the questions).
Exams belong to the school: every teacher sees and may publish them.

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The teacher routes with their OpenAPI operations. |
| `ASSETS_DIR` | `mod.rs` | `assets`, inside the server's data directory (`.data/` in development): where the pictures and recordings are kept. |
| `Level`, `Skill`, `ReportedSkill`, `Status`, `VersionState` | `content.rs` | Cambridge level, the paper of a section, the skill its marks count for when not its paper's (Use of English), whether an exam is published, where a version stands (draft, published, retired); stored as their serde names (`from_text`, `to_text`). |
| `Stimulus`, `PoolOption`, `Recording`, `Playback` | `content.rs` | Passage, gapped text, recording, pictures or matching pool (with its own recording in C1/C2 Listening Part 4); a recording has `plays` (1 by default: a Cambridge file holds both hearings) and `locked` (true by default; false lets the student play it freely); `assets`, `playback`, `pool_keys`, `fixes_item_order` (only an empty passage lets its items change order). |
| `Item`, `ChoiceOption`, `KwtAnswer`, `GradeMode` | `item.rs` | Every item type of the old format with its key and points: single choice, gap fill, matching, key word transformation, open writing, colouring, mark the rows, drawing. `for_level` fills the key word transformation's word limits and splits its sentence at the gap; `check` refuses a broken key or limit; `assets` lists its pictures. Answers are marked by `crate::grading`. Tests: `item_tests.rs`. |
| `DrawingTarget`, `Zone`, `SquareBox`, `Segment` | `drawing.rs` | The key of a drawing: zones for the ink, or the lines dividing a square, in fractions of the picture; `check` keeps them on it. |
| `Paper`, `PaperMinutes`, `paper_for`, `papers_of`, `official_minutes`, `with_minutes`, `initial_minutes`, `check_minutes`, `split_minutes` | `papers.rs` | The paper a section is sat in (from the level and the section's skill, as in the old version), the official Cambridge minutes per paper, and the minutes an import gets: the file's `paper_minutes`, else its `duration_minutes` split by the official times (the parts add up exactly), else the official times. |
| `import_exam()`, `import_text()`, `stage_exam()`, `stage_text()`, `Staged`, `AssetFiles` | `import.rs` | `import_exam` reads a file and the `assets` folder next to it; `import_text` takes the JSON text and its files as a folder or as uploads by name (`AssetFiles`), and reports uploads the exam does not use. `stage_exam`/`stage_text` do the same in the caller's transaction (MCP's `import_exam_draft` journals in it): `Staged::commit` commits or removes the copied files, `Staged::discard` removes them. Either checks the exam (every item through `Item::check` at the exam's level, every asset of every item type exists with an allowed extension and is not a Git LFS pointer, which a clone of the content repository holds until `git lfs pull`) and stores it in one transaction with each section's reported skill; copies the assets, removing them again if the import fails. |
| `read_clues()`, `store_clues()`, `heard_key()`, `ClueFile`, `StoredClues`, `CLUE_FILE` | `clues.rs` | The Listening clue times of an exam (`docs/MCP.md`, step 12): `stage_exam` reads `assets-src/listening-clues.json` next to the exam file, made by the content repository's `tools/listening_clues.py`, and stores per Listening item its recording, length, number, choices, confidence and each clue's hearing, start and end (`listening_clue_items`, `listening_clues`), never the words heard; MCP's `import_listening_clues` stores them for an exam in the bank. A question or a recording the exam lacks, or a time outside its recording, refuses the file. `heard_key` is what a question asks without its id or key: the timeline finds an item's clues by it. |
| `ImportError` | `import.rs` | Why an import was refused: unreadable file, wrong format, invalid content, imported before, database. |
| `Exam`, `Section`, `ExamItem`, `Problem`, `Which`, `load_exam()`, `stored_minutes()` | `exam.rs` | A version of an exam read back (`Which::Current`, the draft when there is one, or `Which::Published`), with the minutes of its papers and its `problems`: no sections, a broken answer key or limit (`Item::check`), a picture or recording that is not a file of the exam. Each section says whether its items keep the stimulus's order (`fixed_order`). |
| exams, preview, files | `teacher.rs` | `GET /api/exams` (each exam's current version, with year, papers and minutes, and whether students answered any version), `GET /api/exams/{id}` (the current version), `GET /api/exams/{id}/assets/{name}` (also for the students of an open lesson on the exam and students with an attempt at a test of it). |
| draft, discard, publish, copy, `Created` | `versions.rs` | `POST /api/exams/{id}/draft` (the draft, copied from the current version when there is none), `DELETE /api/exams/{id}/draft` (throws the draft away; `409` when it is the exam's only version), `POST /api/exams/{id}/publish` (the draft, `422` with its problems; it retires the published version; with no draft and nothing published, the newest version comes back), `POST /api/exams/{id}/copy` (a new exam `<id>-copy` with a draft and its own copies of the files; copies made at once take different ids). Each locks the exam row. For a change outside the editor ("Add this answer to the key", `crate::results`): `locked_draft` (the draft, made when there is none, the exam and the draft locked) and `publish_draft` (as "Publish", or the problems). |
| draft changes, `SectionContent`, `EditError`, `merged` | `draft.rs` | Each change of a draft (a section added, set, removed, reordered; an item added, set, removed, reordered; a section or an item read back) in the caller's transaction on the draft it locked, so the editor's routes and MCP's `edit_exam_draft` share them. Only the shape is checked; a saved item or stimulus keeps the fields the server does not know while its kind stays. |
| `stage_composed()`, `Composition`, `Composed`, `ComposeError` | `compose.rs` | A new exam made of copies of sections of published versions of one level, in the caller's transaction (MCP's `compose_exam_draft`): a draft only, each section with its items (`lineage` kept), the files they name copied, a name used by two sources numbered (`sign-2.png`) and renamed in the copies; `Composed::discard` removes the files when the transaction does not commit. |
| editing | `edit.rs` | The editor's routes over `draft.rs`, one change at a time, the draft row locked: `PUT /api/exams/{id}/draft` (title, level, year), `POST …/draft/sections`, `PUT`/`DELETE …/draft/sections/{section_id}`, `PUT …/draft/order` (sections), `POST …/draft/sections/{section_id}/items`, `PUT …/draft/sections/{section_id}/order` (items; `409` where the stimulus fixes the order), `PUT`/`DELETE …/draft/items/{item_id}`. `409` without a draft. |
| files | `files.rs` | For the editor: `GET /api/exams/{id}/assets` lists the exam's files with their kind (picture or recording); `POST /api/exams/{id}/assets` takes one `file` (50 MB, the import's types) and stores it under its name, or with a number (`sign-2.png`) when the name is in use, so a file a published version shows is never replaced. Streamed to a temporary folder in `ASSETS_DIR`, moved into place once its row is in. |
| import upload, `FILE_LIMIT`, `UPLOAD_LIMIT` | `upload.rs` | `POST /api/exams/import`: a multipart form of the `exam` file and `assets` files, matched by file name (a folder's path is dropped). Each file is streamed to a temporary folder in `ASSETS_DIR`, removed afterwards; 50 MB per file (`413`), 300 MB per request (`DefaultBodyLimit` on this route only). `201` with the unused files, `409` for a known exam, `422` with the reason. |
| export | `export.rs` | `GET /api/exams/{id}/export`: a `.zip` of `<source_id>.json` and `assets/<name>`, the layout `import_exam` reads. The JSON is rebuilt from the rows (stimulus and items verbatim, plus year and `paper_minutes`); the archive is stored without compression and streamed from a blocking thread through a bounded channel. |
| content folder, `DEFAULT_FOLDER` | `folder.rs` | `GET /api/exams/content-folder`: the school's content folder (`school_settings.content_folder`, migration `0022`; none set means `../english-school-content` against the server's working directory), made absolute, whether it has an `exams` folder, its exams by folder name (each folder's single `.json`: title, level, whether its id is in the bank) and the folders without a readable exam with the reason. `PUT` sets it (blank: the default; at most 1000 characters). `POST /api/exams/content-folder/import` imports one folder by the name the listing gives through `import_exam`, as a draft: a name the listing does not give is `404`, so no path leaves the folder; `409` for a known exam, `422` with the reason. A teacher may point the folder anywhere on the server's computer, which is the teacher's own PC; only `exams/*/*.json` and their `assets/` are read. `find_exam` (`Lookup`) finds a folder's exam file by the listed name for the route and for MCP's `import_exam_draft`, or gives the folders not in the bank yet. |
| unpublish, delete, minutes | `manage.rs` | `POST /api/exams/{id}/unpublish` (retires the published version) and `DELETE /api/exams/{id}` (both refused with `409` while a lesson on the exam is open; delete also once a student answered any item of any version, and it removes the files), `PUT /api/exams/{id}/papers` (every paper of the current version once, 1–600 minutes; a published exam too). |

How content is stored:

- `exams` holds what is not content: the source id; `exam_assets` the
  files and `exam_papers` the minutes of each paper (the whole test takes
  their sum; a paper without a row takes the official minutes).
  `exam_versions` holds the title, level, year and state of each version;
  `exam_sections` belong to a version. A copied item keeps
  `exam_items.lineage`, the first item of its line (`NULL`: itself), so the
  draft's copy of a question a student answered is found by
  `COALESCE(lineage, id)` within the exam.
- `exam_versions.year` is the year of the paper: the file's `year`, else
  the first 19xx or 20xx standing alone in the title, else in the id (as
  the old version did).
- `exam_items.content` and `exam_sections.stimulus` keep the JSON as
  imported, answer key included; an edit replaces the fields it knows. The server reads only the fields it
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
