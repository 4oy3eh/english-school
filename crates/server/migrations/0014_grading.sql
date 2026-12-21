-- Grading of attempts (step 3.3b): marks by the answer key once the
-- attempt's time stopped, and the answer events of domain rule 3. The
-- rules are in `src/grading/`, the job in `src/results/`.

-- The stop of an attempt that was graded. Grading runs for a stop at most
-- once: a later stop (after the teacher gave time and the student started
-- again, or a moved close time) is another one and is graded again.
CREATE TABLE attempt_gradings (
    attempt_id bigint PRIMARY KEY REFERENCES exam_attempts (id),
    -- When the attempt's time stopped, in milliseconds since the epoch, as
    -- the time ledger computes it (`src/attempts/time.rs`).
    stopped_ms bigint NOT NULL,
    graded_at timestamptz NOT NULL
);

-- The marks of each item of the papers sat, from the last grading.
CREATE TABLE attempt_marks (
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    item_id bigint NOT NULL REFERENCES exam_items (id),
    -- NULL: a person (or, later, an AI) marks it: writing, colouring,
    -- drawing. The attempt waits for its marks.
    awarded double precision CHECK (awarded >= 0),
    max_marks double precision NOT NULL CHECK (max_marks >= 0),
    -- Why it got its marks, a code the page words (`grading::Note`).
    note jsonb,
    -- B1 Writing "choose one": `counts`, `extra` (written, not counted) or
    -- `unchosen` (left blank); NULL outside such a group.
    choice text CHECK (choice IN ('counts', 'extra', 'unchosen')),
    PRIMARY KEY (attempt_id, item_id),
    CHECK (awarded <= max_marks)
);

-- An answer of an exam is an event too, of the attempt it was given in.
ALTER TABLE answer_events
    ADD COLUMN attempt_id bigint REFERENCES exam_attempts (id),
    DROP CONSTRAINT answer_events_mode_check,
    ADD CONSTRAINT answer_events_mode_check
        CHECK (mode IN ('flashcards', 'lesson', 'exam')),
    ADD CONSTRAINT answer_events_attempt_by_mode
        CHECK ((mode = 'exam') = (attempt_id IS NOT NULL AND exam_item_id IS NOT NULL));

COMMENT ON COLUMN answer_events.response_ms IS
    'Flashcards: ms from showing the card to the first correct letter. Lesson and exam: ms from the section first being shown to the last change of the answer.';
COMMENT ON COLUMN answer_events.total_ms IS
    'Flashcards: ms from showing the card to sending. Lesson: ms from the section first being shown to the check. Exam: ms from the section first being shown to the moment the time stopped.';

CREATE INDEX answer_events_attempt ON answer_events (attempt_id) WHERE attempt_id IS NOT NULL;
