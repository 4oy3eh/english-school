-- Claude Code's explanations (step 10 of `docs/MCP.md`): `propose_explanation`
-- writes a draft into the teacher's explanations review, and `undo_action`
-- withdraws it while no teacher has marked it. A withdrawn draft leaves the
-- queue and is kept, never deleted.
ALTER TABLE explanation_jobs ADD COLUMN withdrawn_at timestamptz;

-- The journal keeps the proposals too. The list is the union of every
-- lane's kinds, whichever merges first: step 5's (`propose_key_answer`),
-- step 7's (`reset_attempt`, `free_student_name`, `unlock_student`),
-- step 8's (`import_exam_draft`, `edit_exam_draft`) and step 9's
-- (`compose_exam_draft`, `create_test`, `open_lesson`, `set_test_times`).
ALTER TABLE mcp_actions
    DROP CONSTRAINT mcp_actions_kind_check,
    ADD CONSTRAINT mcp_actions_kind_check CHECK (kind IN (
        'set_mark', 'clear_mark', 'approve_feedback', 'give_time',
        'set_test_students', 'set_group_students', 'add_student',
        'flag_student', 'withdraw_flag',
        'propose_key_answer',
        'reset_attempt', 'free_student_name', 'unlock_student',
        'import_exam_draft', 'edit_exam_draft',
        'compose_exam_draft', 'create_test', 'open_lesson', 'set_test_times',
        'propose_explanation'
    ));
