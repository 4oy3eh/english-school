-- The listening tracks of an attempt (step 3.2c): how far the student's
-- player got with each recording, so a reload neither resets a play limit
-- nor loses the place. The rules are in `src/attempts/listening.rs`; a
-- track without a row was never started. Written with the attempt's row
-- locked (`FOR UPDATE`), so one change sees the others.
CREATE TABLE attempt_tracks (
    attempt_id bigint NOT NULL REFERENCES exam_attempts (id),
    -- The part that starts the track: its id in the API.
    section_id bigint NOT NULL REFERENCES exam_sections (id),
    plays_started smallint NOT NULL CHECK (plays_started >= 0),
    phase text NOT NULL CHECK (phase IN ('playing', 'stopped', 'ended', 'skipped')),
    -- How far the current play got.
    position_ms integer NOT NULL CHECK (position_ms BETWEEN 0 AND 86400000),
    -- Load errors since the play last moved on; the second skips the track.
    errors smallint NOT NULL CHECK (errors >= 0),
    changed_at timestamptz NOT NULL,
    PRIMARY KEY (attempt_id, section_id)
);
