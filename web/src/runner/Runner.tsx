import { Trans } from "@lingui/react/macro";
import { LoaderCircle } from "lucide-react";
import { type ReactNode, useSyncExternalStore } from "react";
import type { AttemptView } from "../api/generated/api.ts";
import type { Answering } from "../exam/ExamSection.tsx";
import { useBehaviour } from "./behaviour.ts";
import { TypingDelay } from "../exam/items/useDraft.ts";
import { useFlags } from "./flags.ts";
import { useListening } from "./listening.ts";
import { PartView } from "./PartView.tsx";
import type { QuestionMarks } from "../exam/QuestionButtons.tsx";
import { ReviewScreen } from "./ReviewScreen.tsx";
import { RunnerBar } from "./RunnerBar.tsx";
import { type ServerTime, useAttemptTime, usePlace } from "./useAttempt.ts";

/** How long after the last keystroke a typed answer is saved. */
const TYPING_DELAY_MS = 1000;

/**
 * A running test: the bar with the time, one part at a time or the review,
 * answers saved as they change. When the time runs out the answers left
 * are sent (the server takes them for a few seconds more) and the attempt
 * is read again (`onEnded`), which ends the runner, or lets it go on if the
 * teacher gave time meanwhile. In a mock exam lesson the teacher may lead
 * the parts: `lead` is the part they show, the runner goes there with them
 * and takes answers only there; `notice` goes over the part.
 */
export function Runner({
  attempt,
  server,
  onEnded,
  lead = null,
  notice = null,
}: {
  attempt: AttemptView;
  server: ServerTime;
  onEnded: () => Promise<unknown>;
  lead?: number | null;
  notice?: ReactNode;
}) {
  const time = useAttemptTime(attempt, server, onEnded);
  // Every change of the answers or of their saving renders the runner again.
  useSyncExternalStore(time.saver.subscribe, time.saver.snapshot);
  const { flags, toggle } = useFlags(attempt.id);
  const place = usePlace(attempt, lead);
  const shown = attempt.sections[place.part.current]?.id;
  const outsideLead = lead !== null && (place.reviewing || shown !== lead);
  const player = useListening(attempt);
  const behaviour = useBehaviour(attempt.id, place.reviewing ? null : (shown ?? null));
  const marks: QuestionMarks = {
    answered: (itemId) => time.saver.answerOf(itemId) !== "",
    flags,
  };
  const answering: Answering = {
    valueOf: (itemId) => time.saver.answerOf(itemId),
    onAnswer: (itemId, answer) => {
      behaviour.answered(itemId);
      time.saver.set(itemId, answer);
    },
    disabled: time.ending || outsideLead,
    openTasks: true,
  };
  return (
    <TypingDelay.Provider value={TYPING_DELAY_MS}>
      <RunnerBar
        title={attempt.title}
        remainingMs={time.remaining}
        saveState={time.saver.state()}
        onReview={place.reviewing ? undefined : () => place.review(true)}
      />
      <main className="mx-auto flex max-w-6xl flex-col gap-6 px-4 py-6">
        {time.ending ? <EndingNote /> : null}
        {notice}
        {outsideLead && !time.ending ? <LeadNote /> : null}
        <PasteNote shown={behaviour.pasteRefused} />
        {place.reviewing ? (
          <ReviewScreen
            sections={attempt.sections}
            marks={marks}
            onQuestion={place.show}
            onBack={() => place.review(false)}
            onHandIn={time.handIn}
          />
        ) : (
          <PartView
            examId={attempt.exam_id}
            attemptId={attempt.id}
            place={place.part}
            answering={answering}
            marks={marks}
            onFlag={toggle}
            player={player}
            onSite={attempt.on_site}
            onRead={behaviour.read}
          />
        )}
      </main>
    </TypingDelay.Provider>
  );
}

/**
 * Why a paste did nothing: only text from the test itself may be pasted.
 * The region stays in the page so screen readers announce the note.
 */
function PasteNote({ shown }: { shown: boolean }) {
  return (
    <output aria-live="polite" className="font-medium empty:hidden">
      {shown ? <Trans>Only text from this test can be pasted.</Trans> : null}
    </output>
  );
}

/** Why the answers are locked: the teacher leads the parts and shows another. */
function LeadNote() {
  return (
    <p className="font-medium">
      <Trans>Your teacher is showing another part: answer there.</Trans>
    </p>
  );
}

/** "Saving your answers…" while the runner ends. */
function EndingNote() {
  return (
    <output className="flex items-center gap-2 font-medium">
      <LoaderCircle aria-hidden className="size-5 motion-safe:animate-spin" />
      <Trans>Saving your answers…</Trans>
    </output>
  );
}
