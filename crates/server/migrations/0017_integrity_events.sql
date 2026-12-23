-- What a student's browser recorded during an attempt (step 3.4a): leaving
-- the tab, the window losing focus, answer moments, pastes, text that came
-- in without typing, page loads. Append-only and apart from grading: a
-- flag made from these events never changes a score. The rules that read
-- them are step 3.4b; `docs/DECISIONS.md`, "Integrity".

CREATE TABLE integrity_events (
    id bigserial PRIMARY KEY,
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    -- One load of the runner page: a random id the page made.
    page text NOT NULL CHECK (page ~ '^[A-Za-z0-9-]{8,64}$'),
    -- The event's number on its page: an event sent twice (a retry, the
    -- unsent events of a closed page sent by the next one) is kept once.
    seq integer NOT NULL CHECK (seq >= 0),
    kind text NOT NULL CHECK (kind IN (
        'page_load',      -- the runner page opened (a reload too)
        'hidden',         -- the page stopped being visible: another tab or app
        'visible',        -- the page is visible again
        'blur',           -- the window lost focus, the page still visible
        'focus',          -- the window has focus again
        'answer',         -- the student changed the answer to `item_id`
        'paste',          -- text copied inside the test was pasted (allowed)
        'paste_blocked',  -- a paste or drop of text from outside, refused
        'insert'          -- text came into `item_id` without typing
    )),
    -- When it happened, in milliseconds since its page opened, by the
    -- page's monotonic clock: the gaps between events of one page are
    -- exact, whatever the network did.
    page_ms bigint NOT NULL CHECK (page_ms >= 0),
    item_id bigint REFERENCES exam_items (id),
    -- `paste`, `paste_blocked`, `insert`: how many characters (never the
    -- text itself).
    chars integer CHECK (chars >= 0),
    -- `insert`: the browser's input type (`insertReplacementText`, …) and
    -- whether a script made the input rather than the user.
    input_type text CHECK (length(input_type) <= 48),
    scripted boolean,
    -- `page_load`: the browser's id kept in its storage (another id is
    -- another browser or device) and its User-Agent header, read by the
    -- server.
    device text CHECK (device ~ '^[A-Za-z0-9-]{8,64}$'),
    user_agent text CHECK (length(user_agent) <= 512),
    -- When the server got it; the page's clock is not trusted for it.
    received_at timestamptz NOT NULL,
    UNIQUE (attempt_id, page, seq)
);

COMMENT ON TABLE integrity_events IS
    'Behaviour recorded by the runner page; append-only (a trigger refuses UPDATE and DELETE), never read by grading.';

-- Append-only: an event once written is never changed or removed.
CREATE FUNCTION integrity_events_append_only() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'integrity_events is append-only';
END;
$$;

CREATE TRIGGER integrity_events_append_only
    BEFORE UPDATE OR DELETE ON integrity_events
    FOR EACH ROW EXECUTE FUNCTION integrity_events_append_only();
