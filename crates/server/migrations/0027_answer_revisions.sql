-- Every saved revision of an answer (step 3.5a), for the integrity review:
-- how a text was composed, what was deleted and what came in at once.
-- Written by the server with the answer it changes, in one transaction.
-- Apart from grading: nothing that marks an attempt reads it.
-- `docs/PLAN.md`, "Step 3.5".

CREATE TABLE answer_revisions (
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    item_id bigint NOT NULL REFERENCES exam_items (id),
    -- The client's counter of the save (`attempt_answers.revision`); a
    -- late save with a lower one changes nothing and adds no row.
    revision integer NOT NULL CHECK (revision > 0),
    -- When the server stored it (`attempt_answers.answered_at`).
    at timestamptz NOT NULL,
    -- The change from the answer before it, in Unicode code points (as
    -- Python's `str` counts): `del` removed at `pos`, then `ins` put
    -- there. Replayed in revision order from "", the rows of an item give
    -- `attempt_answers.answer`, unless the attempt's log was full.
    pos integer NOT NULL CHECK (pos >= 0),
    del integer NOT NULL CHECK (del >= 0),
    ins text NOT NULL,
    PRIMARY KEY (attempt_id, item_id, revision)
);

COMMENT ON TABLE answer_revisions IS
    'Each saved change of an answer as one splice in code points; append-only except for delete_answer_revisions, never read by grading.';

-- Append-only: a revision once written is never changed. The one way to
-- remove rows is `delete_answer_revisions` below, which turns the setting
-- on for its own delete only.
CREATE FUNCTION answer_revisions_append_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE'
        AND current_setting('english_school.revision_retention', true) = 'on' THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'answer_revisions is append-only (retention: delete_answer_revisions)';
END;
$$;

CREATE TRIGGER answer_revisions_append_only
    BEFORE UPDATE OR DELETE ON answer_revisions
    FOR EACH ROW EXECUTE FUNCTION answer_revisions_append_only();

-- Retention (owner, 2026-12-26: how long is decided later; nothing calls
-- it yet). Deletes every revision of the attempts started before
-- `started_before`, whole attempts only, so what is kept still replays.
-- Returns the rows deleted. The setting is on for this delete only.
CREATE FUNCTION delete_answer_revisions(started_before timestamptz) RETURNS bigint
LANGUAGE plpgsql AS $$
DECLARE
    deleted bigint;
BEGIN
    PERFORM set_config('english_school.revision_retention', 'on', true);
    DELETE FROM answer_revisions r
        USING exam_attempts a
        WHERE a.id = r.attempt_id AND a.started_at < started_before;
    GET DIAGNOSTICS deleted = ROW_COUNT;
    PERFORM set_config('english_school.revision_retention', 'off', true);
    RETURN deleted;
END;
$$;
