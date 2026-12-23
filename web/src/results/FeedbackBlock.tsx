import { Trans, useLingui } from "@lingui/react/macro";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Bot, CircleCheck, Clock, TriangleAlert } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import {
  type Feedback,
  type FeedbackWork,
  type SkillFeedback,
  approveFeedback,
  askFeedback,
  getGetWorkQueryKey,
} from "../api/generated/api.ts";
import { SkillName } from "../exam/ExamSection.tsx";

/** Most characters of what went well or not in one skill, and of the summary (the server's limits). */
const TEXT_LIMIT = 1000;

/** Which test and student the feedback is on. */
interface FeedbackOf {
  /** Test id. */
  testId: number;
  /** The student's id. */
  studentId: number;
}

/**
 * The feedback by skill on a marked work: where the AI's writing stands,
 * and its text for the teacher to check, edit and approve. Only approved
 * feedback that still holds for the marks goes into the printed report.
 */
export function FeedbackBlock({ feedback, of }: { feedback: FeedbackWork; of: FeedbackOf }) {
  const send = useFeedbackChange(of);
  const text = feedback.approved ?? feedback.draft ?? null;
  const editable = feedback.ai === "done" && !feedback.stale && text !== null;
  return (
    <section aria-labelledby="feedback-heading" className="flex max-w-3xl flex-col gap-3">
      <h2 id="feedback-heading" className="text-xl font-semibold">
        <Trans>Feedback by skill</Trans>
      </h2>
      <FeedbackState feedback={feedback} onAsk={() => send.change({ kind: "ask" })} />
      {editable ? (
        <FeedbackForm
          // A new text from the server starts the form again.
          key={JSON.stringify(text)}
          text={text}
          onApprove={(next) => send.change({ kind: "approve", feedback: next })}
        />
      ) : null}
      {send.problem}
    </section>
  );
}

/** Where the feedback stands, as an icon and a sentence, with "Ask the AI" when it may. */
function FeedbackState({ feedback, onAsk }: { feedback: FeedbackWork; onAsk: () => void }) {
  const model = feedback.model_id ?? "";
  const error = feedback.error ?? "";
  const ask = (words: ReactNode) => (
    <Button type="button" variant="outline" className="self-start" onClick={onAsk}>
      {words}
    </Button>
  );
  switch (feedback.ai) {
    case "off":
      return feedback.complete ? (
        <StateLine
          icon={<Bot aria-hidden className="size-4 shrink-0 text-muted-foreground" />}
          action={ask(<Trans>Ask the AI to write it</Trans>)}
        >
          <Trans>No feedback yet.</Trans>
        </StateLine>
      ) : (
        <StateLine icon={<Clock aria-hidden className="size-4 shrink-0 text-muted-foreground" />}>
          <Trans>The AI writes the feedback once every task is marked.</Trans>
        </StateLine>
      );
    case "queued":
    case "working":
      return (
        <StateLine icon={<Clock aria-hidden className="size-4 shrink-0 text-muted-foreground" />}>
          {feedback.ai === "queued" ? (
            <Trans>Waiting for the AI to write the feedback.</Trans>
          ) : (
            <Trans>The AI is writing the feedback.</Trans>
          )}
        </StateLine>
      );
    case "failed":
      return (
        <StateLine
          icon={<TriangleAlert aria-hidden className="size-4 shrink-0 text-warning" />}
          action={ask(<Trans>Ask the AI again</Trans>)}
        >
          <Trans>The AI could not write the feedback: {error}</Trans>
        </StateLine>
      );
    case "done":
      return <DoneState feedback={feedback} model={model} ask={ask} />;
  }
}

/** The state of a written feedback: approved, stale, or waiting for the teacher's check. */
function DoneState({
  feedback,
  model,
  ask,
}: {
  feedback: FeedbackWork;
  model: string;
  ask: (words: ReactNode) => ReactNode;
}) {
  // An approved text holds while its own job's marks are the work's, even
  // when a later job's no longer are.
  if (feedback.approved) {
    return (
      <StateLine icon={<CircleCheck aria-hidden className="size-4 shrink-0 text-success" />}>
        <Trans>Approved: the report prints it. Written by AI ({model}).</Trans>
      </StateLine>
    );
  }
  if (feedback.stale) {
    return (
      <StateLine
        icon={<TriangleAlert aria-hidden className="size-4 shrink-0 text-warning" />}
        action={ask(<Trans>Ask the AI again</Trans>)}
      >
        <Trans>
          The marks changed after the AI wrote the feedback, so it may say what no longer holds. The
          report leaves it out.
        </Trans>
      </StateLine>
    );
  }
  return (
    <StateLine icon={<Bot aria-hidden className="size-4 shrink-0 text-muted-foreground" />}>
      <Trans>
        Written by AI ({model}). Check it, change what is wrong and approve it: the report prints
        only approved feedback.
      </Trans>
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

/** The feedback's text in fields the teacher edits, with "Approve for the report". */
function FeedbackForm({
  text,
  onApprove,
}: {
  text: Feedback;
  onApprove: (feedback: Feedback) => void;
}) {
  const [skills, setSkills] = useState(text.skills);
  const [summary, setSummary] = useState(text.summary);
  const summaryId = useId();
  const change = (index: number, next: SkillFeedback) =>
    setSkills(skills.map((each, at) => (at === index ? next : each)));
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        onApprove({ skills, summary });
      }}
    >
      {skills.map((skill, index) => (
        <SkillFields key={skill.skill} skill={skill} onChange={(next) => change(index, next)} />
      ))}
      <div className="flex flex-col gap-1">
        <Label htmlFor={summaryId}>
          <Trans>Summary</Trans>
        </Label>
        <Textarea
          id={summaryId}
          value={summary}
          required
          maxLength={TEXT_LIMIT}
          onChange={(event) => setSummary(event.target.value)}
        />
      </div>
      <Button type="submit" className="self-start">
        <Trans>Approve for the report</Trans>
      </Button>
    </form>
  );
}

/** One skill's two fields: what went well and what to work on. */
function SkillFields({
  skill,
  onChange,
}: {
  skill: SkillFeedback;
  onChange: (next: SkillFeedback) => void;
}) {
  const strengthsId = useId();
  const weaknessesId = useId();
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-2 font-semibold">
        <SkillName skill={skill.skill} />
      </legend>
      <div className="flex flex-col gap-1">
        <Label htmlFor={strengthsId}>
          <Trans>What went well</Trans>
        </Label>
        <Textarea
          id={strengthsId}
          value={skill.strengths}
          required
          maxLength={TEXT_LIMIT}
          onChange={(event) => onChange({ ...skill, strengths: event.target.value })}
        />
      </div>
      <div className="flex flex-col gap-1">
        <Label htmlFor={weaknessesId}>
          <Trans>What to work on</Trans>
        </Label>
        <Textarea
          id={weaknessesId}
          value={skill.weaknesses}
          required
          maxLength={TEXT_LIMIT}
          onChange={(event) => onChange({ ...skill, weaknesses: event.target.value })}
        />
      </div>
    </fieldset>
  );
}

/** A change of the teacher's to the feedback. */
type FeedbackChange = { kind: "approve"; feedback: Feedback } | { kind: "ask" };

/** Sends the teacher's changes; the answer replaces the work on the page. */
function useFeedbackChange(of: FeedbackOf): {
  change: (next: FeedbackChange) => void;
  problem: ReactNode;
} {
  const { t } = useLingui();
  const queryClient = useQueryClient();
  const send = useMutation({
    mutationFn: (next: FeedbackChange) =>
      next.kind === "approve"
        ? approveFeedback(of.testId, of.studentId, next.feedback)
        : askFeedback(of.testId, of.studentId),
    onSuccess: (response) => {
      if (response.status === 200) {
        queryClient.setQueryData(getGetWorkQueryKey(of.testId, of.studentId), response);
      }
    },
  });
  const status = send.data?.status;
  const failed = send.isError || (status !== undefined && status !== 200);
  return {
    // One change at a time; the buttons stay enabled, so focus stays on them.
    change: (next) => {
      if (!send.isPending) {
        send.mutate(next);
      }
    },
    problem: failed ? (
      <Problem>
        {status === 409
          ? t`The student is answering again. Reload the page once they hand in.`
          : t`The feedback was not saved. Reload the page.`}
      </Problem>
    ) : null,
  };
}
