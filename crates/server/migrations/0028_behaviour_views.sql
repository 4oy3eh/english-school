-- Where the student was and on which device (step 3.5b): every move
-- between parts (the review screen too), every question opened, and the
-- device's screen (and model, where the browser tells it) once per browser.
-- Still apart from grading and read by no rule: the teacher's behaviour list
-- and the `integrity-review` skill read them.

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
    'device_info'     -- this browser's screen and model, once per browser
));

ALTER TABLE integrity_events
    -- `part`: the part shown; NULL is the review screen.
    ADD COLUMN section_id bigint REFERENCES exam_sections (id),
    -- `device_info`: the device's model as the browser tells it (Chromium
    -- in a secure context only); NULL when it does not.
    ADD COLUMN model text CHECK (length(model) BETWEEN 1 AND 64),
    -- `device_info`: the screen in CSS pixels and the pixel ratio in percent.
    ADD COLUMN screen_w integer CHECK (screen_w BETWEEN 1 AND 10000),
    ADD COLUMN screen_h integer CHECK (screen_h BETWEEN 1 AND 10000),
    ADD COLUMN dpr_pct smallint CHECK (dpr_pct BETWEEN 50 AND 800);
