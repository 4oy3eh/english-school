# flashcards

Flashcards scheduled by FSRS (trial step 4). A teacher makes decks, one per
topic, gives each to some students and types the cards. A student reviews
the cards that are due, of one topic or of all, by typing the answer; every
answer is an event in `answer_events`, and its grade comes from correctness
and response time (`docs/DECISIONS.md`, "Flashcard grades").

| Item | Where | What it does |
|---|---|---|
| `routes()` | `mod.rs` | The routes of both roles with their OpenAPI operations. |
| `Config` | `config.rs` | The grade factors and the desired retention; defaults from `DECISIONS.md`, each overridable by a `FLASHCARDS_*` variable. |
| `Grade`, `grade()` | `grade.rs` | The FSRS grade (Again, Hard, Good, Easy) of one answer; a pure function. |
| `is_correct()` | `grade.rs` | Compares the typed answer with the card, ignoring case and extra whitespace. |
| `Scheduler` | `schedule.rs` | FSRS-7 with default parameters (`fsrs` crate) plus the `Config`; gives the next memory state and interval. Shared through `AppState`. |
| due cards, review | `student.rs` | `GET /api/cards/due` (with each deck's title and creation time), `POST /api/cards/{id}/review`; the review writes the event and the new state in one transaction. |
| students, decks | `teacher.rs` | `GET /api/students`, `GET /api/decks` (card counts leave hidden cards out), `POST /api/decks`. |
| a deck's cards | `deck_cards.rs` | `GET`/`POST /api/decks/{id}/cards` (list oldest first; add 1 to 1000 cards at once, all or none), `PUT`/`DELETE /api/decks/{id}/cards/{card_id}` (change; remove). Only the deck's own teacher reaches them; anyone else gets `404`. |

How a review is graded:

- Response time is the time to the **first correct letter**, measured by the
  page (it knows the expected answer); the time to sending is kept too.
- The student's median is taken over their correct flashcard answers with a
  usable time (at most 60 s); with fewer than 20 of them time is ignored.
  There is one card type so far, so the median is per student, not per type.
- "Another day" means at least 12 hours since the previous review of the
  card, so the server's time zone does not matter.
- Times are computed in Postgres (`now()` of the transaction): elapsed days
  since the last review and the next due date.

How a card is removed: a card nobody answered is deleted; an answered one
gets `hidden_at` (migration `0006`), so its `answer_events` and memory
states stay. A hidden card is left out of the deck, of its card count, of
the due cards and of reviews (`404`). `docs/DECISIONS.md`, "Deck file
format".
