import { Trans, useLingui } from "@lingui/react/macro";
import { Check, Flag } from "lucide-react";
import { useId } from "react";
import { Button } from "@/components/ui/button";
import type { StudentSection } from "../api/generated/api.ts";
import { PAPER_NAMES } from "../exam/papers.ts";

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
              className="min-w-11 gap-1 tabular-nums"
              onClick={() => onPick(item.id)}
            >
              {number}
              {answered ? <Check aria-hidden /> : null}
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
    <p className="flex flex-wrap gap-x-4 gap-y-1 text-sm text-muted-foreground">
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

/** Runs of consecutive parts of one paper, each part with its index. */
function papersOf(sections: StudentSection[]) {
  const papers: {
    paper: StudentSection["paper"];
    parts: { section: StudentSection; index: number }[];
  }[] = [];
  sections.forEach((section, index) => {
    const last = papers.at(-1);
    if (last !== undefined && last.paper === section.paper) {
      last.parts.push({ section, index });
    } else {
      papers.push({ paper: section.paper, parts: [{ section, index }] });
    }
  });
  return papers;
}

/**
 * The navigator: the current part's questions, then every part under its
 * paper with how many of its questions have answers; the current part is
 * marked (`aria-current`).
 */
export function QuestionNav({
  sections,
  current,
  marks,
  onPart,
  onQuestion,
}: {
  sections: StudentSection[];
  current: number;
  marks: QuestionMarks;
  onPart: (index: number) => void;
  onQuestion: (itemId: number) => void;
}) {
  const { t } = useLingui();
  const id = useId();
  const questionsId = useId();
  const section = sections[current];
  const partTitle = section?.title;
  return (
    <nav aria-label={t`Parts and questions`} className="flex flex-col gap-4">
      {section ? (
        <div className="flex flex-col gap-2">
          <h2 id={questionsId} className="font-medium">
            <Trans>Questions of {partTitle}</Trans>
          </h2>
          <QuestionButtons
            section={section}
            marks={marks}
            onPick={onQuestion}
            labelledBy={questionsId}
          />
          <MarksLegend />
        </div>
      ) : null}
      {papersOf(sections).map(({ paper, parts }, group) => (
        <div key={`${paper}-${group}`} className="flex flex-col gap-1">
          <h2 id={`${id}-${group}`} className="text-sm font-medium text-muted-foreground">
            {PAPER_NAMES[paper]}
          </h2>
          <ol className="flex flex-col gap-1" aria-labelledby={`${id}-${group}`}>
            {parts.map(({ section: part, index }) => (
              <li key={part.id}>
                <PartButton
                  section={part}
                  isCurrent={index === current}
                  marks={marks}
                  onPick={() => onPart(index)}
                />
              </li>
            ))}
          </ol>
        </div>
      ))}
    </nav>
  );
}

/** A part's button: its title and how many of its questions have answers. */
function PartButton({
  section,
  isCurrent,
  marks,
  onPick,
}: {
  section: StudentSection;
  isCurrent: boolean;
  marks: QuestionMarks;
  onPick: () => void;
}) {
  const answered = section.items.filter((item) => marks.answered(item.id)).length;
  const total = section.items.length;
  return (
    <Button
      variant={isCurrent ? "secondary" : "ghost"}
      aria-current={isCurrent ? "step" : undefined}
      onClick={onPick}
      className="h-auto w-full justify-between gap-2 py-1.5 text-left whitespace-normal aria-[current=step]:font-semibold"
    >
      <span>{section.title}</span>
      <span className="text-sm font-normal text-muted-foreground tabular-nums">
        <Trans>
          {answered} of {total}
        </Trans>
      </span>
    </Button>
  );
}
