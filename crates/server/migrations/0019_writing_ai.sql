-- Writing marked by AI (step 4.2a): a `writing.grade` job per written
-- text, marked on the Cambridge scale of its level, a whole mark per
-- subscale; the sum is computed in code. The teacher's mark of a subscale
-- goes over the AI's. The code is in `src/results/writing.rs` and
-- `src/grading/writing*.rs`; `docs/DECISIONS.md`, "Writing by AI".

-- The text each `writing.grade` job marks. Its result, as checked, stays in
-- `ai_jobs.result` and is never changed: a teacher's mark is stored apart,
-- so the AI's marks and the teacher's can be compared later.
CREATE TABLE writing_jobs (
    job_id bigint PRIMARY KEY REFERENCES ai_jobs (id),
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    item_id bigint NOT NULL REFERENCES exam_items (id),
    -- `attempt_answers.revision` of the text: a changed text is another
    -- job, and a job of an old text no longer counts.
    answer_revision integer NOT NULL CHECK (answer_revision > 0),
    -- The teacher who asked for it again after every provider failed;
    -- NULL when the grading queued it.
    asked_by bigint REFERENCES users (id)
);

CREATE INDEX writing_jobs_text ON writing_jobs (attempt_id, item_id, answer_revision);

-- The teacher's mark of one subscale of a writing task. It holds for the
-- text it was set for: once the student changed the text (after the
-- teacher gave time), the grading drops it.
CREATE TABLE criterion_overrides (
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    item_id bigint NOT NULL REFERENCES exam_items (id),
    -- The subscale's name, such as `content` (`grading::writing_scale`).
    criterion text NOT NULL CHECK (criterion ~ '^[a-z][a-z_]{0,39}$'),
    mark smallint NOT NULL CHECK (mark >= 0),
    answer_revision integer NOT NULL CHECK (answer_revision > 0),
    teacher_id bigint NOT NULL REFERENCES users (id),
    set_at timestamptz NOT NULL,
    PRIMARY KEY (attempt_id, item_id, criterion)
);
