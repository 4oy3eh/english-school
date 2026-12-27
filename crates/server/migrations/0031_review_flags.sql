-- Claude Code's integrity reviews (step 4a of `docs/MCP.md`): each review
-- of a part or of a whole attempt, and the signs of cheating it found.
-- Advisory, like the rules' flags: nothing that grades reads them, and only
-- teachers see them.

-- One call of `flag_student`. A review with no flag says the part was
-- reviewed and nothing was found. A later review of the same part (or of
-- the whole attempt) replaces its flags; `undone_at` is set by
-- `undo_action`, which brings the review before back.
CREATE TABLE integrity_reviews (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    -- The part reviewed; none for the whole attempt.
    section_id bigint REFERENCES exam_sections (id),
    -- The attempt's time still ran: the peers were not done, so the
    -- comparison with them was weaker.
    during_test boolean NOT NULL,
    -- The model id Claude Code reported.
    model_id text NOT NULL CHECK (model_id <> ''),
    at timestamptz NOT NULL DEFAULT now(),
    undone_at timestamptz
);

CREATE INDEX integrity_reviews_attempt ON integrity_reviews (attempt_id);

-- One sign a review found.
CREATE TABLE review_flags (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    review_id bigint NOT NULL REFERENCES integrity_reviews (id),
    -- The part the sign is in; none for the whole attempt (a second
    -- device, for example).
    section_id bigint REFERENCES exam_sections (id),
    -- The signs of the `integrity-review` skill (its section 3).
    sign text NOT NULL CHECK (sign IN (
        'blocked_paste_after_return', 'second_device', 'answers_known_before_return',
        'scripted_input', 'silence_then_burst', 'even_typing', 'level_mismatch',
        'long_even_inserts', 'deleted_foreign_text', 'pace_inversion',
        'faster_than_native', 'text_before_reading', 'answers_without_text',
        'prompt_injection', 'other'
    )),
    -- Never "certain": a flag is evidence to talk about, not a verdict.
    confidence text NOT NULL CHECK (confidence IN ('low', 'medium', 'high')),
    -- What was seen, with the numbers and the peers', for the teacher.
    evidence text NOT NULL CHECK (evidence <> ''),
    withdrawn_at timestamptz,
    withdraw_reason text CHECK (withdraw_reason <> ''),
    withdraw_model_id text CHECK (withdraw_model_id <> ''),
    CHECK ((withdrawn_at IS NULL) = (withdraw_reason IS NULL)
           AND (withdrawn_at IS NULL) = (withdraw_model_id IS NULL))
);

-- A sign once per part of a review.
CREATE UNIQUE INDEX review_flags_once
    ON review_flags (review_id, coalesce(section_id, 0), sign);

-- The journal keeps the flags' writes too, so `undo_action` puts them back.
ALTER TABLE mcp_actions
    DROP CONSTRAINT mcp_actions_kind_check,
    ADD CONSTRAINT mcp_actions_kind_check CHECK (kind IN (
        'set_mark', 'clear_mark', 'approve_feedback', 'give_time',
        'set_test_students', 'set_group_students', 'add_student',
        'flag_student', 'withdraw_flag'
    ));
