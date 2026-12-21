import { Trans, useLingui } from "@lingui/react/macro";
import { ArrowDown, ArrowUp, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { SelectField } from "@/components/SelectField";
import { TextField } from "@/components/TextField";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import {
  type Exam,
  type ReportedSkill,
  type Section,
  type SectionContent,
  type Skill,
  addItem,
  deleteItem,
  deleteSection,
  orderItems,
  orderSections,
  setSection,
} from "../api/generated/api.ts";
import { EditorBlock } from "./EditorBlock.tsx";
import { ItemEditor } from "./ItemEditor.tsx";
import { ProblemList } from "./Problems.tsx";
import { StimulusFields } from "./StimulusFields.tsx";
import { useEditorNames } from "./names.tsx";
import { useAutosave } from "./saves.ts";
import { type AddableType, moved, newItem, typesFor } from "./templates.ts";
import { type Change, useChange, useRefreshExam } from "./useChange.ts";

/** The value of the reported-skill select for "the paper's own skill". */
const SAME_AS_PAPER = "";

/**
 * A section of the draft: buttons that move or delete it, its fields
 * (saved as the teacher types), what to fix in it, its questions, and
 * "Add a question". `onPick` follows the section when it moves.
 */
export function SectionEditor({
  exam,
  index,
  onPick,
}: {
  exam: Exam;
  index: number;
  onPick: (index: number) => void;
}) {
  const change = useChange(exam.id);
  const section = exam.sections[index];
  if (section === undefined) {
    return null;
  }
  const own = exam.problems.filter((each) => each.section === section.id && each.item == null);
  return (
    <section aria-labelledby="section-heading" className="flex min-w-0 flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <h2 id="section-heading" className="text-lg font-semibold">
          {section.title || <Trans>Untitled section</Trans>}
        </h2>
        <SectionActions exam={exam} index={index} change={change} onPick={onPick} />
      </div>
      <ProblemList problems={own} />
      <SectionFields key={section.id} examId={exam.id} section={section} />
      <SectionItems exam={exam} section={section} change={change} />
      <AddItem examId={exam.id} section={section} change={change} />
      {change.failed ? (
        <Problem>
          <Trans>The change was not made. Reload the page.</Trans>
        </Problem>
      ) : null}
    </section>
  );
}

/** The title, skills and stimulus of a section, saved as the teacher types. */
function SectionFields({ examId, section }: { examId: number; section: Section }) {
  const names = useEditorNames();
  const { t } = useLingui();
  const [content, setContent] = useState<SectionContent>(() => ({
    title: section.title,
    skill: section.skill,
    reported_skill: section.reported_skill ?? null,
    stimulus: section.stimulus,
  }));
  const refresh = useRefreshExam(examId);
  const save = useAutosave(`section-${section.id}`, content, async (value) => {
    const response = await setSection(examId, section.id, value);
    if (response.status !== 204) {
      return false;
    }
    void refresh();
    return true;
  });
  const id = `section-${section.id}`;
  const shows = names.stimulus[content.stimulus.kind];
  return (
    <EditorBlock save={save}>
      <div className="flex flex-wrap items-end gap-3">
        <TextField
          id={`${id}-title`}
          label={<Trans>Section title</Trans>}
          className="min-w-64 flex-1"
          value={content.title}
          onChange={(event) => setContent({ ...content, title: event.target.value })}
        />
        <SelectField
          id={`${id}-skill`}
          label={<Trans>Paper</Trans>}
          items={names.skill}
          value={content.skill}
          onPick={(skill) => setContent({ ...content, skill: skill as Skill })}
        />
        <SelectField
          id={`${id}-reported`}
          label={<Trans>Marks count for</Trans>}
          items={{ [SAME_AS_PAPER]: t`Its paper`, ...names.reported }}
          value={content.reported_skill ?? SAME_AS_PAPER}
          onPick={(skill) =>
            setContent({
              ...content,
              reported_skill: skill === SAME_AS_PAPER ? null : (skill as ReportedSkill),
            })
          }
        />
      </div>
      <p className="text-muted-foreground">
        <Trans>Shows: {shows}</Trans>
      </p>
      <StimulusFields
        examId={examId}
        id={id}
        stimulus={content.stimulus}
        onChange={(stimulus) => setContent({ ...content, stimulus })}
      />
    </EditorBlock>
  );
}

/** The questions of a section, each with its problems and its place. */
function SectionItems({ exam, section, change }: { exam: Exam; section: Section; change: Change }) {
  const ids = section.items.map((each) => each.id);
  const poolKeys =
    section.stimulus.kind === "matching_pool"
      ? section.stimulus.options.map((option) => option.key)
      : [];
  const move = (index: number, step: number) => () =>
    void change.run(() => orderItems(exam.id, section.id, moved(ids, index, step)));
  return (
    <ol className="flex flex-col gap-4">
      {section.items.map((each, index) => (
        <li key={each.id}>
          <ItemEditor
            examId={exam.id}
            examItem={each}
            poolKeys={poolKeys}
            problems={exam.problems.filter((problem) => problem.item === each.id)}
            place={{
              number: index + 1,
              up: section.fixed_order || index === 0 ? null : move(index, -1),
              down: section.fixed_order || index === ids.length - 1 ? null : move(index, 1),
              remove: async () => (await change.run(() => deleteItem(exam.id, each.id))) !== null,
            }}
          />
        </li>
      ))}
    </ol>
  );
}

/** Picks the type of a new question and adds it at the end of the section. */
function AddItem({
  examId,
  section,
  change,
}: {
  examId: number;
  section: Section;
  change: Change;
}) {
  const names = useEditorNames();
  const types = typesFor(section.stimulus);
  const [type, setType] = useState<AddableType>(types[0] ?? "single_choice");
  const items = Object.fromEntries(types.map((each) => [each, names.itemType[each]]));
  return (
    <div className="flex flex-wrap items-end gap-3 border-t pt-4">
      <SelectField
        id={`section-${section.id}-new-type`}
        label={<Trans>Type of the new question</Trans>}
        items={items}
        value={type}
        onPick={(picked) => setType(picked as AddableType)}
      />
      <Button
        type="button"
        variant="outline"
        disabled={change.pending}
        onClick={() => void change.run(() => addItem(examId, section.id, newItem(type)))}
      >
        <Plus aria-hidden />
        <Trans>Add a question</Trans>
      </Button>
    </div>
  );
}

/** Move the section up or down, or delete it after a question. */
function SectionActions({
  exam,
  index,
  change,
  onPick,
}: {
  exam: Exam;
  index: number;
  change: Change;
  onPick: (index: number) => void;
}) {
  const { t } = useLingui();
  const [asking, setAsking] = useState(false);
  const ids = exam.sections.map((each) => each.id);
  const section = exam.sections[index];
  const title = section?.title ?? "";
  const move = async (step: number) => {
    if ((await change.run(() => orderSections(exam.id, moved(ids, index, step)))) !== null) {
      onPick(index + step);
    }
  };
  const remove = async () => {
    if (section && (await change.run(() => deleteSection(exam.id, section.id))) !== null) {
      setAsking(false);
      onPick(Math.max(0, index - 1));
    }
  };
  return (
    <div className="ml-auto flex gap-1">
      <Button
        type="button"
        variant="ghost"
        size="icon"
        aria-label={t`Move the section up`}
        disabled={index === 0 || change.pending}
        onClick={() => void move(-1)}
      >
        <ArrowUp aria-hidden />
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="icon"
        aria-label={t`Move the section down`}
        disabled={index === ids.length - 1 || change.pending}
        onClick={() => void move(1)}
      >
        <ArrowDown aria-hidden />
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="icon"
        aria-label={t`Delete the section`}
        onClick={() => setAsking(true)}
      >
        <Trash2 aria-hidden />
      </Button>
      <ConfirmDialog
        open={asking}
        onOpenChange={setAsking}
        title={<Trans>Delete the section {title}?</Trans>}
        text={<Trans>The section and all its questions leave this draft.</Trans>}
        keep={<Trans>Keep the section</Trans>}
        act={<Trans>Delete the section</Trans>}
        pending={change.pending}
        problem={
          change.failed ? <Trans>The section was not deleted. Reload the page.</Trans> : null
        }
        onAct={() => void remove()}
      />
    </div>
  );
}
