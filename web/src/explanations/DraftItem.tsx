import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useMutation } from "@tanstack/react-query";
import {
  Bot,
  CircleCheck,
  CircleX,
  Clock,
  ThumbsDown,
  ThumbsUp,
  TriangleAlert,
} from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import {
  type Draft,
  type FeedbackLanguage,
  type ExplanationMark,
  type Texts,
  reviewDraft,
} from "../api/generated/api.ts";
import { ExamSection } from "../exam/ExamSection.tsx";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { LANGUAGE_NAMES } from "../i18n/i18n.ts";
import { MarkForm } from "./MarkForm.tsx";
import { languagesOf, useExplanationNames } from "./names.ts";

/**
 * One draft of an explanation: its question as the student sees it with
 * the key, where the AI's job stands, its texts in the three languages and
 * the teacher's mark. `onMarked` gets the draft with its new mark.
 */
export function DraftItem({ draft, onMarked }: { draft: Draft; onMarked: (draft: Draft) => void }) {
  const headingId = useId();
  const names = useExplanationNames();
  const { section } = draft;
  return (
    <article aria-labelledby={headingId} className="flex flex-col gap-3">
      <div className="flex flex-col gap-1">
        <h3 id={headingId} className="font-semibold">
          <Trans>
            {draft.exam_title}, {section.title}, question {draft.number}
          </Trans>
        </h3>
        <p className="text-muted-foreground">
          {LEVEL_NAMES[draft.level]} · <Trans>asked for: {names.length[draft.length]}</Trans>
        </p>
      </div>
      {/* The student's theme inside the teacher's page (docs/DESIGN.md). */}
      <div data-theme="student" className="rounded-xl border bg-background p-4">
        <ExamSection examId={draft.exam_id} section={section} showAnswers start={draft.number} />
      </div>
      <DraftBody draft={draft} onMarked={onMarked} />
    </article>
  );
}

/** What the draft shows under its question: the AI's state, or its texts and the mark. */
function DraftBody({ draft, onMarked }: { draft: Draft; onMarked: (draft: Draft) => void }) {
  const error = draft.error ?? "";
  switch (draft.ai) {
    case "off":
    case "queued":
      return (
        <StateLine icon={<Clock aria-hidden className="size-4 shrink-0 text-muted-foreground" />}>
          <Trans>Waiting for the AI to write it.</Trans>
        </StateLine>
      );
    case "working":
      return (
        <StateLine icon={<Clock aria-hidden className="size-4 shrink-0 text-muted-foreground" />}>
          <Trans>The AI is writing it.</Trans>
        </StateLine>
      );
    case "failed":
      return (
        <StateLine icon={<TriangleAlert aria-hidden className="size-4 shrink-0 text-warning" />}>
          <Trans>
            The AI could not write it: {error} Asking for new drafts may pick this question again.
          </Trans>
        </StateLine>
      );
    case "done":
      return draft.texts ? <Written draft={draft} texts={draft.texts} onMarked={onMarked} /> : null;
  }
}

/** A written draft: who wrote it and how long it is, its texts, and the mark. */
function Written({
  draft,
  texts,
  onMarked,
}: {
  draft: Draft;
  texts: Texts;
  onMarked: (draft: Draft) => void;
}) {
  const model = draft.model_id ?? "";
  const words = draft.words ?? 0;
  return (
    <div className="flex flex-col gap-3">
      <StateLine icon={<Bot aria-hidden className="size-4 shrink-0 text-muted-foreground" />}>
        <Trans>Written by AI ({model}):</Trans>{" "}
        <Plural value={words} one="# word" other="# words" />
      </StateLine>
      <TextList texts={texts} first={draft.language} />
      <Marking draft={draft} texts={texts} onMarked={onMarked} />
    </div>
  );
}

/** The texts in the three languages, the one the teacher judges in first. */
function TextList({ texts, first }: { texts: Texts; first: FeedbackLanguage }) {
  return (
    <dl className="flex flex-col gap-2 rounded-md bg-muted p-3">
      {languagesOf(first).map((language) => (
        <div key={language} className="flex flex-col">
          <dt className="text-muted-foreground">{LANGUAGE_NAMES[language]}</dt>
          <dd lang={language} className="whitespace-pre-line">
            {texts[language]}
          </dd>
        </div>
      ))}
    </dl>
  );
}

/** The teacher's mark: the buttons, the form of an unsatisfied mark, or the mark given. */
function Marking({
  draft,
  texts,
  onMarked,
}: {
  draft: Draft;
  texts: Texts;
  onMarked: (draft: Draft) => void;
}) {
  const [formOpen, setFormOpen] = useState(false);
  const [changing, setChanging] = useState(false);
  const send = useMark(draft.job_id, (marked) => {
    setFormOpen(false);
    setChanging(false);
    onMarked(marked);
  });
  if (draft.review && !changing) {
    return <MarkGiven draft={draft} onChange={() => setChanging(true)} />;
  }
  return (
    <div className="flex flex-col gap-3">
      {formOpen ? (
        <MarkForm
          texts={texts}
          onSend={send.mark}
          onCancel={() => setFormOpen(false)}
          first={draft.language}
        />
      ) : (
        <div className="flex flex-wrap gap-2">
          <Button type="button" onClick={() => send.mark({ satisfied: true })}>
            <ThumbsUp aria-hidden />
            <Trans>Satisfied: approve it</Trans>
          </Button>
          <Button type="button" variant="outline" onClick={() => setFormOpen(true)}>
            <ThumbsDown aria-hidden />
            <Trans>Not satisfied</Trans>
          </Button>
        </div>
      )}
      {send.problem}
    </div>
  );
}

/** The mark given, as an icon and a sentence, with "Change the mark". */
function MarkGiven({ draft, onChange }: { draft: Draft; onChange: () => void }) {
  const names = useExplanationNames();
  const review = draft.review;
  if (!review) {
    return null;
  }
  const reason = review.reason ? names.reason[review.reason] : "";
  const change = (
    <Button type="button" variant="outline" className="self-start" onClick={onChange}>
      <Trans>Change the mark</Trans>
    </Button>
  );
  if (review.satisfied) {
    return (
      <StateLine
        icon={<CircleCheck aria-hidden className="size-4 shrink-0 text-success" />}
        action={change}
      >
        <Trans>Satisfied: the text is approved.</Trans>
      </StateLine>
    );
  }
  return (
    <StateLine
      icon={<CircleX aria-hidden className="size-4 shrink-0 text-muted-foreground" />}
      action={change}
    >
      {review.approved ? (
        <Trans>Not satisfied ({reason}): your correction is approved.</Trans>
      ) : (
        <Trans>Not satisfied ({reason}): it is not used.</Trans>
      )}
    </StateLine>
  );
}

/** An icon and a sentence, then what the teacher can do. */
function StateLine({
  icon,
  children,
  action,
}: {
  icon: ReactNode;
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-start gap-2">
      <p className="flex items-center gap-2">
        {icon}
        <span>{children}</span>
      </p>
      {action}
    </div>
  );
}

/** Sends a mark of draft `job`; `onDone` gets the marked draft. */
function useMark(
  job: number,
  onDone: (draft: Draft) => void,
): { mark: (request: ExplanationMark) => void; problem: ReactNode } {
  const { t } = useLingui();
  const send = useMutation({
    mutationFn: (request: ExplanationMark) => reviewDraft(job, request),
    onSuccess: (response) => {
      if (response.status === 200) {
        onDone(response.data);
      }
    },
  });
  const status = send.data?.status;
  const failed = send.isError || (status !== undefined && status !== 200);
  return {
    // One mark at a time; the buttons stay enabled, so focus stays on them.
    mark: (request) => {
      if (!send.isPending) {
        send.mutate(request);
      }
    },
    problem: failed ? <Problem>{t`The mark was not saved. Reload the page.`}</Problem> : null,
  };
}
