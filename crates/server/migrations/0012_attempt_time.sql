-- The time and answers of an attempt (step 3.2a).

-- The test's minutes when the student started (the bank's when the test
-- has none): later changes of the test reach only students who have not
-- started. The student's extra minutes stay in `assignment_students`,
-- which refuses to change them once the student started. Attempts made
-- before this step had no timer: 0, so their time is over and the
-- teacher gives time.
ALTER TABLE exam_attempts
    ADD COLUMN minutes smallint NOT NULL DEFAULT 0 CHECK (minutes BETWEEN 0 AND 600),
    -- The part on the student's screen: where a reload resumes.
    ADD COLUMN section_id bigint REFERENCES exam_sections (id);

ALTER TABLE exam_attempts ALTER COLUMN minutes DROP DEFAULT;

-- What changes an attempt's time after its start, at the server's clock,
-- written with the attempt's row locked, so `id` orders them as they
-- happened: minutes the teacher gave, the student's "Start" after the
-- time stopped, the student's submit. Never updated or deleted.
CREATE TABLE attempt_time_events (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    kind text NOT NULL CHECK (kind IN ('grant', 'resume', 'submit')),
    -- Minutes given; only a grant has them.
    minutes smallint CHECK (minutes BETWEEN 1 AND 600),
    -- The teacher who gave them.
    granted_by bigint REFERENCES users (id),
    at timestamptz NOT NULL,
    CHECK ((kind = 'grant') = (minutes IS NOT NULL AND granted_by IS NOT NULL))
);

CREATE INDEX attempt_time_events_attempt ON attempt_time_events (attempt_id, id);

-- The current answer to each item of an attempt. `revision` is the
-- client's counter: a save with an older one (a retry arriving late) does
-- not replace a newer answer.
CREATE TABLE attempt_answers (
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    item_id bigint NOT NULL REFERENCES exam_items (id),
    answer text NOT NULL,
    revision integer NOT NULL CHECK (revision > 0),
    first_answered_at timestamptz NOT NULL,
    answered_at timestamptz NOT NULL,
    PRIMARY KEY (attempt_id, item_id)
);

-- When each part was first on the student's screen: the start of the
-- response time of its items (domain rule 3, written by grading).
CREATE TABLE attempt_sections_seen (
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    section_id bigint NOT NULL REFERENCES exam_sections (id),
    first_seen_at timestamptz NOT NULL,
    PRIMARY KEY (attempt_id, section_id)
);
