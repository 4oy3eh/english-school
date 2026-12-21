-- Tests (step 3.1b): an exam from the bank given to chosen students in a
-- window of time. The exam is the template ("A2 Key 2016"); a test is one
-- sitting of it ("A2 Key for group 1"), and one exam may have many tests.
-- The interface calls them tests; the code calls them assignments, apart
-- from the tests of the code.

CREATE TABLE assignments (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    title text NOT NULL CHECK (title <> ''),
    -- An exam used by a test is not deleted.
    exam_id bigint NOT NULL REFERENCES exams (id),
    -- The papers sat, a non-empty part of the published version's papers.
    papers text[] NOT NULL CHECK (
        cardinality(papers) > 0
        AND papers <@ ARRAY[
            'reading_writing', 'reading', 'reading_use_of_english', 'writing', 'listening', 'iq'
        ]::text[]
    ),
    -- The whole test's minutes when the teacher set them; NULL: the sum of
    -- the exam's minutes of the chosen papers (the Cambridge times unless
    -- changed in the bank).
    minutes smallint CHECK (minutes BETWEEN 1 AND 600),
    -- Students join from `opens_at` until before `closes_at`.
    opens_at timestamptz NOT NULL,
    closes_at timestamptz NOT NULL,
    created_by bigint NOT NULL REFERENCES users (id),
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (isfinite(opens_at) AND isfinite(closes_at) AND closes_at > opens_at)
);

CREATE INDEX assignments_exam ON assignments (exam_id);

-- The students of a test, each with extra minutes of their own.
CREATE TABLE assignment_students (
    assignment_id bigint NOT NULL REFERENCES assignments (id) ON DELETE CASCADE,
    student_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    extra_minutes smallint NOT NULL DEFAULT 0 CHECK (extra_minutes BETWEEN 0 AND 600),
    PRIMARY KEY (assignment_id, student_id)
);

CREATE INDEX assignment_students_student ON assignment_students (student_id);

-- A student's attempt at a test, made when the student joins: on the
-- exam's version published at that moment, which it keeps. One per student
-- and test. A student who joined stays in the test, so a test someone
-- joined is not deleted (the foreign key refuses both).
CREATE TABLE exam_attempts (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    assignment_id bigint NOT NULL,
    student_id bigint NOT NULL,
    version_id bigint NOT NULL REFERENCES exam_versions (id),
    started_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (assignment_id, student_id),
    FOREIGN KEY (assignment_id, student_id)
        REFERENCES assignment_students (assignment_id, student_id)
);

CREATE INDEX exam_attempts_version ON exam_attempts (version_id);
