-- The skill a section's marks are reported under when it is not its paper
-- (step 2.1): B2-C2 Reading and Use of English parts 2-4 sit in the Reading
-- paper but are reported as Use of English. NULL: the paper's skill.
ALTER TABLE exam_sections
    ADD COLUMN reported_skill text
    CHECK (reported_skill IN ('reading', 'use_of_english', 'listening', 'writing'));
