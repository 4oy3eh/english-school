-- Two kinds of test (step 5.1a). A test `in a window` is today's: students
-- join from `opens_at` until before `closes_at`, each when they like, with
-- the full minutes. A test `on site` is sat by everyone at once: every
-- attempt's time runs from `starts_at`, so a student who comes late has
-- less time. `starts_at` NULL waits for the teacher's "Start now". An
-- on-site test has no window. The code is in `src/assignments/`.
ALTER TABLE assignments
    ADD COLUMN kind text NOT NULL DEFAULT 'window' CHECK (kind IN ('window', 'on_site')),
    ADD COLUMN starts_at timestamptz CHECK (isfinite(starts_at)),
    ALTER COLUMN opens_at DROP NOT NULL,
    ALTER COLUMN closes_at DROP NOT NULL,
    ADD CONSTRAINT assignments_schedule_by_kind CHECK (
        CASE kind
            WHEN 'window' THEN opens_at IS NOT NULL AND closes_at IS NOT NULL AND starts_at IS NULL
            ELSE opens_at IS NULL AND closes_at IS NULL
        END
    );

ALTER TABLE assignments ALTER COLUMN kind DROP DEFAULT;
