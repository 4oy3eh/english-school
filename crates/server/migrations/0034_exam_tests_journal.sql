-- Claude Code's exams and tests (step 9 of `docs/MCP.md`): an exam composed
-- of bank sections as a draft (`compose_exam_draft`, never undone), and the
-- changes `create_test`, `open_lesson` and `set_test_times` of
-- `apply_changes`. The list is the union of every lane's kinds: step 5's
-- (`propose_key_answer`), step 7's
-- (`reset_attempt`, `free_student_name`, `unlock_student`) and step 8's
-- (`import_exam_draft`, `edit_exam_draft`), whichever merges first.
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
