-- Baseline: proves the migration pipeline (embedded with `sqlx::migrate!`,
-- applied at start-up and in tests). Tables arrive with the features that use
-- them, starting with accounts in trial step 2.
SELECT 1;
