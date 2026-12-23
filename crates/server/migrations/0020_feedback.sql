-- Feedback by skill on a work (step 4.2b): an `attempt.feedback` job
-- writes, per skill, what went well and what did not, and a summary; the
-- marks come from the code. The teacher approves it, edited or not, before
-- it goes into the printed report (domain rule 1). The code is in
-- `src/results/feedback*.rs`; `docs/DECISIONS.md`, "Feedback by skill".

-- The school's settings: one row.
CREATE TABLE school_settings (
    id boolean PRIMARY KEY DEFAULT true CHECK (id),
    -- The language the AI writes the feedback in, for the report the
    -- parents read.
    feedback_language text NOT NULL DEFAULT 'en'
        CHECK (feedback_language IN ('en', 'uk', 'ru'))
);

INSERT INTO school_settings DEFAULT VALUES;

-- The work each `attempt.feedback` job writes about. Its result, as
-- checked, stays in `ai_jobs.result` and is never changed.
CREATE TABLE feedback_jobs (
    job_id bigint PRIMARY KEY REFERENCES ai_jobs (id),
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    -- What the AI was shown (`results::feedback_prompt::Basis`): once the
    -- work's marks or answers differ from it, the feedback is stale.
    basis jsonb NOT NULL,
    language text NOT NULL CHECK (language IN ('en', 'uk', 'ru')),
    -- The teacher who asked for it again; NULL when the grading queued it.
    asked_by bigint REFERENCES users (id)
);

CREATE INDEX feedback_jobs_attempt ON feedback_jobs (attempt_id, job_id);

-- The feedback the teacher approved for the report, as edited. It holds
-- while the work's facts are its job's basis.
CREATE TABLE feedback_approvals (
    attempt_id bigint PRIMARY KEY REFERENCES exam_attempts (id),
    job_id bigint NOT NULL REFERENCES feedback_jobs (job_id),
    -- `results::feedback_prompt::Feedback`.
    feedback jsonb NOT NULL,
    teacher_id bigint NOT NULL REFERENCES users (id),
    approved_at timestamptz NOT NULL
);
