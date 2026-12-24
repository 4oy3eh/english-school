import { Trans } from "@lingui/react/macro";
import { type ReactNode, type Ref, useState } from "react";
import { Badge } from "@/components/ui/badge";
import type { Item, ReportedSkill, Section, StudentSection } from "../api/generated/api.ts";
import { type ItemContext, ItemView } from "./items/ItemView.tsx";
import { StimulusView } from "./Stimulus.tsx";

/**
 * Where the answers of a section live and who may change them. The lesson
 * room passes its own; without one, answers typed in the section stay on
 * the page (the teacher's preview).
 */
export interface Answering {
  /** The answer shown for an item ("" for none). */
  valueOf: (itemId: number) => string;
  /** The user changed the answer to an item. */
  onAnswer: (itemId: number, answer: string) => void;
  /** Whether the user may change answers now. */
  disabled: boolean;
  /** Whether items a person marks (writing, colouring, drawing) take an answer: not in a lesson. */
  openTasks: boolean;
  /** Text answers are shown to be read (a student's work): read only, not greyed out. */
  readOnly?: boolean;
}

/** Whether a section carries its answer key (the teacher's `Section`, not a student's test). */
function hasKeys(section: Section | StudentSection): section is Section {
  return "fixed_order" in section;
}

/**
 * One section of an exam as a student sees it: the stimulus, then the
 * items, each with the id `question-<item id>` (a navigator scrolls to
 * it). `showAnswers` adds the answer key and the marks when the section
 * has them (the teacher's preview, a checked section in a lesson); a
 * student's test comes without them. `stimulusRef` gets the element
 * around the stimulus (the runner paints highlights in it), and
 * `beforeStimulus` goes between the title and the stimulus (its tools). `renderAudio` replaces the plain
 * player of the section's recording; `itemExtra` adds content under an
 * item. `start` is the first item's number when the section shows only
 * some of its items (a draft of an explanation shows one).
 */
export function ExamSection({
  examId,
  section,
  showAnswers,
  answering,
  renderAudio,
  itemExtra,
  stimulusRef,
  beforeStimulus,
  start,
}: {
  examId: number;
  section: Section | StudentSection;
  showAnswers: boolean;
  answering?: Answering;
  renderAudio?: (src: string) => ReactNode;
  itemExtra?: (itemId: number) => ReactNode;
  stimulusRef?: Ref<HTMLDivElement>;
  beforeStimulus?: ReactNode;
  start?: number;
}) {
  const local = useLocalAnswers();
  const answers = answering ?? local;
  const { stimulus, items } = section;
  const keys: ReadonlyMap<number, Item> = new Map(
    showAnswers && hasKeys(section) ? section.items.map((each) => [each.id, each.item]) : [],
  );
  const pool = stimulus.kind === "matching_pool" ? stimulus : undefined;
  const context = (itemId: number): ItemContext => ({
    examId,
    openTasks: answers.openTasks,
    poolKeys: pool?.options.map((option) => option.key) ?? [],
    // A letter another item took cannot be chosen again in such a pool.
    usedKeys: pool?.each_option_once
      ? items.filter((other) => other.id !== itemId).map((other) => answers.valueOf(other.id))
      : [],
    // A student's test has the options in the attempt's own order.
    ownOrder: !hasKeys(section),
  });
  return (
    <article className="flex min-w-0 flex-col gap-4">
      <SectionHeading section={section} />
      {beforeStimulus}
      <div ref={stimulusRef}>
        <StimulusView examId={examId} stimulus={stimulus} renderAudio={renderAudio} />
      </div>
      <ol start={start} className="flex list-decimal flex-col gap-4 pl-6">
        {items.map((each) => (
          <li key={each.id} id={`question-${each.id}`} tabIndex={-1} className="pl-1">
            {/* A flex `li` would lose its number, so the column is inside. */}
            <div className="flex flex-col gap-2">
              <ItemView
                item={each.item}
                keyed={keys.get(each.id)}
                context={context(each.id)}
                field={{
                  name: `item-${each.id}`,
                  value: answers.valueOf(each.id),
                  onChange: (answer) => answers.onAnswer(each.id, answer),
                  disabled: answers.disabled,
                  readOnly: answers.readOnly,
                }}
              />
              {itemExtra?.(each.id)}
            </div>
          </li>
        ))}
      </ol>
    </article>
  );
}

/** Answers kept on the page, for a section shown without a lesson. */
function useLocalAnswers(): Answering {
  const [answers, setAnswers] = useState<ReadonlyMap<number, string>>(new Map());
  return {
    valueOf: (itemId) => answers.get(itemId) ?? "",
    onAnswer: (itemId, answer) => setAnswers((before) => new Map(before).set(itemId, answer)),
    disabled: false,
    openTasks: true,
  };
}

/** The section's title, and the skill its marks count for when not its paper's. */
function SectionHeading({ section }: { section: Section | StudentSection }) {
  const reported = section.reported_skill;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <h2 className="text-lg font-semibold">{section.title}</h2>
      {reported && reported !== section.skill ? (
        <Badge variant="secondary">
          <SkillName skill={reported} />
        </Badge>
      ) : null}
    </div>
  );
}

/** The name of a skill marks are reported under. */
export function SkillName({ skill }: { skill: ReportedSkill }) {
  switch (skill) {
    case "reading":
      return <Trans>Reading</Trans>;
    case "use_of_english":
      return <Trans>Use of English</Trans>;
    case "listening":
      return <Trans>Listening</Trans>;
    case "writing":
      return <Trans>Writing</Trans>;
  }
}
