import { Trans } from "@lingui/react/macro";
import type { ReactNode, Ref } from "react";
import { Badge } from "@/components/ui/badge";
import type { Item, ReportedSkill, Section, StudentSection } from "../api/generated/api.ts";
import { IMAGE, POOL_PICTURE, SIDE_POOL_PICTURE } from "./assets.ts";
import type { GapContext } from "./GappedText.tsx";
import { QuestionPictureClass } from "./items/pictureSize.ts";
import { type ItemContext, ItemView } from "./items/ItemView.tsx";
import { choosesFromPool, layoutOf, usesOf, withoutPictures } from "./layout.ts";
import { SectionBody } from "./SectionBody.tsx";
import { usePageAnswers } from "./usePageAnswers.ts";
import { PoolOptions, StimulusView } from "./Stimulus.tsx";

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
 * it), laid out by what the section holds (`layout.ts`: a picture beside
 * the questions, a word pool beside them, a writing task's pictures).
 * Numbered gaps in its text are answered in place, in sync with the
 * questions under it. `showAnswers` adds the answer key and the marks when
 * the section has them (the teacher's preview, a checked section in a
 * lesson); a student's test comes without them. `stimulusRef` gets the
 * element around the stimulus (the runner paints highlights in it), and
 * `beforeStimulus` goes between the title and the stimulus (its tools).
 * `renderAudio` replaces the plain player of the section's recording;
 * `itemExtra` adds content under an item. `start` is the first item's
 * number when the section shows only some of its items (a draft of an
 * explanation shows one).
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
  const local = usePageAnswers();
  const answers = answering ?? local;
  const view = sectionView(section, answers);
  const { layout, pool, uses } = view;
  return (
    <article className="@container flex min-w-0 flex-col gap-4">
      <SectionHeading section={section} />
      {beforeStimulus}
      <QuestionPictureClass.Provider value={view.questionPicture}>
        <SectionBody
          examId={examId}
          layout={layout}
          pool={<PoolOptions examId={examId} options={pool} uses={uses} side />}
          poolPictures={view.picturePool}
        >
          <div ref={stimulusRef}>
            <StimulusView
              examId={examId}
              stimulus={view.stimulus}
              renderAudio={renderAudio}
              gaps={view.gaps}
              uses={uses}
              poolAside={layout.kind === "pool"}
            />
          </div>
          <ItemList
            section={section}
            showAnswers={showAnswers}
            answers={answers}
            context={{
              examId,
              openTasks: answers.openTasks,
              poolKeys: pool.map((option) => option.key),
              uses,
              ownOrder: view.gaps.ownOrder,
            }}
            itemExtra={itemExtra}
            start={start}
          />
        </SectionBody>
      </QuestionPictureClass.Provider>
    </article>
  );
}

/**
 * What a section shows, worked out from it and its answers: its layout,
 * the stimulus left once the layout moved its pictures, the pool and how
 * often each option was chosen, its text's gaps, whether the pool has
 * pictures, and the size of its questions' own pictures (a pool's picture
 * size when their pool has pictures).
 */
function sectionView(section: Section | StudentSection, answers: Answering) {
  const { stimulus, items } = section;
  const pool = stimulus.kind === "matching_pool" ? stimulus.options : [];
  const poolKeys = pool.map((option) => option.key);
  const uses = usesOf(
    items
      .filter((each) => choosesFromPool(each.item, poolKeys))
      .map((each) => answers.valueOf(each.id)),
  );
  const layout = layoutOf(
    stimulus,
    items.map((each) => each.item),
  );
  const gaps: GapContext = {
    items,
    valueOf: answers.valueOf,
    onAnswer: answers.onAnswer,
    locked: answers.disabled || Boolean(answers.readOnly),
    pool,
    uses,
    ownOrder: !hasKeys(section),
  };
  const picturePool = pool.some((option) => option.image);
  return {
    layout,
    pool,
    uses,
    gaps,
    stimulus:
      layout.kind === "flow" || layout.kind === "pool" ? stimulus : withoutPictures(stimulus),
    picturePool,
    questionPicture: questionPictureOf(picturePool, layout.kind === "pool"),
  };
}

/** The size of a question's own picture: a pool's pictures' when the pool has pictures. */
function questionPictureOf(picturePool: boolean, poolBeside: boolean): string {
  if (!picturePool) {
    return IMAGE;
  }
  return poolBeside ? SIDE_POOL_PICTURE : POOL_PICTURE;
}

/** The section's questions as a numbered list, each with its answer field. */
function ItemList({
  section,
  showAnswers,
  answers,
  context,
  itemExtra,
  start,
}: {
  section: Section | StudentSection;
  showAnswers: boolean;
  answers: Answering;
  context: ItemContext;
  itemExtra: ((itemId: number) => ReactNode) | undefined;
  start: number | undefined;
}) {
  const keys: ReadonlyMap<number, Item> = new Map(
    showAnswers && hasKeys(section) ? section.items.map((each) => [each.id, each.item]) : [],
  );
  return (
    <ol start={start} className="flex list-decimal flex-col gap-4 pl-6">
      {section.items.map((each) => (
        <li key={each.id} id={`question-${each.id}`} tabIndex={-1} className="pl-1">
          {/* A flex `li` would lose its number, so the column is inside. */}
          <div className="flex flex-col gap-2">
            <ItemView
              item={each.item}
              keyed={keys.get(each.id)}
              context={context}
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
  );
}

/** The section's title, and the skill its marks count for when not its paper's. */
function SectionHeading({ section }: { section: Section | StudentSection }) {
  const reported = section.reported_skill;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <h2 className="text-xl font-semibold">{section.title}</h2>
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
