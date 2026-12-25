import { Trans, useLingui } from "@lingui/react/macro";
import { Check, Flag } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { StudentSection } from "../api/generated/api.ts";

/** What the navigator knows of each question. */
export interface QuestionMarks {
  /** Whether the question has an answer. */
  answered: (itemId: number) => boolean;
  /** The questions flagged "Review later". */
  flags: ReadonlySet<number>;
}

/**
 * A part's questions as numbered buttons: an answered one filled with a
 * tick, an unanswered one empty, a flagged one with a flag, each also in
 * words for screen readers (never colour alone).
 */
export function QuestionButtons({
  section,
  marks,
  onPick,
  labelledBy,
}: {
  section: StudentSection;
  marks: QuestionMarks;
  onPick: (itemId: number) => void;
  labelledBy: string;
}) {
  const { t } = useLingui();
  return (
    <ol className="flex flex-wrap gap-2" aria-labelledby={labelledBy}>
      {section.items.map((item, index) => {
        const number = index + 1;
        const answered = marks.answered(item.id);
        const flagged = marks.flags.has(item.id);
        const state = answered ? t`answered` : t`not answered`;
        const label = flagged
          ? t`Question ${number}, ${state}, to review`
          : t`Question ${number}, ${state}`;
        return (
          <li key={item.id}>
            <Button
              variant={answered ? "secondary" : "outline"}
              aria-label={label}
              className="relative min-w-11 gap-1 tabular-nums"
              onClick={() => onPick(item.id)}
            >
              {number}
              {/* The tick sits in the corner, so an answer typed moves nothing around it. */}
              {answered ? (
                <Check
                  aria-hidden
                  className="absolute -top-1.5 -right-1.5 size-4 rounded-full bg-success p-0.5 text-success-foreground"
                />
              ) : null}
              {flagged ? <Flag aria-hidden className="fill-current" /> : null}
            </Button>
          </li>
        );
      })}
    </ol>
  );
}

/** What the marks on the question buttons mean. */
export function MarksLegend() {
  return (
    <p className="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted-foreground">
      <span className="inline-flex items-center gap-1">
        <Check aria-hidden className="size-4" />
        <Trans>answered</Trans>
      </span>
      <span className="inline-flex items-center gap-1">
        <Flag aria-hidden className="size-4 fill-current" />
        <Trans>to review</Trans>
      </span>
    </p>
  );
}
