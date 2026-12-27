# ai

The AI layer (step 4.1). Every AI task is a job in Postgres (`ai_jobs`):
nothing is lost or paid twice, and a slow provider never blocks a request.
A job goes to the first provider that is available in the teacher's order
(`ai_providers`), and to the next one when that provider fails. Every call
of a provider, done or failed, leaves a row in `ai_calls` with the model id,
the tokens and the latency (domain rule 4) and a log line. The decisions are
in `docs/DECISIONS.md`, "AI layer".

| Item | Where | What it does |
|---|---|---|
| `Ai` | `mod.rs` | The providers the app calls and the worker token of the skill; in `AppState.ai`. `main` fills it from the environment and the data directory. |
| `ProviderName`, `Provider`, `Reply`, `Failure` | `provider.rs` | The four providers (`claude_code`, `openai`, `claude_api`, `gemini`), the trait of those the app calls (name, available, run), what a call returns. |
| `ProviderRow`, `available_order` | `provider.rs` | The providers a job may go to now: the enabled ones in the teacher's order that are available. Pure; unit tests beside it. |
| `can_be_on` | `provider.rs` | Whether a provider can be turned on: Claude Code always (its jobs wait for the skill), an API only with its key and model. One that cannot counts as off in the order, the fall through and Settings › AI, whatever its saved switch says. |
| `enqueue`, `claim`, `complete`, `fail`, `expire_leases` | `jobs.rs` | The queue. `claim` takes the oldest pending job whose turn it is for a provider (the first of the order it has not failed on) in one `UPDATE … FOR UPDATE SKIP LOCKED`, and holds it for a lease. `complete` and `fail` write the result or the failure only when the provider still holds the job, with its `ai_calls` row, in one transaction. A failure puts the job back for the next provider; it fails with its last error once no enabled provider that can be on (`can_be_on`) is left untried, or after `MAX_FAILURES` (3) failed calls. A lease that runs out is a failure of its provider. |
| `load_order`, `mark_skill_seen` | `jobs.rs` | The order with the availability: Claude Code while a skill asked for work within the last 15 minutes, an API when it is configured. |
| `run_once`, `work_forever` | `worker.rs` | The app's worker: every 5 s it fails the jobs whose lease ran out and gives the waiting jobs to the API providers whose turn it is; a result its kind refuses is that provider's failure. Jobs whose turn is Claude Code's wait for the skill. |
| `ApiStub`, `providers_from_env` | `api.rs` | `OpenAI`, Claude and Gemini as stubs: available once `OPENAI_API_KEY` and `AI_OPENAI_MODEL`, `ANTHROPIC_API_KEY` and `AI_CLAUDE_MODEL`, or `GEMINI_API_KEY` and `AI_GEMINI_MODEL` are set; every call fails ("not built yet"), so the job goes on. A real client replaces a stub when a task needs it. |
| `accept`, `done` | `kinds.rs` | What a kind of job adds to the queue: `accept` checks a result before it is stored (`Finish::Refused` with a reason when it does not fit), `done` acts on it in the same transaction. `writing.grade` (`../results/writing.rs`), `attempt.feedback` (`../results/feedback.rs`, `accept` only) and `item.explain` (`../explanations/drafts.rs`, `accept` only) have them; other kinds pass. |
| `routes` | `mod.rs` | The skill's routes and the teacher's, merged. |
| `get_providers`, `set_providers` | `settings.rs` | The teacher's routes for the order (below). |
| `FeedbackLanguage`, `feedback_language`, `get_feedback_language`, `set_feedback_language` | `settings.rs` | The language the AI writes the feedback by skill in (step 4.2b): one setting of the school in `school_settings` (migration `0020_feedback.sql`), read when a job is queued, and its routes (below). |
| `load_or_create_token` | `skill.rs` | The HTTP routes of a Claude Code skill, kept for a build without the MCP job tools (`crate::mcp` has the same as tools, `.claude/skills/ai-worker/`), and its worker token: 32 random bytes as hex in `ai-worker-token` in the data directory, made at the first start. |

Lease and presence: an API holds a job for 10 minutes, the skill for 15. The
skill counts as present for 15 minutes after it last asked for work, so its
jobs wait for it while it works on one; after that they go to the next
provider in the order.

Routes, for the skill only, with `Authorization: Bearer <worker token>`
(`401` without it or with a wrong one; a server without a token lets nobody
in):

| Route | Answer |
|---|---|
| `POST /api/ai/jobs/claim` | Marks the skill present and takes the oldest job whose turn is Claude Code's: `200 {"id", "kind", "input", "lease_seconds"}`, or `204` when none waits |
| `POST /api/ai/jobs/{id}/result` | `{"result", "model_id"}`: the job is done, `204`; the log row has the model id and no tokens (the skill cannot see them); `422` with a sentence when its kind refuses the result, and the skill still holds the job (fix it and send again, or send a failure); `409` when the skill does not hold the job (unknown, finished, or the lease ran out); `422` for an empty model id or one over 200 characters |
| `POST /api/ai/jobs/{id}/failure` | `{"error", "model_id"?}`: the job goes to the next provider, `204`; `409` as above; `422` for an empty error or one over 2000 characters |

The teacher's routes, with a teacher's session (`401` without one, `403`
for a student):

| Route | Answer |
|---|---|
| `GET /api/ai/providers` | The providers in order: `[{"name", "enabled", "configured", "ready", "seen_seconds_ago"}]`. `configured`: it can be turned on (Claude Code always, an API with its key and model); `enabled` is false for one that cannot. `ready`: it could take a job now, on or off (the skill asked for work in the last 15 minutes; an API has its key and model). `seen_seconds_ago`: since the skill last asked, by the server's clock; `null` when it never did, and for an API |
| `PUT /api/ai/providers` | `[{"name", "enabled"}]`, first one first, every provider once: the new order, in one transaction (every `priority` moves out of the way by 100, then takes its place, as it is unique); answers like `GET`. `422` when the list leaves one out, names one twice or names an unknown one, and `422` with `{"reason"}` when it turns on an API without its key or model |
| `GET /api/ai/feedback-language` | `{"language"}`: `en`, `uk` or `ru`, the language the next feedback is written in |
| `PUT /api/ai/feedback-language` | `{"language"}`: sets it, answers like `GET`; feedback queued before keeps its language. `422` for another code |

Tests: `available_order`, `can_be_on` and the token beside their code;
the order, the fall through, a job done once by two workers, the log rows,
a job that ends failed (no provider with a key left, retries run out), the
skill's routes, the teacher's order and the refused switch in
`tests/ai.rs` with fake providers; a
refused result (the next provider for one the app calls, `422` for the
skill) in `tests/writing.rs`.
