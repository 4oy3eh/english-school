import { Trans, useLingui } from "@lingui/react/macro";
import { Bot, Clock, TriangleAlert } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { SubscaleWork, WritingWork } from "../api/generated/api.ts";
import type { Marking } from "./MarkPanel.tsx";

/**
 * Under a writing task marked on its Cambridge scale: where the AI's
 * marking stands, its feedback, and each subscale with the AI's mark and
 * reason and the teacher's buttons, 0 to the subscale's top mark. The
 * teacher's mark counts over the AI's; the task's marks are their sum,
 * computed by the server.
 */
export function WritingMarks({ writing, marking }: { writing: WritingWork; marking: Marking }) {
  const feedback = writing.feedback ?? "";
  return (
    <div className="flex flex-col gap-3">
      <AiLine writing={writing} marking={marking} />
      {writing.feedback ? (
        <p>
          <Trans>The AI's feedback: {feedback}</Trans>
        </p>
      ) : null}
      <ul className="flex flex-col gap-3">
        {writing.subscales.map((subscale) => (
          <li key={subscale.name}>
            <Subscale itemId={writing.item_id} subscale={subscale} marking={marking} />
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Where the AI's marking stands, with "Ask the AI again" once it failed. */
function AiLine({ writing, marking }: { writing: WritingWork; marking: Marking }) {
  const model = writing.model_id ?? "";
  switch (writing.ai) {
    case "off":
      return null;
    case "queued":
    case "working":
      return (
        <p className="flex items-center gap-2">
          <Clock aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          {writing.ai === "queued" ? (
            <Trans>Waiting for the AI to mark it. Mark it yourself if you like.</Trans>
          ) : (
            <Trans>The AI is marking it.</Trans>
          )}
        </p>
      );
    case "done":
      return (
        <p className="flex items-center gap-2">
          <Bot aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          <Trans>Marked by AI ({model}). Your mark of a subscale counts over it.</Trans>
        </p>
      );
    case "failed": {
      const error = writing.error ?? "";
      return (
        <div className="flex flex-col items-start gap-2">
          <p className="flex items-center gap-2">
            <TriangleAlert aria-hidden className="size-4 shrink-0 text-warning" />
            <Trans>The AI could not mark it: {error}</Trans>
          </p>
          {marking.editable ? (
            <Button
              type="button"
              variant="outline"
              onClick={() => marking.change({ kind: "ask", itemId: writing.item_id })}
            >
              <Trans>Ask the AI again</Trans>
            </Button>
          ) : null}
        </div>
      );
    }
  }
}

/** A subscale's name in the teacher's language. */
function useSubscaleName(): (name: string) => string {
  const { t } = useLingui();
  return (name) => {
    switch (name) {
      case "content":
        return t`Content`;
      case "communicative_achievement":
        return t`Communicative Achievement`;
      case "organisation":
        return t`Organisation`;
      case "language":
        return t`Language`;
      case "story":
        return t`Story`;
      case "comprehensible":
        return t`Comprehensible`;
      case "picture":
        return t`Shows the picture`;
      default:
        return name;
    }
  };
}

/** One subscale: its name, the AI's mark and reason, and the teacher's buttons. */
function Subscale({
  itemId,
  subscale,
  marking,
}: {
  itemId: number;
  subscale: SubscaleWork;
  marking: Marking;
}) {
  const nameOf = useSubscaleName();
  const name = nameOf(subscale.name);
  const max = subscale.max;
  const byAi = subscale.by_ai ?? null;
  const byTeacher = subscale.by_teacher ?? null;
  const counted = byTeacher ?? byAi;
  const aiMark = byAi === null ? "" : String(byAi);
  const reason = subscale.reason ?? "";
  return (
    <div className="flex flex-col gap-1">
      <p className="font-medium">
        {name}{" "}
        <span className="font-normal tabular-nums">
          {counted === null ? (
            <Trans>(waits, 0 to {max})</Trans>
          ) : (
            <Trans>
              ({counted} of {max})
            </Trans>
          )}
        </span>
      </p>
      {byAi !== null ? (
        <p className="text-muted-foreground">
          {byTeacher !== null ? (
            <Trans>
              The AI gave {aiMark}: {reason}
            </Trans>
          ) : (
            reason
          )}
        </p>
      ) : null}
      {marking.editable ? (
        <div className="flex flex-wrap items-center gap-2">
          <fieldset className="flex flex-wrap gap-1">
            <legend className="sr-only">
              <Trans>Your mark for {name}</Trans>
            </legend>
            {Array.from({ length: max + 1 }, (_, mark) => (
              <Button
                key={mark}
                type="button"
                variant="outline"
                aria-pressed={byTeacher === mark}
                className="min-w-9 tabular-nums aria-pressed:bg-secondary aria-pressed:font-semibold"
                onClick={() =>
                  marking.change({ kind: "subscale", itemId, name: subscale.name, mark })
                }
              >
                {mark}
              </Button>
            ))}
          </fieldset>
          {byTeacher !== null && byAi !== null ? (
            <Button
              type="button"
              variant="ghost"
              className="h-auto min-h-11 max-w-full py-2 whitespace-normal"
              onClick={() =>
                marking.change({ kind: "subscale", itemId, name: subscale.name, mark: null })
              }
            >
              <Trans>Use the AI's mark</Trans>
            </Button>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
