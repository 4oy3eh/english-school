import { Trans } from "@lingui/react/macro";
import { CircleAlert, CircleCheck, CircleX } from "lucide-react";
import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { type DueCard, useDueCards, useReviewCard } from "../api/generated/api.ts";
import { Loading, ServerProblem, Unreachable } from "./ServerProblem.tsx";

/** The page's heading above whatever step the student is on. */
function StudyLayout({ children }: { children: ReactNode }) {
  return (
    <div className="mx-auto flex max-w-lg flex-col gap-6">
      <h1 className="text-2xl font-semibold">
        <Trans>Flashcards</Trans>
      </h1>
      {children}
    </div>
  );
}

/** The student picks a topic (or all of them) and reviews the due cards. */
export function StudyPage() {
  const due = useDueCards(undefined);
  const [topic, setTopic] = useState<number | "all" | null>(null);

  if (due.isPending) {
    return <Loading />;
  }
  if (due.isError) {
    return <Unreachable />;
  }
  const status: number = due.data.status;
  if (due.data.status !== 200) {
    return <ServerProblem status={status} forRole="student" />;
  }
  if (topic !== null) {
    return (
      <StudyLayout>
        <ReviewSession deckId={topic === "all" ? undefined : topic} />
      </StudyLayout>
    );
  }
  const decks = new Map(due.data.data.map((card) => [card.deck_id, card.deck_title]));
  return (
    <StudyLayout>
      <TopicPicker decks={decks} onPick={setTopic} />
    </StudyLayout>
  );
}

/** A button per topic with due cards, and "All topics" when there are several. */
function TopicPicker({
  decks,
  onPick,
}: {
  decks: Map<number, string>;
  onPick: (topic: number | "all") => void;
}) {
  if (decks.size === 0) {
    return (
      <p>
        <Trans>Nothing to review now. Come back later.</Trans>
      </p>
    );
  }
  return (
    <div className="flex flex-col gap-2">
      {decks.size > 1 && (
        <Button type="button" size="lg" onClick={() => onPick("all")}>
          <Trans>All topics</Trans>
        </Button>
      )}
      {[...decks].map(([deckId, title]) => (
        <Button
          key={deckId}
          type="button"
          variant="outline"
          size="lg"
          onClick={() => onPick(deckId)}
        >
          {title}
        </Button>
      ))}
    </div>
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
    return <Loading />;
  }
  if (due.isError) {
    return <Unreachable />;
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
      <div className="flex flex-col items-start gap-4">
        <p>
          <Trans>Done for now. Cards you missed come back in a few minutes.</Trans>
        </p>
        <Button type="button" variant="outline" onClick={checkAgain} disabled={due.isFetching}>
          <Trans>Check for more</Trans>
        </Button>
      </div>
    );
  }
  return <CardPrompt key={card.id} card={card} onNext={() => setPosition(position + 1)} />;
}

/** Whether `typed` starts with the first letter of `expected`, case ignored. */
function startsCorrectly(typed: string, expected: string): boolean {
  const first = typed.trimStart().charAt(0).toLocaleLowerCase();
  return first !== "" && first === expected.trimStart().charAt(0).toLocaleLowerCase();
}

/** The card's topic and word, the same before and after the answer. */
function CardFront({ card }: { card: DueCard }) {
  return (
    <div className="flex flex-col gap-1">
      <p className="text-muted-foreground">{card.deck_title}</p>
      <h2 className="text-2xl font-semibold">{card.front}</h2>
    </div>
  );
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
    <form onSubmit={submit} className="flex flex-col gap-4">
      <CardFront card={card} />
      <div className="flex flex-col gap-2">
        <Label htmlFor="card-answer">
          <Trans>Translation</Trans>
        </Label>
        <Input
          id="card-answer"
          value={answer}
          onChange={(event) => type(event.target.value)}
          // oxlint-disable-next-line jsx-a11y/no-autofocus -- the card's only field: the student types at once, and the time to the first letter is measured
          autoFocus
          autoComplete="off"
        />
      </div>
      <Button type="submit" size="lg" disabled={review.isPending}>
        <Trans>Check</Trans>
      </Button>
    </form>
  );
}

/**
 * The words of the outcome, with an icon: saved or not, right or wrong.
 * Spans, because it sits in an `<output>` (phrasing content only).
 */
function OutcomeMessage({
  card,
  review,
}: {
  card: DueCard;
  review: ReturnType<typeof useReviewCard>;
}) {
  const response = review.data;
  const { back } = card;
  if (!response || response.status !== 200) {
    return (
      <span className="flex items-center gap-2">
        <CircleAlert aria-hidden className="shrink-0 text-destructive" />
        {response ? (
          <Trans>The server failed. The answer was not saved.</Trans>
        ) : (
          <Trans>The server cannot be reached. The answer was not saved.</Trans>
        )}
      </span>
    );
  }
  return response.data.correct ? (
    <span className="flex items-center gap-2 font-medium">
      <CircleCheck aria-hidden className="shrink-0 text-success" />
      <Trans>Correct.</Trans>
    </span>
  ) : (
    <span className="flex items-center gap-2">
      <CircleX aria-hidden className="shrink-0 text-destructive" />
      <span>
        <Trans>
          The answer is: <strong className="font-semibold">{back}</strong>
        </Trans>
      </span>
    </span>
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
  return (
    <section className="flex flex-col gap-4">
      <CardFront card={card} />
      <output className="block">
        <OutcomeMessage card={card} review={review} />
      </output>
      <Button
        type="button"
        size="lg"
        onClick={onNext}
        // oxlint-disable-next-line jsx-a11y/no-autofocus -- keyboard flow: Enter checks, Enter again goes to the next card
        autoFocus
      >
        <Trans>Next</Trans>
      </Button>
    </section>
  );
}
