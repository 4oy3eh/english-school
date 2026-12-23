-- The content folder (step 2.2a): the private content repository the bank
-- imports exams from, `exams/<folder>/<file>.json` with its `assets/`.
-- NULL keeps the default, `../english-school-content` next to the code;
-- the exe on the teacher's PC sets it in Settings › Content. The code is
-- in `src/exams/folder.rs`.
ALTER TABLE school_settings ADD COLUMN content_folder text
    CHECK (content_folder IS NULL OR length(content_folder) BETWEEN 1 AND 1000);
