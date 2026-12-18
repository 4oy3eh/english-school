import { type FormEvent, useEffect, useRef, useState } from "react";
import { type DueCard, useDueCards, useReviewCard } from "../api/generated/api.ts";
import { ServerProblem } from "./ServerProblem.tsx";

/** The student picks a topic (or all of them) and reviews the due cards. */
export function StudyPage() {
  const due = useDueCards(undefined);
  const [topic, setTopic] = useState<number | "all" | null>(null);

  if (due.isPending) {
    return <p>Loading…</p>;
  }
  if (due.isError) {
    return <p role="alert">The server cannot be reached. Reload the page.</p>;
  }
  const status: number = due.data.status;
  if (due.data.status !== 200) {
    return <ServerProblem status={status} forRole="student" />;
  }
  if (topic !== null) {
    return <ReviewSession deckId={topic === "all" ? undefined : topic} />;
  }
  const decks = new Map(due.data.data.map((card) => [card.deck_id, card.deck_title]));
  return (
    <section>
      <h2>Flashcards</h2>
      {decks.size === 0 && <p>Nothing to review now. Come back later.</p>}
      {decks.size > 1 && (
        <button type="button" onClick={() => setTopic("all")}>
          All topics
        </button>
      )}
      {[...decks].map(([deckId, title]) => (
        <button key={deckId} type="button" onClick={() => setTopic(deckId)}>
          {title}
        </button>
      ))}
    </section>
  );
}

/** The due cards of one deck (or all decks), one after another. */
function ReviewSession({ deckId }: { deckId: number | undefined }) {
  const due = useDueCards(deckId === undefined ? undefined : { deck_id: deckId }, {
    // The queue is fixed while the student works through it.
    query: { staleTime: Infinity },
  });
  const [position, setPosition] = useState(0);

  if (due.isPending) {
    return <p>Loading…</p>;
  }
  if (due.isError) {
    return <p role="alert">The server cannot be reached. Reload the page.</p>;
  }
  const status: number = due.data.status;
  if (due.data.status !== 200) {
    return <ServerProblem status={status} forRole="student" />;
  }
  const card = due.data.data[position];
  if (!card) {
    const checkAgain = async () => {
      await due.refetch();
      setPosition(0);
    };
    return (
      <section>
        <p>Done for now. Cards you missed come back in a few minutes.</p>
        <button type="button" onClick={checkAgain} disabled={due.isFetching}>
          Check for more
        </button>
      </section>
    );
  }
  return <CardPrompt key={card.id} card={card} onNext={() => setPosition(position + 1)} />;
}

/** Whether `typed` starts with the first letter of `expected`, case ignored. */
function startsCorrectly(typed: string, expected: string): boolean {
  const first = typed.trimStart().charAt(0).toLocaleLowerCase();
  return first !== "" && first === expected.trimStart().charAt(0).toLocaleLowerCase();
}

/**
 * One card: the prompt and an answer field. No timer is shown; the time to
 * the first correct letter and to sending are measured silently, because
 * they feed the schedule.
 */
function CardPrompt({ card, onNext }: { card: DueCard; onNext: () => void }) {
  const [answer, setAnswer] = useState("");
  const shownAt = useRef(0);
  const firstCorrectMs = useRef<number | null>(null);
  const review = useReviewCard();
  useEffect(() => {
    shownAt.current = performance.now();
  }, []);

  const type = (value: string) => {
    setAnswer(value);
    if (firstCorrectMs.current === null && startsCorrectly(value, card.back)) {
      firstCorrectMs.current = Math.round(performance.now() - shownAt.current);
    }
  };
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const totalMs = Math.round(performance.now() - shownAt.current);
    review.mutate({
      id: card.id,
      data: { answer, response_ms: firstCorrectMs.current, total_ms: totalMs },
    });
  };

  if (review.data || review.isError) {
    return <ReviewOutcome card={card} review={review} onNext={onNext} />;
  }
  return (
    <form onSubmit={submit}>
      <p>{card.deck_title}</p>
      <h2>{card.front}</h2>
      <input
        value={answer}
        onChange={(event) => type(event.target.value)}
        autoFocus
        autoComplete="off"
        aria-label="Translation"
      />
      <button type="submit" disabled={review.isPending}>
        Check
      </button>
    </form>
  );
}

/** Right or wrong, with the expected answer, and the button to go on. */
function ReviewOutcome({
  card,
  review,
  onNext,
}: {
  card: DueCard;
  review: ReturnType<typeof useReviewCard>;
  onNext: () => void;
}) {
  const response = review.data;
  let message: string;
  if (!response) {
    message = "The server cannot be reached. The answer was not saved.";
  } else if (response.status !== 200) {
    message = "The server failed. The answer was not saved.";
  } else if (response.data.correct) {
    message = "Correct.";
  } else {
    message = `The answer is: ${card.back}`;
  }
  return (
    <section>
      <h2>{card.front}</h2>
      <p role="status">{message}</p>
      <button type="button" onClick={onNext} autoFocus>
        Next
      </button>
    </section>
  );
}
