-- The MCP server's writes (step 3 of `docs/MCP.md`): Claude Code's own
-- account, and the journal of the changes it made in batches the owner
-- approved, with the values before them for `undo_action`.

-- Claude Code's changes are made as this account (owner, 2026-12-27): the
-- columns that name a teacher (`mark_overrides.teacher_id`, ...) name it,
-- and the journal says which model made each change. It has no password,
-- so it never logs in, and there is one.
ALTER TABLE users
    DROP CONSTRAINT users_role_check,
    ADD CONSTRAINT users_role_check CHECK (role IN ('teacher', 'student', 'assistant')),
    DROP CONSTRAINT users_password_unless_student,
    ADD CONSTRAINT users_password_unless_student
        CHECK (password_hash IS NOT NULL OR role IN ('student', 'assistant'));

CREATE UNIQUE INDEX users_one_assistant ON users (role) WHERE role = 'assistant';

INSERT INTO users (username, password_hash, role) VALUES ('Claude (AI assistant)', NULL, 'assistant');

-- One call of `apply_changes`: all its changes were made, or none was
-- (a refused batch writes nothing here).
CREATE TABLE mcp_batches (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- The model id Claude Code reported.
    model_id text NOT NULL CHECK (model_id <> ''),
    at timestamptz NOT NULL DEFAULT now()
);

-- One change of a batch, in the order given.
CREATE TABLE mcp_actions (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    batch_id bigint NOT NULL REFERENCES mcp_batches (id),
    position smallint NOT NULL CHECK (position >= 0),
    kind text NOT NULL CHECK (kind IN (
        'set_mark', 'clear_mark', 'approve_feedback', 'give_time',
        'set_test_students', 'set_group_students', 'add_student'
    )),
    -- The change as Claude Code gave it.
    input jsonb NOT NULL,
    reason text NOT NULL CHECK (reason <> ''),
    -- What the change replaced and what it left: `undo_action` puts
    -- `before` back while the value is still `after`.
    before jsonb NOT NULL,
    after jsonb NOT NULL,
    undone_at timestamptz,
    undo_reason text CHECK (undo_reason <> ''),
    undo_model_id text CHECK (undo_model_id <> ''),
    UNIQUE (batch_id, position),
    CHECK ((undone_at IS NULL) = (undo_reason IS NULL)
           AND (undone_at IS NULL) = (undo_model_id IS NULL))
);
