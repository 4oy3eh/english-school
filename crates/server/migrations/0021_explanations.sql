-- Explanations of items, first experiment (step 4.3): an `item.explain`
-- job drafts why an item's answer is right, in English, Ukrainian and
-- Russian; the teacher marks each draft satisfied or not, corrects it, and
-- only an approved text is shown (domain rule 1). The marks are kept: they
-- measure how often a draft is right and how long it should be. The code
-- is in `src/explanations/`; `docs/DECISIONS.md`, "Explanations".

-- The item each `item.explain` job explains. Its result, as checked, stays
-- in `ai_jobs.result` and is never changed.
CREATE TABLE explanation_jobs (
    job_id bigint PRIMARY KEY REFERENCES ai_jobs (id),
    exam_id bigint NOT NULL REFERENCES exams (id) ON DELETE CASCADE,
    -- The item as the AI saw it, in a published version.
    item_id bigint NOT NULL REFERENCES exam_items (id) ON DELETE CASCADE,
    -- `COALESCE(lineage, id)` of the item: its copies in later versions
    -- share it, so an approved text follows the question.
    line bigint NOT NULL,
    -- What the AI was shown (`explanations::prompt::Basis`): once the
    -- question of the line differs from it, the text is stale.
    basis jsonb NOT NULL,
    -- The length the prompt asked for, drawn at random per draft: the
    -- experiment compares the two.
    length text NOT NULL CHECK (length IN ('short', 'full')),
    -- The language the teacher judged the draft in: English from B2 up,
    -- else the school's (`school_settings`). Every draft has all three.
    language text NOT NULL CHECK (language IN ('en', 'uk', 'ru')),
    asked_by bigint NOT NULL REFERENCES users (id),
    asked_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX explanation_jobs_line ON explanation_jobs (exam_id, line);

-- The teacher's mark of a draft, and the texts approved from it.
CREATE TABLE explanation_reviews (
    job_id bigint PRIMARY KEY REFERENCES explanation_jobs (job_id) ON DELETE CASCADE,
    satisfied boolean NOT NULL,
    -- Why not, for an unsatisfied draft.
    reason text CHECK (reason IN ('wrong', 'too_long', 'too_short', 'unclear', 'not_needed')),
    -- What is wrong, in the teacher's words: the reason alone does not
    -- say what to change.
    comment text CHECK (length(comment) BETWEEN 1 AND 2000),
    -- `explanations::prompt::Texts` as approved: the AI's for a satisfied
    -- draft, the teacher's correction otherwise; NULL: not used.
    approved jsonb,
    teacher_id bigint NOT NULL REFERENCES users (id),
    reviewed_at timestamptz NOT NULL,
    CHECK (satisfied = (reason IS NULL)),
    CHECK (satisfied = (comment IS NULL)),
    CHECK (NOT satisfied OR approved IS NOT NULL)
);
