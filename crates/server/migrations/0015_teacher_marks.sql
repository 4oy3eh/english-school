-- The teacher's marks (step 3.3c): a mark set by hand over the key's, the
-- task of a B1 "choose one" group that counts, and answer events that
-- correct an earlier one. A regrade leaves the first two alone; the code is
-- in `src/results/`.

-- A mark the teacher set for an item of an attempt. It holds for the answer
-- it was set for: once the student changed that answer (after the teacher
-- gave time), the regrade drops it and the item is marked again.
CREATE TABLE mark_overrides (
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    item_id bigint NOT NULL REFERENCES exam_items (id),
    awarded double precision NOT NULL CHECK (awarded >= 0),
    -- `attempt_answers.revision` of the answer marked; NULL: no answer.
    answer_revision integer,
    teacher_id bigint NOT NULL REFERENCES users (id),
    set_at timestamptz NOT NULL,
    PRIMARY KEY (attempt_id, item_id)
);

-- The task of a "choose one" group (the optional writing tasks of a
-- section) the teacher chose to count. It holds while that task is written.
CREATE TABLE choice_picks (
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    section_id bigint NOT NULL REFERENCES exam_sections (id),
    item_id bigint NOT NULL REFERENCES exam_items (id),
    teacher_id bigint NOT NULL REFERENCES users (id),
    set_at timestamptz NOT NULL,
    PRIMARY KEY (attempt_id, section_id)
);

-- What the key gave, beside `awarded`, which is what counts: the teacher's
-- mark when there is one. NULL for what a person marks.
ALTER TABLE attempt_marks ADD COLUMN by_key double precision CHECK (by_key >= 0);
UPDATE attempt_marks SET by_key = awarded;

-- An event is never changed: when the teacher turns a wrong answer into a
-- right one (or back), a new event replaces the last one of that answer.
-- Analytics read the events no other event replaces.
ALTER TABLE answer_events
    ADD COLUMN replaces bigint UNIQUE REFERENCES answer_events (id);
