-- The exam bank (step 2.3a): the year an exam is from, for filtering and
-- sorting, and the minutes of each of its papers.

-- The year of the paper, such as 2022 for "A2 Key 2022". Taken at import
-- from the file's `year`, else the first 19xx or 20xx in the title, else in
-- the id; NULL when there is none. The editor (step 2.4) corrects it.
ALTER TABLE exams
    ADD COLUMN year smallint CHECK (year BETWEEN 1900 AND 2099);

UPDATE exams SET year = coalesce(
    substring(title FROM '(?:^|[^0-9])((?:19|20)[0-9]{2})(?![0-9])'),
    substring(source_id FROM '(?:^|[^0-9])((?:19|20)[0-9]{2})(?![0-9])')
)::smallint;

-- Minutes of each paper of an exam. The papers follow from the level and
-- the sections' skills (`exams::papers::paper_for`); the whole test takes
-- their sum. Every paper of an exam has a row.
CREATE TABLE exam_papers (
    exam_id bigint NOT NULL REFERENCES exams (id) ON DELETE CASCADE,
    paper text NOT NULL CHECK (paper IN (
        'reading_writing', 'reading', 'reading_use_of_english', 'writing', 'listening', 'iq'
    )),
    minutes smallint NOT NULL CHECK (minutes BETWEEN 1 AND 600),
    PRIMARY KEY (exam_id, paper)
);

-- Exams imported before this step get the official Cambridge minutes, the
-- same table as `exams::papers::official_minutes`. A reasoning test (IQ)
-- has no official time: it gets 60 minutes until a teacher sets them.
INSERT INTO exam_papers (exam_id, paper, minutes)
SELECT DISTINCT e.id, p.paper, CASE
        WHEN p.paper = 'iq' THEN 60
        WHEN e.level = 'PRE_A1_STARTERS' THEN 20
        WHEN e.level IN ('A1_MOVERS', 'A2_FLYERS') AND p.paper = 'listening' THEN 25
        WHEN e.level = 'A1_MOVERS' THEN 30
        WHEN e.level = 'A2_FLYERS' THEN 40
        WHEN e.level = 'A2_KEY' AND p.paper = 'listening' THEN 35
        WHEN e.level = 'A2_KEY' THEN 60
        WHEN e.level = 'B1_PRELIMINARY' AND p.paper = 'listening' THEN 36
        WHEN e.level = 'B1_PRELIMINARY' THEN 45
        WHEN p.paper = 'listening' THEN 40
        WHEN e.level = 'B2_FIRST' AND p.paper = 'reading_use_of_english' THEN 75
        WHEN e.level = 'B2_FIRST' THEN 80
        ELSE 90
    END
FROM exams e
JOIN exam_sections s ON s.exam_id = e.id
CROSS JOIN LATERAL (SELECT CASE
        WHEN e.level = 'IQ' THEN 'iq'
        WHEN s.skill = 'listening' THEN 'listening'
        WHEN e.level IN ('PRE_A1_STARTERS', 'A1_MOVERS', 'A2_FLYERS', 'A2_KEY') THEN 'reading_writing'
        WHEN s.skill = 'writing' THEN 'writing'
        WHEN e.level IN ('B2_FIRST', 'C1_ADVANCED', 'C2_PROFICIENCY') THEN 'reading_use_of_english'
        ELSE 'reading'
    END AS paper) p;
