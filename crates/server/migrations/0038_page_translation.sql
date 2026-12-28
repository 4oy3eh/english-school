-- The browser's page translation (owner, 2026-12-28): the app now asks
-- every translator not to translate its pages (`translate="no"`, class
-- `notranslate`, `<meta name="google" content="notranslate">`), so a test
-- that still gets translated was translated because the student made it so.
-- The runner records when it starts (`translated`, with the target language
-- when the page tells it and how it was seen) and when it ends
-- (`untranslated`); the integrity review annuls the answers given in
-- between. Read by no rule. `docs/DECISIONS.md`, "Page translation".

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
    'para',           -- paragraphs `para_from`..`para_to` of `section_id`'s text on screen
    'translated',     -- the browser started translating the page
    'untranslated'    -- the page is back in its own language
));

ALTER TABLE integrity_events
    -- `translated`: the language the page was translated into, as the
    -- translator wrote it into `<html lang>`; NULL when it did not.
    ADD COLUMN translated_to text CHECK (translated_to ~ '^[A-Za-z0-9-]{1,35}$'),
    -- `translated`: what showed it, comma separated: `class` (Chrome's
    -- `translated-ltr`/`translated-rtl` on `<html>`), `lang` (`<html lang>`
    -- changed by someone else than the app), `font` (Edge's and Google
    -- Translate's `<font>` wrappers), `sentinel` (a hidden English sentence
    -- of the page changed).
    ADD COLUMN detected_by text
        CHECK (detected_by ~ '^(class|lang|font|sentinel)(,(class|lang|font|sentinel)){0,3}$'),
    ADD CONSTRAINT integrity_events_translation_check CHECK (
        (kind = 'translated') = (detected_by IS NOT NULL)
        AND (translated_to IS NULL OR kind = 'translated')
    );
