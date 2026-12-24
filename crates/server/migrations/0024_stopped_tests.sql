-- "Stop the exam" closes an on-site test (owner, 2026-12-24): the attempts
-- that run are handed in, and nobody joins after it, latecomers included.
-- `stopped_at` is when the teacher stopped it; NULL while it runs. The
-- code is in `src/attempts/stop.rs` and `src/assignments/student.rs`.
ALTER TABLE assignments
    ADD COLUMN stopped_at timestamptz CHECK (isfinite(stopped_at)),
    ADD CONSTRAINT assignments_stopped_on_site CHECK (stopped_at IS NULL OR kind = 'on_site');
