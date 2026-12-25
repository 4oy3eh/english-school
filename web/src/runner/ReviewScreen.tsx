import { Plural, Trans } from "@lingui/react/macro";
import { ArrowLeft, Send } from "lucide-react";
import { useId, useState } from "react";
import { Problem } from "@/components/states/Problem";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import type { StudentSection } from "../api/generated/api.ts";
import { PAPER_NAMES } from "../exam/papers.ts";
import { MarksLegend, type QuestionMarks, QuestionButtons } from "../exam/QuestionButtons.tsx";

/** How handing in ended: done, or why not. */
export type HandInOutcome = "done" | "unsaved" | "unreachable";

/**
 * The review before handing in: how many questions have no answer and how
 * many are flagged, every part's questions (a tap opens the question), and
 * "Hand in the test", which asks first.
 */
export function ReviewScreen({
  sections,
  marks,
  onQuestion,
  onBack,
  onHandIn,
}: {
  sections: StudentSection[];
  marks: QuestionMarks;
  onQuestion: (part: number, itemId: number) => void;
  onBack: () => void;
  onHandIn: () => Promise<HandInOutcome>;
}) {
  const items = sections.flatMap((section) => section.items);
  const unanswered = items.filter((item) => !marks.answered(item.id)).length;
  const flagged = items.filter((item) => marks.flags.has(item.id)).length;
  return (
    <section aria-labelledby="review-heading" className="flex max-w-3xl flex-col gap-6">
      <div className="flex flex-col gap-2">
        <h2 id="review-heading" className="text-xl font-semibold">
          <Trans>Review your answers</Trans>
        </h2>
        <p>
          <Plural
            value={unanswered}
            _0="Every question has an answer."
            one="# question has no answer."
            other="# questions have no answer."
          />{" "}
          <Plural
            value={flagged}
            _0=""
            one="# question is flagged to review."
            other="# questions are flagged to review."
          />
        </p>
        <MarksLegend />
      </div>
      {sections.map((section, part) => (
        <ReviewPart
          key={section.id}
          section={section}
          marks={marks}
          onPick={(itemId) => onQuestion(part, itemId)}
        />
      ))}
      <div className="flex flex-wrap gap-2">
        <Button variant="outline" onClick={onBack}>
          <ArrowLeft aria-hidden />
          <Trans>Back to the test</Trans>
        </Button>
        <HandInButton unanswered={unanswered} onHandIn={onHandIn} />
      </div>
    </section>
  );
}

/** One part in the review: its paper and title, then its question buttons. */
function ReviewPart({
  section,
  marks,
  onPick,
}: {
  section: StudentSection;
  marks: QuestionMarks;
  onPick: (itemId: number) => void;
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2">
      <h3 id={id} className="font-medium">
        {PAPER_NAMES[section.paper]} · {section.title}
      </h3>
      <QuestionButtons section={section} marks={marks} onPick={onPick} labelledBy={id} />
    </div>
  );
}

/** "Hand in the test" and the question before it; a refusal shows inside. */
function HandInButton({
  unanswered,
  onHandIn,
}: {
  unanswered: number;
  onHandIn: () => Promise<HandInOutcome>;
}) {
  const [open, setOpen] = useState(false);
  const [sending, setSending] = useState(false);
  const [outcome, setOutcome] = useState<HandInOutcome | null>(null);
  const handIn = async () => {
    setSending(true);
    const result = await onHandIn();
    setSending(false);
    setOutcome(result);
  };
  return (
    <AlertDialog open={open} onOpenChange={(next) => (setOutcome(null), setOpen(next))}>
      <Button onClick={() => setOpen(true)}>
        <Send aria-hidden />
        <Trans>Hand in the test</Trans>
      </Button>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            <Trans>Hand in the test?</Trans>
          </AlertDialogTitle>
          <AlertDialogDescription>
            <Trans>After this you cannot change your answers.</Trans>{" "}
            <Plural
              value={unanswered}
              _0=""
              one="# question has no answer."
              other="# questions have no answer."
            />
          </AlertDialogDescription>
        </AlertDialogHeader>
        <HandInProblem outcome={outcome} />
        <AlertDialogFooter>
          <AlertDialogCancel>
            <Trans>Back to my answers</Trans>
          </AlertDialogCancel>
          <AlertDialogAction disabled={sending} onClick={() => void handIn()}>
            <Trans>Hand in</Trans>
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/** Why the test was not handed in, and what to do. */
function HandInProblem({ outcome }: { outcome: HandInOutcome | null }) {
  if (outcome === "unsaved") {
    return (
      <Problem>
        <Trans>Some answers are not saved yet. Check the connection and try again.</Trans>
      </Problem>
    );
  }
  if (outcome === "unreachable") {
    return (
      <Problem>
        <Trans>The server cannot be reached. Try again.</Trans>
      </Problem>
    );
  }
  return null;
}
