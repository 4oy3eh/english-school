-- The AI layer (step 4.1): every AI task is a job in Postgres, done by the
-- first provider that is available in the teacher's order; a provider that
-- fails passes the job to the next. Every call of a provider leaves a row
-- with its model id, tokens and latency (domain rule 4). `docs/DECISIONS.md`,
-- "AI layer".

-- The providers in the teacher's order. `claude_code` is a Claude Code skill
-- that asks the app for work over HTTP; the others are APIs the app calls.
CREATE TABLE ai_providers (
    name text PRIMARY KEY
        CHECK (name IN ('claude_code', 'openai', 'claude_api', 'gemini')),
    -- 1 goes first.
    priority integer NOT NULL UNIQUE CHECK (priority > 0),
    -- The teacher turned it off: it gets no job.
    enabled boolean NOT NULL DEFAULT true,
    -- `claude_code`: when a skill last asked for work; it counts as
    -- available for a while after that.
    seen_at timestamptz
);

INSERT INTO ai_providers (name, priority) VALUES
    ('claude_code', 1),
    ('openai', 2),
    ('claude_api', 3),
    ('gemini', 4);

CREATE TABLE ai_jobs (
    id bigserial PRIMARY KEY,
    -- What to do (`writing.grade`, `item.explain`, …); each kind defines its
    -- input and its result.
    kind text NOT NULL CHECK (kind ~ '^[a-z][a-z0-9_.]{0,63}$'),
    input jsonb NOT NULL,
    status text NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'running', 'done', 'failed')),
    -- The provider running it, or the last one that did.
    provider text REFERENCES ai_providers (name),
    -- `running`: when the provider took it and until when it holds it; a
    -- job not finished by then counts as a failure of that provider.
    claimed_at timestamptz,
    lease_until timestamptz,
    -- `done`: what the provider returned.
    result jsonb,
    -- `failed`: the last provider's error, once every enabled one failed.
    error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz,
    CHECK (status <> 'running'
           OR (provider IS NOT NULL AND claimed_at IS NOT NULL AND lease_until IS NOT NULL)),
    CHECK ((status = 'done') = (result IS NOT NULL))
);

-- The jobs still to do, oldest first.
CREATE INDEX ai_jobs_open ON ai_jobs (id) WHERE status IN ('pending', 'running');

-- One row per call of a provider, done or failed.
CREATE TABLE ai_calls (
    id bigserial PRIMARY KEY,
    job_id bigint NOT NULL REFERENCES ai_jobs (id),
    provider text NOT NULL REFERENCES ai_providers (name),
    -- The model that answered; NULL only when a failure came before one
    -- was named (a lease that ran out).
    model_id text CHECK (length(model_id) BETWEEN 1 AND 200),
    -- NULL when the provider cannot see them: a Claude Code skill does not
    -- know its own token counts (`docs/DECISIONS.md`, "AI layer").
    input_tokens integer CHECK (input_tokens >= 0),
    output_tokens integer CHECK (output_tokens >= 0),
    -- From taking the job to its result, by the server's clock.
    latency_ms bigint NOT NULL CHECK (latency_ms >= 0),
    outcome text NOT NULL CHECK (outcome IN ('done', 'failed')),
    error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK ((outcome = 'failed') = (error IS NOT NULL))
);

CREATE INDEX ai_calls_job ON ai_calls (job_id);
