-- A card removed from a deck after a student answered it is hidden, not
-- deleted (step 1.3): its answer events keep pointing at it. A card nobody
-- answered is deleted instead.

ALTER TABLE cards ADD COLUMN hidden_at timestamptz;

COMMENT ON COLUMN cards.hidden_at IS
    'When the teacher removed the card; NULL while it is in the deck. A hidden card is left out of the deck and of reviews.';
