-- Which paragraphs of a long text were on screen (step 3.5c): recorded once
-- scrolling has stopped for 1.5 s and the same paragraphs stayed in the
-- middle of the screen 2 s more. Paragraphs are numbered from 0, split at
-- blank lines (a text without any at single line breaks), as the runner and
-- the `integrity-review` skill both count them. Read by no rule.

ALTER TABLE integrity_events DROP CONSTRAINT integrity_events_kind_check;

ALTER TABLE integrity_events ADD CONSTRAINT integrity_events_kind_check CHECK (kind IN (
    'page_load',      -- the runner page opened (a reload too)
    'hidden',         -- the page stopped being visible: another tab or app
    'visible',        -- the page is visible again
    'blur',           -- the window lost focus, the page still visible
    'focus',          -- the window has focus again
    'answer',         -- the student changed the answer to `item_id`
    'paste',          -- text copied inside the test was pasted (allowed)
    'paste_blocked',  -- a paste or drop of text from outside, refused
    'insert',         -- text came into `item_id` without typing
    'part',           -- the part `section_id` is on screen (NULL: the review)
    'open',           -- the student opened the question `item_id`
    'device_info',    -- this browser's screen and model, once per browser
    'para'            -- paragraphs `para_from`..`para_to` of `section_id`'s text on screen
));

ALTER TABLE integrity_events
    -- `para`: the first and the last paragraph on screen, from 0.
    ADD COLUMN para_from smallint CHECK (para_from BETWEEN 0 AND 999),
    ADD COLUMN para_to smallint CHECK (para_to BETWEEN 0 AND 999),
    ADD CONSTRAINT integrity_events_para_check CHECK (
        (para_from IS NULL) = (para_to IS NULL) AND (para_from IS NULL OR para_from <= para_to)
    );
