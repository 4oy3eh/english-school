-- Cambridge exams as content (trial step 5a): an exam has sections (a part of
-- the paper with one stimulus: a passage, a recording, pictures, a pool of
-- options) and items (the questions). Exams are imported as drafts and reach
-- students only after a teacher previewed and published them (domain rule 1).
-- Exams belong to the school, not to one teacher: every teacher sees them.

CREATE TABLE exams (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- The exam's id in the imported file; importing it again is refused.
    source_id text NOT NULL UNIQUE CHECK (source_id <> ''),
    title text NOT NULL CHECK (title <> ''),
    level text NOT NULL CHECK (level IN (
        'PRE_A1_STARTERS', 'A1_MOVERS', 'A2_FLYERS', 'A2_KEY', 'B1_PRELIMINARY',
        'B2_FIRST', 'C1_ADVANCED', 'C2_PROFICIENCY', 'IQ'
    )),
    status text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published')),
    imported_at timestamptz NOT NULL DEFAULT now(),
    -- The teacher who approved the exam, and when.
    published_by bigint REFERENCES users (id),
    published_at timestamptz,
    CHECK ((status = 'published') = (published_by IS NOT NULL AND published_at IS NOT NULL))
);

CREATE TABLE exam_sections (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    exam_id bigint NOT NULL REFERENCES exams (id) ON DELETE CASCADE,
    -- Order in the exam, from 0.
    position integer NOT NULL CHECK (position >= 0),
    title text NOT NULL,
    skill text NOT NULL CHECK (skill IN ('reading', 'listening', 'writing')),
    -- The stimulus as imported; the server reads it into `exams::Stimulus`.
    stimulus jsonb NOT NULL,
    UNIQUE (exam_id, position)
);

CREATE TABLE exam_items (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    section_id bigint NOT NULL REFERENCES exam_sections (id) ON DELETE CASCADE,
    -- Order in the section, from 0.
    position integer NOT NULL CHECK (position >= 0),
    -- The item exactly as imported, answer key included. Fields the server
    -- does not use yet (points, spelling rules) are kept for later.
    content jsonb NOT NULL,
    UNIQUE (section_id, position)
);

-- Pictures and recordings of an exam. The file is `<id>.<extension>` in the
-- assets directory, never a name from the imported file.
CREATE TABLE exam_assets (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    exam_id bigint NOT NULL REFERENCES exams (id) ON DELETE CASCADE,
    -- The asset id the stimulus and the items refer to.
    name text NOT NULL CHECK (name <> ''),
    extension text NOT NULL CHECK (extension IN ('png', 'jpg', 'jpeg', 'gif', 'webp', 'mp3', 'm4a', 'ogg', 'wav')),
    UNIQUE (exam_id, name)
);
