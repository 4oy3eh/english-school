-- When each Listening answer is heard (`docs/MCP.md`, step 12): the clue
-- times the content folder's `assets-src/listening-clues.json` gives per
-- question, made with the exam by its `tools/listening_clues.py` from
-- word-level transcripts of the recordings. Read by `behaviour_timeline`'s
-- `listening` report and the Listening signs of `integrity_flags`, never
-- by a rule or a mark.
--
-- Stored with the imported exam's items (`import_exam_draft`, the bank's
-- content folder, `server import-exam`) or later with
-- `import_listening_clues`, which replaces an exam's clues. Read for any
-- item asking the same (`heard_key`: the prompt, the picture and the
-- options, without the id or the key), so another group's copy of the
-- Listening and a key widened later find them too.

CREATE TABLE listening_clue_items (
    item_id bigint PRIMARY KEY REFERENCES exam_items (id) ON DELETE CASCADE,
    -- What the question asks, as `exams::clues::heard_key` gives it.
    heard_key text NOT NULL,
    -- The recording it plays under: the asset id of its part's stimulus.
    recording text NOT NULL CHECK (recording <> ''),
    -- The recording's length.
    recording_ms integer NOT NULL CHECK (recording_ms > 0),
    -- Its number in the Listening paper of the clue file.
    number smallint NOT NULL CHECK (number > 0),
    -- Options to choose from; 0 for a written answer.
    choices smallint NOT NULL CHECK (choices >= 0),
    -- How sure the clue file is of the clues' place; none when it does not
    -- say.
    confidence text CHECK (confidence IN ('high', 'medium', 'low'))
);

CREATE INDEX listening_clue_items_heard_key ON listening_clue_items (heard_key);

CREATE TABLE listening_clues (
    item_id bigint NOT NULL REFERENCES listening_clue_items (item_id) ON DELETE CASCADE,
    -- 1 or 2; 0 when the clue file does not know which hearing.
    hearing smallint NOT NULL CHECK (hearing >= 0),
    -- When the answer is heard, in the recording's own time.
    start_ms integer NOT NULL CHECK (start_ms >= 0),
    end_ms integer NOT NULL CHECK (end_ms >= start_ms),
    PRIMARY KEY (item_id, hearing, start_ms)
);

-- The journal keeps `import_listening_clues` too (never undone: calling it
-- again replaces the clues).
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
        'propose_explanation',
        'import_listening_clues'
    ));
