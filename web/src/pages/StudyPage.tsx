import { useLingui } from "@lingui/react";
import { Plural, Trans } from "@lingui/react/macro";
import { ArrowLeft, ChevronRight, CircleAlert, CircleCheck, CircleX } from "lucide-react";
import { type FormEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Progress } from "@/components/ui/progress";
import { cn } from "cn";
import { type DueCard, useDueCards, useReviewCard } from "../api/generated/api.ts";
import { shortDate } from "../i18n/dates.ts";
import { EmptyState } from "@/components/states/EmptyState";
import { Loading } from "@/components/states/Loading";
import { ServerProblem, Unreachable } from "@/components/states/Problem";

/**
 * A topic the student can pick: its title, when the teacher gave it (RFC
 * 3339) and how many cards are due in it.
 */
type Topic = { title: string; given: string; due: number };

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

/** The due cards grouped by deck, in the order the server sent them. */
function topicsOf(cards: DueCard[]): Map<number, Topic> {
  const topics = new Map<number, Topic>();
  for (const card of cards) {
    const topic = topics.get(card.deck_id);
    topics.set(card.deck_id, {
      title: card.deck_title,
      given: card.deck_created_at,
      due: (topic?.due ?? 0) + 1,
    });
  }
  return topics;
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
        <ReviewSession deckId={topic === "all" ? undefined : topic} onExit={() => setTopic(null)} />
      </StudyLayout>
    );
  }
  return (
    <StudyLayout>
      <TopicPicker
        topics={topicsOf(due.data.data)}
        total={due.data.data.length}
        onPick={setTopic}
      />
    </StudyLayout>
  );
}

/** When the teacher gave the topic, under its name: "Given 12 Dec". */
function GivenOn({ iso }: { iso: string }) {
  const { i18n } = useLingui();
  const date = shortDate(new Date(iso), i18n.locale);
  return (
    <span className="block text-sm font-normal text-muted-foreground">
      <Trans>
        Given <time dateTime={iso}>{date}</time>
      </Trans>
    </span>
  );
}

/**
 * One topic as a full-width row: its name (and when it was given) on the
 * left, the due cards on the right.
 */
function TopicButton({
  title,
  given,
  due,
  primary,
  onClick,
}: {
  title: ReactNode;
  given?: string;
  due: number;
  primary?: boolean;
  onClick: () => void;
}) {
  return (
    <Button
      type="button"
      variant={primary ? "default" : "outline"}
      size="lg"
      onClick={onClick}
      className="h-auto min-h-12 w-full justify-between gap-4 py-2 text-left whitespace-normal"
    >
      <span>
        {title}
        {given !== undefined && <GivenOn iso={given} />}
      </span>
      <span
        className={cn(
          "flex shrink-0 items-center gap-1 font-normal",
          !primary && "text-muted-foreground",
        )}
      >
        <Plural value={due} one="# card" other="# cards" />
        <ChevronRight aria-hidden />
      </span>
    </Button>
  );
}

/** A row per topic with due cards, and "All topics" first when there are several. */
function TopicPicker({
  topics,
  total,
  onPick,
}: {
  topics: Map<number, Topic>;
  total: number;
  onPick: (topic: number | "all") => void;
}) {
  if (topics.size === 0) {
    return (
      <EmptyState
        icon={CircleCheck}
        title={<Trans>Nothing to review now.</Trans>}
        next={<Trans>Come back later.</Trans>}
      />
    );
  }
  return (
    <div className="flex flex-col gap-4">
      <p>
        <Trans>Choose a topic.</Trans>
      </p>
      <div className="flex flex-col gap-2">
        {topics.size > 1 && (
          <TopicButton
            title={<Trans>All topics</Trans>}
            due={total}
            primary
            onClick={() => onPick("all")}
          />
        )}
        {[...topics].map(([deckId, { title, given, due }]) => (
          <TopicButton
            key={deckId}
            title={title}
            given={given}
            due={due}
            onClick={() => onPick(deckId)}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * Above the card: its topic on the left, how far the student is ("Card 2
 * of 6") on the right, and a bar under both. No timer, no score.
 */
function SessionProgress({
  topic,
  position,
  total,
}: {
  topic: string;
  position: number;
  total: number;
}) {
  const current = position + 1;
  const counterId = useId();
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-baseline justify-between gap-4">
        <p className="font-medium break-words">{topic}</p>
        <span id={counterId} className="shrink-0 text-sm text-muted-foreground">
          <Trans>
            Card {current} of {total}
          </Trans>
        </span>
      </div>
      {/* The topic stays outside the bar: a progressbar's content is not read out. */}
      <Progress value={current} max={total} aria-labelledby={counterId} />
    </div>
  );
}

/** The way back to the topic list, under whatever the session shows. */
function BackToTopics({ onExit }: { onExit: () => void }) {
  return (
    <Button type="button" variant="ghost" size="lg" onClick={onExit} className="-ml-2.5 self-start">
      <ArrowLeft aria-hidden />
      <Trans>Back to topics</Trans>
    </Button>
  );
}

/** The end of the queue: say so, offer to look again, or go back to the topics. */
function SessionDone({
  checking,
  onCheckAgain,
  onExit,
}: {
  checking: boolean;
  onCheckAgain: () => void;
  onExit: () => void;
}) {
  return (
    <div className="flex flex-col gap-4">
      <p className="flex items-start gap-2">
        <CircleCheck aria-hidden className="mt-0.5 shrink-0 text-success" />
        <Trans>Done for now. Cards you missed come back in a few minutes.</Trans>
      </p>
      <div className="flex flex-wrap gap-2">
        <Button
          type="button"
          variant="outline"
          size="lg"
          onClick={onCheckAgain}
          disabled={checking}
        >
          <Trans>Check for more</Trans>
        </Button>
        <BackToTopics onExit={onExit} />
      </div>
    </div>
  );
}

/** The due cards of one deck (or all decks), one after another. */
function ReviewSession({ deckId, onExit }: { deckId: number | undefined; onExit: () => void }) {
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
    return <SessionDone checking={due.isFetching} onCheckAgain={checkAgain} onExit={onExit} />;
  }
  return (
    <div className="flex flex-col gap-6">
      <SessionProgress topic={card.deck_title} position={position} total={due.data.data.length} />
      <CardPrompt key={card.id} card={card} onNext={() => setPosition(position + 1)} />
      <BackToTopics onExit={onExit} />
    </div>
  );
}

/** Whether `typed` starts with the first letter of `expected`, case ignored. */
function startsCorrectly(typed: string, expected: string): boolean {
  const first = typed.trimStart().charAt(0).toLocaleLowerCase();
  return first !== "" && first === expected.trimStart().charAt(0).toLocaleLowerCase();
}

/**
 * The flashcard: the word, the same before and after the answer; after it,
 * the outcome shows on the card's lower part. The topic is above the card.
 */
function FlashCard({
  card,
  wordId,
  outcome,
}: {
  card: DueCard;
  wordId?: string;
  outcome?: ReactNode;
}) {
  return (
    <Card className="gap-6 py-6">
      <CardContent className="px-6">
        <h2 id={wordId} className="text-2xl font-semibold break-words">
          {card.front}
        </h2>
      </CardContent>
      {outcome}
    </Card>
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
  const wordId = useId();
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
    return <ReviewOutcome card={card} answer={answer} review={review} onNext={onNext} />;
  }
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <FlashCard card={card} wordId={wordId} />
      <div className="flex flex-col gap-2">
        <Label htmlFor="card-answer">
          <Trans>Translation</Trans>
        </Label>
        <Input
          id="card-answer"
          value={answer}
          onChange={(event) => type(event.target.value)}
          aria-describedby={wordId}
          className="h-12 text-xl md:text-xl"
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

/** The answer the student should remember, set large on its own line. */
function ExpectedAnswer({ children }: { children: string }) {
  return <strong className="block text-2xl font-semibold break-words">{children}</strong>;
}

/**
 * The words of the outcome, with an icon: saved or not, right or wrong; a
 * wrong answer shows the right one large and what the student wrote.
 * Spans, because it sits in an `<output>` (phrasing content only).
 */
function OutcomeMessage({
  card,
  answer,
  review,
}: {
  card: DueCard;
  answer: string;
  review: ReturnType<typeof useReviewCard>;
}) {
  const response = review.data;
  if (!response || response.status !== 200) {
    return (
      <span className="flex items-start gap-2">
        <CircleAlert aria-hidden className="mt-0.5 shrink-0 text-destructive" />
        {response ? (
          <Trans>The server failed. The answer was not saved.</Trans>
        ) : (
          <Trans>The server cannot be reached. The answer was not saved.</Trans>
        )}
      </span>
    );
  }
  const typed = answer.trim();
  return response.data.correct ? (
    <span className="flex items-start gap-2">
      <CircleCheck aria-hidden className="mt-0.5 shrink-0 text-success" />
      <span className="flex flex-col gap-1">
        <span className="font-medium">
          <Trans>Correct.</Trans>
        </span>
        <ExpectedAnswer>{card.back}</ExpectedAnswer>
      </span>
    </span>
  ) : (
    <span className="flex items-start gap-2">
      <CircleX aria-hidden className="mt-0.5 shrink-0 text-destructive" />
      <span className="flex flex-col gap-1">
        <span className="font-medium">
          <Trans>Not quite. The answer is:</Trans>
        </span>
        <ExpectedAnswer>{card.back}</ExpectedAnswer>
        {typed !== "" && (
          <span className="text-muted-foreground">
            <Trans>You wrote: {typed}</Trans>
          </span>
        )}
      </span>
    </span>
  );
}

/** Right or wrong on the card, with the expected answer, and the button to go on. */
function ReviewOutcome({
  card,
  answer,
  review,
  onNext,
}: {
  card: DueCard;
  answer: string;
  review: ReturnType<typeof useReviewCard>;
  onNext: () => void;
}) {
  const correct = review.data?.status === 200 && review.data.data.correct;
  const outcome = (
    <CardFooter
      className={cn(
        "px-6 py-4 motion-safe:animate-in motion-safe:fade-in",
        correct ? "bg-success/10" : "bg-destructive/10",
      )}
    >
      <output className="block">
        <OutcomeMessage card={card} answer={answer} review={review} />
      </output>
    </CardFooter>
  );
  return (
    <section className="flex flex-col gap-4">
      <FlashCard card={card} outcome={outcome} />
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
