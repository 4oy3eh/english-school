# integrity/timeline

The behaviour timeline (`docs/MCP.md`, step 4b): the numbers the
`integrity-review` skill's `review.py` computed from a CSV export, now
computed by the server from the same tables for the MCP tool
`behaviour_timeline` (`mcp/timeline.rs`), and the parts a student finished
for `inbox`. Advisory like the rest of `integrity`: nothing that grades
reads it.

Each function names the `review.py` function it ports, and the constants
keep `review.py`'s names and values: 250 words a minute and 2 s to click
(`FAST_WPM`, `CLICK_SECONDS`), 100 words for a long text (`LONG_TEXT`),
half the questions for the same part (`SAME_PART`), 0.8 answered and right
(`MOST_ANSWERED`, `MOSTLY_RIGHT`), ×1.3 and ×0.7 for an inversion
(`SLOWER`, `FASTER`), 2 s within and 2 s away for a return, 3 for a strong
verdict, 60 s after a return, 10 s for a reload that is no leave, 1 s for
the part shown after a return (`SETTLE`).

| Item | Where | What it does |
|---|---|---|
| `Data`, `Attempt`, `Item`, `Mark`, `Share`, `right_by_key`, `peer_share` | `mod.rs` | The attempt reviewed and its peers as the reports read them; whether the key accepts an answer; how many peers got a question right, the same question in another test matched by its content without the id. |
| `Placed`, `Screen`, `place`, `screen_at`, `visits`, `away_between`, `local_clock`, `local_day`, `local_moment` | `clock.rs` | Each page's events on one clock (the earliest arrival minus `page_ms`), the part on screen at a moment, the stays on each part, the time away within a span; the PC's local time of day, its day and offset, and a local `HH:MM:SS` read back. |
| `words`, `paragraphs`, `item_words`, `read_item`, `part_title`, names | `text.rs` | How `review.py` counts words and paragraphs (the runner's `reading.ts` rule), which questions are read on screen, a part's title before its subtitle, a question's and a part's name. |
| `away::report` | `away.rs` | Each leave: kind, length, the part before and on return, the question last answered, the answers and the pastes of the minute after, a refused paste with its text (fenced by `behaviour_timeline`). |
| `parts::report` | `parts.rs` | Each part: first seen, visits, time on screen with the time away, the first answers' order and gaps, each question's marks and the peers right, the answer's first 40 characters. |
| `returns::report` | `returns.rs` | Read questions answered within 2 s after 2 s away or more: time on it before leaving against reading time, right by key, peers right, the count of right answers too fast and its verdict. |
| `pace::report` | `pace.rs` | Each read part (sections grouped by title): `text` or `items`, seconds, words a minute, the peers' median and the index, right against the peers; the long texts above native speed; the pace inversion over every read part. |
| `translated::report`, `signs_text` | `translated.rs` | Each translation of the page by the browser: when, how long, ended by `untranslated` or a page load, the language and what showed it, and the questions answered on that page while it lasted (annulled by the review). |
| `window::report` | `window.rs` | Between two moments: the part at the start, the paragraphs last on screen before, every event (at most 300, a refused paste with its text, fenced by `behaviour_timeline`), the time on screen per part and the time away. |
| `finished`, `unreviewed` | `finished.rs` | The parts finished (moved on after an answer, or handed in) and those no review covers (a review of the part, or of the whole attempt after it was finished). |
| `load`, `load_test`, `unreviewed_parts` | `load.rs` | The attempt and its peers (its test's other attempts and every attempt of another test sharing a question by content) from the database; every attempt of a test with all their peers at once (`load_test`, for screening); the parts of a test finished and not reviewed. |
| `screening::screen`, `Flag`, `Tier`, `Extra`, `load_extra` | `screening/` | The signs one attempt tripped for `integrity_flags`, each with its tier, part, numbers and evidence, built on `away`, `returns`, `pace` and the clock: `leaves.rs` (three leaves, right answers too fast after returns), `inputs.rs` (refused pastes, big or scripted inserts), `silence.rs` (a silent part then right, a burst after a silence), `parts.rs` (pace inversion, hard over easy, strong and weak, faster than a native, many moves), `answers.rs` (fixed on a return, an even pace, shifted answers), `chance.rs` (right beyond chance, rare wrong answers shared), `writing.rs` (a long text with no pause and no revising). `load.rs` reads every attempt's answers and saves and its student. Each threshold is a named constant with its reason. |

Peers are matched as `review.py` matched the attempts of an export: a
question by its content without the id, a part by sharing at least half the
questions of the smaller one.

Tests: `tests.rs` (the numbers on made-up attempts),
`screening/tests.rs` (each sign on a made-up attempt, and a clean one),
`crates/server/tests/mcp_timeline.rs` and `mcp_integrity_flags.rs`
(through MCP).
