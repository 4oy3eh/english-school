-- Groups of students (step 3.1a). A group belongs to the school, like an
-- exam: any teacher sees and changes every group. Exams (step 3.1b) and
-- lessons are later given to a whole group.

CREATE TABLE groups (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL CHECK (name <> ''),
    -- The Cambridge level the group studies for; the reasoning test (IQ)
    -- is no level of a group.
    level text NOT NULL CHECK (level IN (
        'PRE_A1_STARTERS', 'A1_MOVERS', 'A2_FLYERS', 'A2_KEY', 'B1_PRELIMINARY',
        'B2_FIRST', 'C1_ADVANCED', 'C2_PROFICIENCY'
    )),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Names are unique regardless of case, like usernames.
CREATE UNIQUE INDEX groups_name_key ON groups (lower(name));

-- A student may be in several groups. Deleting a group keeps its students.
CREATE TABLE group_members (
    group_id bigint NOT NULL REFERENCES groups (id) ON DELETE CASCADE,
    student_id bigint NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (group_id, student_id)
);

CREATE INDEX group_members_student ON group_members (student_id);
