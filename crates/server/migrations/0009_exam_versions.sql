-- Content versions of an exam (step 2.4a). The exam keeps what is not
-- content: its source id, its files and the minutes of its papers. Each
-- version has its own title, level, year, sections and items.
--
-- A version is a draft (edited freely, at most one per exam), published
-- (what students get, at most one) or retired (was published, kept
-- because answers point to its items). A version once published is never
-- changed: an edit of a published exam goes to a new draft copied from it,
-- so an answer always points to the item as the student saw it.

CREATE TABLE exam_versions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    exam_id bigint NOT NULL REFERENCES exams (id) ON DELETE CASCADE,
    -- 1, 2, ... in the order the versions were made.
    number integer NOT NULL CHECK (number >= 1),
    title text NOT NULL CHECK (title <> ''),
    level text NOT NULL CHECK (level IN (
        'PRE_A1_STARTERS', 'A1_MOVERS', 'A2_FLYERS', 'A2_KEY', 'B1_PRELIMINARY',
        'B2_FIRST', 'C1_ADVANCED', 'C2_PROFICIENCY', 'IQ'
    )),
    -- The year of the paper, such as 2022; NULL when unknown.
    year smallint CHECK (year BETWEEN 1900 AND 2099),
    state text NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'published', 'retired')),
    created_at timestamptz NOT NULL DEFAULT now(),
    -- The teacher who approved the version, and when; a retired version
    -- keeps them.
    published_by bigint REFERENCES users (id),
    published_at timestamptz,
    CHECK ((published_by IS NULL) = (published_at IS NULL)),
    CHECK ((state = 'draft') = (published_at IS NULL)),
    UNIQUE (exam_id, number)
);

CREATE UNIQUE INDEX exam_versions_one_draft ON exam_versions (exam_id) WHERE state = 'draft';
CREATE UNIQUE INDEX exam_versions_one_published ON exam_versions (exam_id) WHERE state = 'published';

-- Every exam so far becomes its version 1, published or a draft as it was.
INSERT INTO exam_versions (exam_id, number, title, level, year, state, published_by, published_at)
SELECT id, 1, title, level, year, status, published_by, published_at FROM exams;

ALTER TABLE exam_sections ADD COLUMN version_id bigint REFERENCES exam_versions (id) ON DELETE CASCADE;
UPDATE exam_sections s SET version_id = v.id FROM exam_versions v WHERE v.exam_id = s.exam_id;
ALTER TABLE exam_sections
    ALTER COLUMN version_id SET NOT NULL,
    DROP COLUMN exam_id;

-- Reordering swaps positions inside one transaction, so the order is
-- checked at the commit.
ALTER TABLE exam_sections
    ADD CONSTRAINT exam_sections_version_position UNIQUE (version_id, position)
    DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE exam_items
    DROP CONSTRAINT exam_items_section_id_position_key,
    ADD CONSTRAINT exam_items_section_position UNIQUE (section_id, position)
    DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE exams
    DROP COLUMN title,
    DROP COLUMN level,
    DROP COLUMN year,
    DROP COLUMN status,
    DROP COLUMN published_by,
    DROP COLUMN published_at;
