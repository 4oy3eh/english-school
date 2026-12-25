import { Trans, useLingui } from "@lingui/react/macro";
import { useId } from "react";
import { PartStrip } from "./PartStrip.tsx";
import { MarksLegend, type QuestionMarks, QuestionButtons } from "./QuestionButtons.tsx";
import type { Screens } from "./useScreens.ts";

/** A part as the question buttons name it. */
interface NavPart {
  id: number;
  title: string;
  items: { id: number }[];
}

/**
 * The navigation over a screen of a test: the strip of parts, then the
 * questions of the parts shown as numbered buttons and what their marks
 * mean. The student's runner and the teacher's preview both show it.
 */
export function PartNav({
  screens,
  marks,
  onScreen,
  onQuestion,
}: {
  screens: Screens<NavPart>;
  marks: QuestionMarks;
  onScreen: (screen: number) => void;
  onQuestion: (itemId: number) => void;
}) {
  const { t } = useLingui();
  return (
    <nav aria-label={t`Parts and questions`} className="flex flex-col gap-3">
      <PartStrip
        squares={screens.squares}
        current={screens.shown}
        marks={marks}
        onScreen={onScreen}
      />
      <CurrentQuestions sections={screens.parts} marks={marks} onQuestion={onQuestion} />
    </nav>
  );
}

/** The strip of parts again, at the foot of a screen. */
export function FootStrip({
  screens,
  marks,
  onScreen,
}: {
  screens: Screens<NavPart>;
  marks: QuestionMarks;
  onScreen: (screen: number) => void;
}) {
  return (
    <div className="border-t pt-4">
      <PartStrip
        squares={screens.squares}
        current={screens.shown}
        marks={marks}
        onScreen={onScreen}
      />
    </div>
  );
}

/** The questions of the parts shown, as numbered buttons, then what their marks mean. */
function CurrentQuestions({
  sections,
  marks,
  onQuestion,
}: {
  sections: NavPart[];
  marks: QuestionMarks;
  onQuestion: (itemId: number) => void;
}) {
  const id = useId();
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      {sections.map((section, place) => {
        const partTitle = section.title;
        return (
          <div key={section.id}>
            <h2 id={`${id}-${place}`} className="sr-only">
              <Trans>Questions of {partTitle}</Trans>
            </h2>
            <QuestionButtons
              section={section}
              marks={marks}
              onPick={onQuestion}
              labelledBy={`${id}-${place}`}
            />
          </div>
        );
      })}
      <MarksLegend />
    </div>
  );
}
