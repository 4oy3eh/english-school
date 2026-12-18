-- Answers given in a lesson room (trial step 5b) are events too (domain
-- rule 3). Such an answer is to an exam item, not a card, and has no FSRS
-- grade.

ALTER TABLE answer_events
    ALTER COLUMN card_id DROP NOT NULL,
    ADD COLUMN exam_item_id bigint REFERENCES exam_items (id),
    -- Exactly one thing was answered: a card or an exam item.
    ADD CONSTRAINT answer_events_one_target
        CHECK ((card_id IS NULL) <> (exam_item_id IS NULL)),
    DROP CONSTRAINT answer_events_mode_check,
    ADD CONSTRAINT answer_events_mode_check
        CHECK (mode IN ('flashcards', 'lesson')),
    ALTER COLUMN grade DROP NOT NULL,
    -- Only flashcard answers are graded for FSRS.
    ADD CONSTRAINT answer_events_grade_by_mode
        CHECK ((mode = 'flashcards') = (grade IS NOT NULL));

COMMENT ON COLUMN answer_events.response_ms IS
    'Flashcards: ms from showing the card to the first correct letter. Lesson: ms from the section first being shown in the room to the last change of the answer.';
COMMENT ON COLUMN answer_events.total_ms IS
    'Flashcards: ms from showing the card to sending. Lesson: ms from the section first being shown to the check.';

CREATE INDEX answer_events_student_exam_item ON answer_events (student_id, exam_item_id, answered_at DESC)
    WHERE exam_item_id IS NOT NULL;
