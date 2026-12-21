import { Trans, useLingui } from "@lingui/react/macro";
import { LayoutList, Plus } from "lucide-react";
import { useState } from "react";
import { SelectField } from "@/components/SelectField";
import { EmptyState } from "@/components/states/EmptyState";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import { type Exam, type Section, Skill, type Stimulus, addSection } from "../api/generated/api.ts";
import { ExamSection } from "../exam/ExamSection.tsx";
import { SectionNav } from "../exam/SectionNav.tsx";
import { PAPER_NAMES } from "../exam/papers.ts";
import { MetaBlock } from "./MetaBlock.tsx";
import { ProblemList } from "./Problems.tsx";
import { SectionEditor } from "./SectionEditor.tsx";
import { UnsavedGuard } from "./UnsavedGuard.tsx";
import { PublishDraft } from "./VersionBar.tsx";
import { useEditorNames } from "./names.tsx";
import { SaveRegistry, SavesContext, useSaveRegistry, useUnsavedCount } from "./saves.ts";
import { STIMULUS_KINDS, newSection } from "./templates.ts";
import { useChange } from "./useChange.ts";

/**
 * The editor of an exam's draft: publish or discard it, its title, level
 * and year, the sections with the chosen one's fields and questions, and
 * what the student sees of it. Every block saves itself; the guard keeps
 * unsaved changes from being lost.
 */
export function ExamEditor({ exam }: { exam: Exam }) {
  const [registry] = useState(() => new SaveRegistry());
  return (
    <SavesContext value={registry}>
      <UnsavedGuard />
      <DraftEditor exam={exam} />
    </SavesContext>
  );
}

/** The editor's blocks around the chosen section. */
function DraftEditor({ exam }: { exam: Exam }) {
  const { t } = useLingui();
  const registry = useSaveRegistry();
  const unsaved = useUnsavedCount();
  const [index, setIndex] = useState(0);
  const current = Math.min(index, Math.max(0, exam.sections.length - 1));
  const section = exam.sections[current];
  // Another section is shown only once this one's changes are saved.
  const pick = async (next: number) => {
    if (await registry.flushAll()) {
      setIndex(next);
    }
  };
  return (
    <div className="flex flex-col gap-6">
      <PublishDraft exam={exam} unsaved={unsaved} />
      <ProblemList problems={exam.problems.filter((each) => each.section == null)} />
      <MetaBlock exam={exam} />
      <div className="flex flex-col gap-6 md:flex-row md:items-start">
        <div className="flex flex-col gap-4 md:w-56 md:shrink-0">
          <SectionNav
            label={t`Sections`}
            titles={exam.sections.map((each) => ({
              id: each.id,
              title: each.title || t`Untitled section`,
              group: PAPER_NAMES[each.paper],
              flagged: exam.problems.some((problem) => problem.section === each.id),
            }))}
            current={current}
            onPick={(next) => void pick(next)}
          />
          <AddSection exam={exam} onAdded={(next) => void pick(next)} />
        </div>
        {section ? (
          <ChosenSection exam={exam} index={current} section={section} onPick={setIndex} />
        ) : (
          <div className="min-w-0 flex-1">
            <EmptyState
              icon={LayoutList}
              title={<Trans>No sections yet</Trans>}
              next={<Trans>Add one with “Add a section”.</Trans>}
            />
          </div>
        )}
      </div>
    </div>
  );
}

/** The chosen section's editor and, beside it on a wide screen, what the student sees. */
function ChosenSection({
  exam,
  index,
  section,
  onPick,
}: {
  exam: Exam;
  index: number;
  section: Section;
  onPick: (index: number) => void;
}) {
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-6 2xl:flex-row 2xl:items-start">
      <div className="min-w-0 flex-1">
        <SectionEditor key={section.id} exam={exam} index={index} onPick={onPick} />
      </div>
      <section
        aria-labelledby="student-view"
        className="flex min-w-0 flex-col gap-2 2xl:w-2/5 2xl:shrink-0"
      >
        <p id="student-view" className="text-muted-foreground">
          <Trans>What the student sees (saved changes)</Trans>
        </p>
        {/* The student's theme inside the teacher's page (docs/DESIGN.md). */}
        <div data-theme="student" className="rounded-xl border bg-background p-4">
          <ExamSection key={section.id} examId={exam.id} section={section} showAnswers />
        </div>
      </section>
    </div>
  );
}

/** Picks the kind of a new section and adds it at the end; `onAdded` gets its index. */
function AddSection({ exam, onAdded }: { exam: Exam; onAdded: (index: number) => void }) {
  const { t } = useLingui();
  const names = useEditorNames();
  const change = useChange(exam.id);
  const [kind, setKind] = useState<Stimulus["kind"]>("passage_text");
  const add = async () => {
    const created = await change.run(() =>
      addSection(exam.id, newSection(t`New section`, Skill.reading, kind)),
    );
    if (created !== null) {
      onAdded(exam.sections.length);
    }
  };
  return (
    <div className="flex flex-col gap-2 border-t pt-4">
      <SelectField
        id="new-section-kind"
        label={<Trans>The new section shows</Trans>}
        items={Object.fromEntries(STIMULUS_KINDS.map((each) => [each, names.stimulus[each]]))}
        value={kind}
        onPick={(picked) => setKind(picked as Stimulus["kind"])}
        className="w-full"
      />
      <Button type="button" variant="outline" disabled={change.pending} onClick={() => void add()}>
        <Plus aria-hidden />
        <Trans>Add a section</Trans>
      </Button>
      {change.failed ? (
        <Problem>
          <Trans>The section was not added. Reload the page.</Trans>
        </Problem>
      ) : null}
    </div>
  );
}
