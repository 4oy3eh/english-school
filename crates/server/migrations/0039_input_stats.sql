-- How the text of an answer field arrived (owner, 2026-12-28): on phones
-- students enter words through the keyboard's suggestions, swipe typing,
-- autocorrect and dictation instead of typing letters, and the browser
-- does not say which. The page counts each input by how much text it
-- added at once and sends the counts per item in an `input_stats` event
-- (when the field loses the focus or the page is hidden): seven numbers,
-- in this order: inputs of one character, inputs of 2-11 characters and
-- their characters, inputs of 12 or more and their characters,
-- replacements and the characters of the replacing words. Read by no
-- rule; `docs/DECISIONS.md`, "How the text arrived".
--
-- A refused keyboard text (the keyboard's clipboard, dictation committed
-- at once) is a `paste_blocked` event with its `input_type`; that column
-- has no constraint by kind, so it needs no change here.

ALTER TABLE integrity_events DROP CONSTRAINT integrity_events_kind_check;

ALTER TABLE integrity_events ADD CONSTRAINT integrity_events_kind_check CHECK (kind IN (
    'page_load',      -- the runner page opened (a reload too)
    'hidden',         -- the page stopped being visible: another tab or app
    'visible',        -- the page is visible again
    'blur',           -- the window lost focus, the page still visible
    'focus',          -- the window has focus again
    'answer',         -- the student changed the answer to `item_id`
    'paste',          -- text copied inside the test was pasted (allowed)
    'paste_blocked',  -- a paste, drop or keyboard text from outside, refused
    'insert',         -- text came into `item_id` without typing
    'part',           -- the part `section_id` is on screen (NULL: the review)
    'open',           -- the student opened the question `item_id`
    'device_info',    -- this browser's screen and model, once per browser
    'para',           -- paragraphs `para_from`..`para_to` of `section_id`'s text on screen
    'translated',     -- the browser started translating the page
    'untranslated',   -- the page is back in its own language
    'input_stats'     -- how the text of `item_id`'s field arrived
));

ALTER TABLE integrity_events
    ADD COLUMN input_stats integer[] CHECK (
        array_ndims(input_stats) = 1
        AND array_length(input_stats, 1) = 7
        AND array_position(input_stats, NULL) IS NULL
        AND 0 <= ALL (input_stats)
    ),
    ADD CONSTRAINT integrity_events_input_stats_kind_check CHECK (
        (input_stats IS NOT NULL) = (kind = 'input_stats')
    );
