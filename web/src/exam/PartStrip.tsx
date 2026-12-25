import { useLingui } from "@lingui/react/macro";
import { Check, Flag } from "lucide-react";
import { useId } from "react";
import { Button } from "@/components/ui/button";
import type { StudentSection } from "../api/generated/api.ts";
import { PAPER_NAMES } from "./papers.ts";
import type { QuestionMarks } from "./QuestionButtons.tsx";

/** What a square needs of a part: its paper, title and questions' ids. */
type StripPart = Pick<StudentSection, "paper" | "title"> & { items: { id: number }[] };

/** A screen of the test as its square shows it. */
export interface ScreenSquare {
  /** Index of the screen. */
  index: number;
  /** Its short name ("L1", "RW3"). */
  code: string;
  /** The parts it shows. */
  sections: StripPart[];
}

/** Runs of consecutive screens of one paper. */
function papersOf(squares: ScreenSquare[]) {
  const papers: { paper: StudentSection["paper"]; squares: ScreenSquare[] }[] = [];
  for (const square of squares) {
    const paper = square.sections[0]?.paper;
    const last = papers.at(-1);
    if (paper === undefined) {
      continue;
    }
    if (last?.paper === paper) {
      last.squares.push(square);
    } else {
      papers.push({ paper, squares: [square] });
    }
  }
  return papers;
}

/**
 * The strip of parts, over and under a part: a square per screen with its
 * short name, grouped under its paper's name. A square shows whether it is
 * the current one (filled, `aria-current`), whether all its questions have
 * answers (a tick) and whether one is flagged (a flag), in words too.
 */
export function PartStrip({
  squares,
  current,
  marks,
  onScreen,
}: {
  squares: ScreenSquare[];
  current: number;
  marks: QuestionMarks;
  onScreen: (index: number) => void;
}) {
  const id = useId();
  return (
    <div className="flex flex-wrap items-start gap-x-6 gap-y-2">
      {papersOf(squares).map(({ paper, squares: group }, place) => (
        <div key={`${paper}-${place}`} className="flex flex-col gap-1">
          <span id={`${id}-${place}`} className="text-sm font-medium text-muted-foreground">
            {PAPER_NAMES[paper]}
          </span>
          <ol className="flex flex-wrap gap-2" aria-labelledby={`${id}-${place}`}>
            {group.map((square) => (
              <li key={square.index}>
                <Square
                  square={square}
                  isCurrent={square.index === current}
                  marks={marks}
                  onPick={() => onScreen(square.index)}
                />
              </li>
            ))}
          </ol>
        </div>
      ))}
    </div>
  );
}

/** A screen's square: its short name, a tick when all is answered, a flag when flagged. */
function Square({
  square,
  isCurrent,
  marks,
  onPick,
}: {
  square: ScreenSquare;
  isCurrent: boolean;
  marks: QuestionMarks;
  onPick: () => void;
}) {
  const { t } = useLingui();
  const items = square.sections.flatMap((section) => section.items);
  const answered = items.filter((item) => marks.answered(item.id)).length;
  const total = items.length;
  const flagged = items.some((item) => marks.flags.has(item.id));
  const { code } = square;
  const title = [...new Set(square.sections.map((section) => section.title))].join(" · ");
  const state = t`${code}, ${title}: ${answered} of ${total} answered`;
  return (
    <Button
      variant={isCurrent ? "default" : answered === total && total > 0 ? "secondary" : "outline"}
      aria-current={isCurrent ? "step" : undefined}
      aria-label={flagged ? t`${state}, to review` : state}
      onClick={onPick}
      className="relative min-w-11 gap-1 px-2 font-semibold tabular-nums"
    >
      {code}
      {/* The tick sits in the corner, so an answer typed moves nothing around it. */}
      {answered === total && total > 0 ? (
        <Check
          aria-hidden
          className="absolute -top-1.5 -right-1.5 size-4 rounded-full bg-success p-0.5 text-success-foreground"
        />
      ) : null}
      {flagged ? <Flag aria-hidden className="fill-current" /> : null}
    </Button>
  );
}
