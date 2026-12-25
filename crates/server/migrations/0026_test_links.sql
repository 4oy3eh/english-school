-- A test in a window has a link of its own that cannot be guessed but reads
-- well (owner, 2026-12-25): `winter-2026/a2-0900-green-apple`. The season
-- comes from `opens_at` when the link is made, `link_name` is the
-- teacher's readable part (`a2-0900`), and two random English words end
-- it. The link replaces `/pick/<id>`, which let anyone open another
-- group's list. The code is in `src/assignments/link.rs`; a window test
-- saved before this migration gets its link when the server starts.
ALTER TABLE assignments
    ADD COLUMN link_name text CHECK (
        link_name ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(link_name) <= 30
    ),
    ADD COLUMN link text UNIQUE CHECK (
        link ~ '^(winter|spring|summer|autumn)-[0-9]{4}/[a-z0-9]+(-[a-z0-9]+)*$'
    ),
    ADD CONSTRAINT assignments_link_whole CHECK ((link IS NULL) = (link_name IS NULL)),
    ADD CONSTRAINT assignments_link_in_window CHECK (kind = 'window' OR link IS NULL);
