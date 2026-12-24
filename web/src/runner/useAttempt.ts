/**
 * The state of a running test: its clock and saver, the end when the time
 * runs out, handing in, and the part on screen.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { type AttemptView, showSection, submitAttempt } from "../api/generated/api.ts";
import { type Clock, clockOf, useRemaining } from "./clock.ts";
import type { HandInOutcome } from "./ReviewScreen.tsx";
import { AnswerSaver } from "./saver.ts";

/** The attempt's time as the server last gave it, and when the page read it. */
export interface ServerTime {
  /** Milliseconds left in that answer. */
  remainingMs: number;
  /** When the page read it: a new read resets the clock. */
  syncedAt: number;
}

/**
 * The clock, reset by each new read of the attempt and by every answer
 * of the server to a save; `ending` while the runner sends what is left.
 */
function useClock(server: ServerTime) {
  const [clock, setClock] = useState<Clock>(() => clockOf(server.remainingMs));
  const [ending, setEnding] = useState(false);
  const [syncedAt, setSyncedAt] = useState(server.syncedAt);
  if (syncedAt !== server.syncedAt) {
    // A new read of the attempt (the time went on, or was given): its clock.
    setSyncedAt(server.syncedAt);
    setClock(clockOf(server.remainingMs));
    setEnding(false);
  }
  return { clock, setClock, ending, setEnding };
}

/**
 * The attempt's time and answers: the saver, the time left, the end when
 * it runs out or the server says it stopped, and handing in. `onEnded`
 * reads the attempt again; when it still runs (the teacher gave time) the
 * runner goes on.
 */
export function useAttemptTime(
  attempt: AttemptView,
  server: ServerTime,
  onEnded: () => Promise<unknown>,
) {
  const { clock, setClock, ending, setEnding } = useClock(server);
  const [saver] = useState(() => new AnswerSaver(attempt.id, attempt.answers));
  const endingNow = useRef(false);
  const end = useCallback(async () => {
    if (endingNow.current) {
      return;
    }
    endingNow.current = true;
    setEnding(true);
    await saver.flush();
    await onEnded();
    endingNow.current = false;
  }, [saver, onEnded, setEnding]);
  useEffect(() => {
    saver.listen({
      onTime: (time) =>
        time.state === "running" ? setClock(clockOf(time.remaining_ms)) : void end(),
      onStopped: () => void end(),
    });
  }, [saver, end, setClock]);
  const remaining = useRemaining(clock);
  useEffect(() => {
    if (remaining <= 0) {
      void end();
    }
  }, [remaining, end]);
  const handIn = () => handInAttempt(attempt.id, saver, setEnding, onEnded);
  return { saver, remaining, ending, handIn };
}

/** Hands in: every answer saved first, then the submit, then the attempt read again. */
async function handInAttempt(
  attemptId: number,
  saver: AnswerSaver,
  setEnding: (ending: boolean) => void,
  onEnded: () => Promise<unknown>,
): Promise<HandInOutcome> {
  setEnding(true);
  if ((await saver.flush()) !== "saved") {
    setEnding(false);
    return "unsaved";
  }
  try {
    const response = await submitAttempt(attemptId);
    // `409`: the time stopped meanwhile; the attempt read again shows how.
    const status: number = response.status;
    if (status !== 200 && status !== 409) {
      console.error("Handing in attempt", attemptId, "answered", status);
      setEnding(false);
      return "unreachable";
    }
  } catch (error) {
    console.warn("Could not hand in attempt", attemptId, error);
    setEnding(false);
    return "unreachable";
  }
  saver.stop();
  await onEnded();
  return "done";
}

/**
 * The parts grouped by paper, each paper where its first part is and the
 * parts of a paper in their order: an exam may list a paper's sections
 * between another's, but a test sits one paper after the other.
 */
export function inPaperOrder<T extends { paper: string }>(sections: T[]): T[] {
  const papers = [...new Set(sections.map((section) => section.paper))];
  return papers.flatMap((paper) => sections.filter((section) => section.paper === paper));
}

/** Index of the part a reload resumes at, else the first. */
function startPart(attempt: AttemptView): number {
  return Math.max(
    0,
    attempt.sections.findIndex((section) => section.id === attempt.section_id),
  );
}

/**
 * The part shown, the review, and the question to scroll to; the server
 * hears of each part shown (where a reload resumes, and when the part was
 * first seen). When the teacher leads the parts, a new `lead` (the part
 * they show) shows that part.
 */
export function usePlace(attempt: AttemptView, lead: number | null = null) {
  const { id, sections } = attempt;
  const [current, setCurrent] = useState(() => {
    const led = sections.findIndex((section) => section.id === lead);
    return led >= 0 ? led : startPart(attempt);
  });
  const [reviewing, setReviewing] = useState(false);
  const [target, setTarget] = useState<number | null>(null);
  const [followed, setFollowed] = useState(lead);
  if (followed !== lead) {
    // The teacher moved on (or took the lead): their part, as they show it.
    setFollowed(lead);
    const led = sections.findIndex((section) => section.id === lead);
    if (led >= 0) {
      setCurrent(led);
      setReviewing(false);
      setTarget(null);
    }
  }
  const sectionId = sections[current]?.id;
  useEffect(() => {
    if (sectionId !== undefined) {
      showSection(id, { section_id: sectionId }).catch((error: unknown) =>
        console.warn("Could not report the part shown", sectionId, error),
      );
    }
  }, [id, sectionId]);
  useEffect(() => {
    const question = target === null ? null : document.getElementById(`question-${target}`);
    if (question === null) {
      window.scrollTo({ top: 0 });
    } else {
      question.scrollIntoView({ block: "start" });
      question.focus({ preventScroll: true });
    }
  }, [current, reviewing, target]);
  const show = (index: number, itemId: number | null = null) => {
    setCurrent(index);
    setReviewing(false);
    setTarget(itemId);
  };
  const review = (open: boolean) => (setReviewing(open), setTarget(null));
  return {
    reviewing,
    review,
    show,
    part: {
      sections,
      current,
      onPart: (index: number) => show(index),
      onQuestion: (itemId: number) => show(current, itemId),
      onReview: () => review(true),
    },
  };
}
