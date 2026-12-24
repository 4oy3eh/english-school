-- A student may be created without a password and pick their name from a
-- test's list, setting the password then (step 5.1i, owner 2026-12-24).
-- Teachers always have one. A teacher frees a taken name by clearing it.
ALTER TABLE users
    ALTER COLUMN password_hash DROP NOT NULL,
    ADD CONSTRAINT users_password_unless_student CHECK (password_hash IS NOT NULL OR role = 'student');
