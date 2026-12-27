-- Claude Code's checks of a test's key (step 5 of `docs/MCP.md`): wrong
-- answers that should count, proposed for the teacher. A proposal never
-- changes the key by itself: the teacher approves it in the app, and only
-- then "add this answer to the key" publishes the key and re-marks.

-- One call of `propose_key_answer`. A check with no proposal says the
-- test's wrong answers were read and none should count. `undone_at` is set
-- by `undo_action`, which withdraws its waiting proposals too.
CREATE TABLE key_checks (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    assignment_id bigint NOT NULL REFERENCES assignments (id),
    -- The model id Claude Code reported.
    model_id text NOT NULL CHECK (model_id <> ''),
    at timestamptz NOT NULL DEFAULT now(),
    undone_at timestamptz
);

CREATE INDEX key_checks_assignment ON key_checks (assignment_id);

-- One answer proposed for the key of a gap.
CREATE TABLE key_proposals (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    check_id bigint NOT NULL REFERENCES key_checks (id),
    assignment_id bigint NOT NULL REFERENCES assignments (id),
    -- The gap as one of the students sat it, and its line across the
    -- exam's versions (`exam_items.lineage`, or its own id).
    item_id bigint NOT NULL REFERENCES exam_items (id),
    line bigint NOT NULL,
    -- The answer, its spaces tidied, and as `grading::normalize` gives it:
    -- the same answer is the same normalised text.
    answer text NOT NULL CHECK (answer <> ''),
    normalized text NOT NULL CHECK (normalized <> ''),
    -- Why it should count, in Claude's words, for the teacher.
    reason text NOT NULL CHECK (reason <> ''),
    status text NOT NULL DEFAULT 'waiting'
        CHECK (status IN ('waiting', 'approved', 'rejected', 'withdrawn')),
    -- The teacher who approved or rejected it, and when.
    decided_by bigint REFERENCES users (id),
    decided_at timestamptz,
    CHECK ((status IN ('approved', 'rejected')) = (decided_at IS NOT NULL)
           AND (decided_at IS NULL) = (decided_by IS NULL))
);

-- An answer waits at most once per gap of a test.
CREATE UNIQUE INDEX key_proposals_once
    ON key_proposals (assignment_id, line, normalized) WHERE status = 'waiting';

CREATE INDEX key_proposals_assignment ON key_proposals (assignment_id);

-- The journal keeps the key checks too, so `undo_action` withdraws them.
ALTER TABLE mcp_actions
    DROP CONSTRAINT mcp_actions_kind_check,
    ADD CONSTRAINT mcp_actions_kind_check CHECK (kind IN (
        'set_mark', 'clear_mark', 'approve_feedback', 'give_time',
        'set_test_students', 'set_group_students', 'add_student',
        'flag_student', 'withdraw_flag', 'propose_key_answer'
    ));
