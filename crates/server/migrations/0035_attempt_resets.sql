-- Resetting an attempt (step 7 of `docs/MCP.md`): a student starts the
-- test again with a new empty attempt. The old attempt, its answers,
-- events, marks and flags are never deleted: it is marked replaced and
-- stays readable for the integrity review.

-- `replaced_at` is set once by a reset, by `replaced_by` (a teacher, or
-- Claude Code's account); `undo_action` clears both while no new attempt
-- exists.
ALTER TABLE exam_attempts
    ADD COLUMN replaced_at timestamptz,
    ADD COLUMN replaced_by bigint REFERENCES users (id),
    ADD CONSTRAINT exam_attempts_replaced_by CHECK ((replaced_at IS NULL) = (replaced_by IS NULL)),
    DROP CONSTRAINT exam_attempts_assignment_id_student_id_key;

-- One current attempt per student and test; the replaced ones beside it.
CREATE UNIQUE INDEX exam_attempts_current
    ON exam_attempts (assignment_id, student_id) WHERE replaced_at IS NULL;

-- The journal keeps the new changes too, beside every other lane's kinds.
ALTER TABLE mcp_actions
    DROP CONSTRAINT mcp_actions_kind_check,
    ADD CONSTRAINT mcp_actions_kind_check CHECK (kind IN (
        'set_mark', 'clear_mark', 'approve_feedback', 'give_time',
        'set_test_students', 'set_group_students', 'add_student',
        'flag_student', 'withdraw_flag', 'propose_key_answer',
        'reset_attempt', 'free_student_name', 'unlock_student',
        'import_exam_draft', 'edit_exam_draft',
        'compose_exam_draft', 'create_test', 'open_lesson', 'set_test_times'
    ));
