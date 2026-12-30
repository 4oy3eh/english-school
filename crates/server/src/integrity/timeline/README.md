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
| `Data`, `Attempt`, `Item`, `Mark`, `Share`, `right_by_key`, `peer_share`, `median` | `mod.rs` | The attempt reviewed and its peers as the reports read them, the attempt's saves included; whether the key accepts an answer; how many peers got a question right, the same question in another test matched by its content without the id. |
| `Placed`, `Screen`, `place`, `screen_at`, `visits`, `away_between`, `local_clock`, `local_day`, `local_moment` | `clock.rs` | Each page's events on one clock (the earliest arrival minus `page_ms`), the part on screen at a moment, the stays on each part, the time away within a span; the PC's local time of day, its day and offset, and a local `HH:MM:SS` read back. |
| `words`, `paragraphs`, `item_words`, `read_item`, `part_title`, names | `text.rs` | How `review.py` counts words and paragraphs (the runner's `reading.ts` rule), which questions are read on screen, a part's title before its subtitle, a question's and a part's name. |
| `away::report` | `away.rs` | Each leave: kind, length, the part before and on return, the question last answered, the answers and the pastes of the minute after, a refused paste with its text (fenced by `behaviour_timeline`). |
| `parts::report` | `parts.rs` | Each part: first seen, visits, time on screen with the time away, the first answers' order and gaps, each question's marks and the peers right, the answer's first 40 characters. |
| `returns::report` | `returns.rs` | Read questions answered within 2 s after 2 s away or more: time on it before leaving against reading time, right by key, peers right, the count of right answers too fast and its verdict. |
| `pace::report` | `pace.rs` | Each read part (sections grouped by title): `text` or `items`, seconds, words a minute, the peers' median and the index, right against the peers; the long texts above native speed; the pace inversion over every read part. |
| `translated::report`, `signs_text` | `translated.rs` | Each translation of the page by the browser: when, how long, ended by `untranslated` or a page load, the language and what showed it, and the questions answered on that page while it lasted (annulled by the review). |
| `listening::analyse`, `plays`, `place_answer`, `play_start`, `guess_chance`, `Heard`, `Clue`, `TrackState`, `Save`, `Answered`, `Place`, `Group` | `listening/mod.rs` | Each recording of an attempt's Listening (a part without its own recording continues the one before), its play's start from the player's last state, and each answer placed against its question's clues: `before` the first hearing's, `in time` (to 30 s after a clue's end), `far`; grouped as during, right after (60 s), late (120 s) and far after the recording's end; a right answer that replaced a different one after the end or more than 120 s after its clue (from the answer's saves). |
| `listening::report::report`, `Listening` | `listening/report.rs` | The `listening` report: each recording with its play and questions, the answers counted per part and over the paper with the chance of guessing the `before` and `far` ones, the batches entered after the end with what makes each a sign, the student's summary line, the questions without clues. |
| `listening::unplayed::answered`, `tally`, `Unplayed` | `listening/unplayed.rs` | The questions answered under a recording with no start (mostly never played), which cannot be placed: each with its result, and counted with the chance of the right choices by guessing, for the `listening` report. |
| `listening::load::read` | `listening/load.rs` | The recording each part starts, the players' states (`attempt_tracks`), the Listening answers' saves replayed, and each item's clues found by `exams::clues::heard_key` under its own recording. |
| `writing::report`, `Text`, `Pause`, `Keyboard`, `stats_text` | `writing.rs` | Each Writing text from its saves: span, characters per typing minute, saves, the largest insert, what was deleted, the keyboard's counts and the share that came as whole words, each pause of 8 s or more placed in the text as it stood (`… ▮ …`), the median of the shorter gaps, and a note when the saves stop short of the answer; from the answer events, placed by the share of typing, for an attempt without saves. |
| `replay::report`, `Replay`, `Save` | `replay.rs` | Every save of one answer, else of every answer of a part, else of every Writing answer (the others named): when, the gap, where, what it removed and put in, the text around the change after a pause; at most 200, the rest counted and read with `skip`. |
| `devices::load`, `devices::report`, `Browser`, `Other` | `devices.rs` | Every browser of the attempt by its stored id: its screen and model (recorded once, maybe in another attempt), its page loads, its User-Agents, and the other attempts of any test taken on it. `load` reads them from every attempt. |
| `every::report`, `Timeline`, `Line` | `every.rs` | Every event with the gap since the one before, the part on screen and what it concerns, an answer given while the page was translated marked; with `part`, those while it was on screen and of its questions; at most 200, the rest counted and read with `skip`. |
| `Revision`, `replay` | `saves.rs` | An answer's saves as splices in code points, replayed from an empty text: one copy for screening, Listening, `writing` and `replay`. |
| `window::report` | `window.rs` | Between two moments: the part at the start, the paragraphs last on screen before, every event (at most 200, read on with `skip`; a refused paste with its text, fenced by `behaviour_timeline`), the time on screen per part and the time away. |
| `finished`, `unreviewed` | `finished.rs` | The parts finished (moved on after an answer, or handed in) and those no review covers (a review of the part, or of the whole attempt after it was finished). |
| `load`, `load_test`, `unreviewed_parts` | `load.rs` | The attempt and its peers (its test's other attempts and every attempt of another test sharing a question by content) from the database; every attempt of a test with all their peers at once (`load_test`, for screening); the parts of a test finished and not reviewed. |
| `screening::screen`, `Flag`, `Tier`, `Extra`, `load_extra` | `screening/` | The signs one attempt tripped for `integrity_flags`, each with its tier, part, numbers and evidence, built on `away`, `returns`, `pace`, `translated` and the clock: `leaves.rs` (three leaves, right answers too fast after returns), `inputs.rs` (refused pastes, big or scripted inserts), `silence.rs` (a silent part then right, a burst after a silence), `parts.rs` (pace inversion, hard over easy, strong and weak, faster than a native, many moves), `answers.rs` (fixed on a return, an even pace, shifted answers), `chance.rs` (right beyond chance, rare wrong answers shared), `writing.rs` (a long text with no pause and no revising), `listening.rs` (right before the clue beyond guessing, many right first given long after the recording, a recording never played, a right answer changed late), `translated.rs` (the page translated: an annul with answers given during it, else a suspicion). `load.rs` reads every attempt's answers and saves and its student. Each threshold is a named constant with its reason. |

Peers are matched as `review.py` matched the attempts of an export: a
question by its content without the id, a part by sharing at least half the
questions of the smaller one.

Tests: `tests.rs` (the numbers on made-up attempts), `listening/tests.rs`
(placement, the report and the Listening signs),
`tests_saves.rs` (`writing`, `replay`, `devices`, `timeline`),
`screening/tests.rs` (each sign on a made-up attempt, and a clean one),
`crates/server/tests/mcp_timeline.rs` and `mcp_integrity_flags.rs`
(through MCP).
