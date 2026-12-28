-- The text of a refused paste or drop (owner, 2026-12-28): a ready text
-- pasted from outside is a strong sign, and its length alone does not say
-- what it was. Only `paste_blocked` carries it; the page cuts it to its
-- first 4000 code points (`chars` keeps the whole length), the server
-- refuses a longer one, and this check is the last guard. Events recorded
-- before this change have none. Kept in the school's own database, shown
-- only to teachers and to the integrity review; `docs/DECISIONS.md`,
-- "The text of a refused paste".

ALTER TABLE integrity_events
    ADD COLUMN refused_text text CHECK (char_length(refused_text) BETWEEN 1 AND 4000),
    ADD CONSTRAINT integrity_events_refused_text_kind_check CHECK (
        refused_text IS NULL OR kind = 'paste_blocked'
    );
