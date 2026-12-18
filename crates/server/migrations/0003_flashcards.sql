-- Flashcards scheduled by FSRS (trial step 4). A deck is a topic made by a
-- teacher and given to some students; each student has their own memory
-- state per card, and every answer is kept as an event.

CREATE TABLE decks (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    teacher_id bigint NOT NULL REFERENCES users (id),
    title text NOT NULL CHECK (title <> ''),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX decks_teacher_id ON decks (teacher_id);

-- Which students study a deck.
CREATE TABLE deck_students (
    deck_id bigint NOT NULL REFERENCES decks (id) ON DELETE CASCADE,
    student_id bigint NOT NULL REFERENCES users (id),
    PRIMARY KEY (deck_id, student_id)
);

CREATE INDEX deck_students_student_id ON deck_students (student_id);

CREATE TABLE cards (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    deck_id bigint NOT NULL REFERENCES decks (id) ON DELETE CASCADE,
    -- The prompt, for example the English word.
    front text NOT NULL CHECK (front <> ''),
    -- The expected answer the student types.
    back text NOT NULL CHECK (back <> ''),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX cards_deck_id ON cards (deck_id);

-- FSRS memory state of one card for one student, written after every
-- review. A card without a row here is new for that student.
CREATE TABLE card_states (
    student_id bigint NOT NULL REFERENCES users (id),
    card_id bigint NOT NULL REFERENCES cards (id) ON DELETE CASCADE,
    stability real NOT NULL,
    difficulty real NOT NULL,
    -- The fast stability trace of FSRS-7.
    stability_fast real NOT NULL,
    due timestamptz NOT NULL,
    last_review_at timestamptz NOT NULL,
    reviews integer NOT NULL CHECK (reviews > 0),
    PRIMARY KEY (student_id, card_id)
);

-- Every answer of a student (domain rule 3). Analytics and scheduling are
-- built on these rows, so they are never updated or deleted.
CREATE TABLE answer_events (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    student_id bigint NOT NULL REFERENCES users (id),
    card_id bigint NOT NULL REFERENCES cards (id),
    -- Where the answer was given; lessons and exams add their values later.
    mode text NOT NULL CHECK (mode IN ('flashcards')),
    -- What the student typed.
    answer text NOT NULL,
    correct boolean NOT NULL,
    -- Milliseconds from showing the card to the first correct letter;
    -- NULL when no typed letter was correct.
    response_ms integer CHECK (response_ms >= 0),
    -- Milliseconds from showing the card to sending the answer.
    total_ms integer NOT NULL CHECK (total_ms >= 0),
    -- FSRS grade derived from correctness and response time.
    grade text NOT NULL CHECK (grade IN ('again', 'hard', 'good', 'easy')),
    answered_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX answer_events_student_card ON answer_events (student_id, card_id, answered_at DESC);
