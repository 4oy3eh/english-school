-- Claude Code's drafts (step 8 of `docs/MCP.md`): an exam imported from the
-- content folder as a draft, and edits of a draft, are journalled like the
-- other MCP writes. Neither is undone by `undo_action`: a draft reaches no
-- student, and the teacher edits, discards or deletes it in the app.
ALTER TABLE mcp_actions
    DROP CONSTRAINT mcp_actions_kind_check,
    ADD CONSTRAINT mcp_actions_kind_check CHECK (kind IN (
        'set_mark', 'clear_mark', 'approve_feedback', 'give_time',
        'set_test_students', 'set_group_students', 'add_student',
        'flag_student', 'withdraw_flag', 'propose_key_answer',
        'import_exam_draft', 'edit_exam_draft'
    ));
