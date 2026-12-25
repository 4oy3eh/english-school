import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { type FormEvent, type ReactNode, useState } from "react";
import { cn } from "cn";
import { Problem } from "@/components/states/Problem";
import { TextField } from "@/components/TextField";
import { Button, buttonVariants } from "@/components/ui/button";
import {
  type Assignment,
  type AttemptTime,
  type AssignmentInput,
  type ExamOption,
  type Group,
  type Student,
  TestKind,
  getListAssignmentsQueryKey,
  useCreateAssignment,
  useUpdateAssignment,
} from "../api/generated/api.ts";
import { ChosenStudents } from "./ChosenStudents.tsx";
import {
  type DraftProblem,
  type TestDraft,
  draftOf,
  examMinutes,
  inputOf,
  problemOf,
} from "./draft.ts";
import { StudentPicker } from "./StudentPicker.tsx";
import {
  ExamFields,
  KindField,
  LinkNameField,
  MinutesField,
  StartField,
  WindowFields,
} from "./TestFields.tsx";

/** Saves the test (new when `id` is `null`), then goes back to the list. */
function useSaveTest() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const onSuccess = async (response: { status: number }) => {
    if (response.status === 201 || response.status === 204) {
      await queryClient.invalidateQueries({ queryKey: getListAssignmentsQueryKey() });
      await navigate({ to: "/teacher/tests" });
    }
  };
  const create = useCreateAssignment({ mutation: { onSuccess } });
  const update = useUpdateAssignment({ mutation: { onSuccess } });
  return {
    save: (id: number | null, data: AssignmentInput) =>
      id === null ? create.mutate({ data }) : update.mutate({ id, data }),
    pending: create.isPending || update.isPending,
    failed: create.isError || update.isError,
    status: create.data?.status ?? update.data?.status,
    reset: () => (create.reset(), update.reset()),
  };
}

/**
 * A test's form: its title, exam, papers, minutes, kind, window or start,
 * and students with their extra minutes, saved all at once.
 */
export function TestForm({
  test,
  exams,
  students,
  groups,
}: {
  test?: Assignment;
  exams: Record<string, ExamOption>;
  students: Student[];
  groups: Group[];
}) {
  const [draft, setDraft] = useState(() => draftOf(test, new Date()));
  const [tried, setTried] = useState(false);
  const saving = useSaveTest();
  const attempts = new Map(
    (test?.students ?? []).flatMap((each) =>
      each.attempt ? [[each.student_id, each.attempt] as const] : [],
    ),
  );
  const joined = attempts.size > 0;
  // On site every attempt runs from the one start, so it stays once joined.
  const onSiteJoined = joined && test?.kind === TestKind.on_site;
  const change = (patch: Partial<TestDraft>) => (saving.reset(), setDraft({ ...draft, ...patch }));
  const exam = draft.examId === null ? undefined : exams[String(draft.examId)];
  const standard = examMinutes(exam, draft.papers);
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setTried(true);
    const input = inputOf(draft, standard);
    if (input !== null) {
      saving.save(test?.id ?? null, input);
    }
  };
  return (
    <form onSubmit={submit} className="flex max-w-4xl flex-col gap-6" noValidate>
      <TextField
        id="test-title"
        label={<Trans>Title</Trans>}
        className="sm:w-96"
        required
        value={draft.title}
        onChange={(event) => change({ title: event.target.value })}
      />
      <ExamFields draft={draft} exams={exams} locked={joined} onChange={change} />
      {exam === undefined ? null : (
        <MinutesField draft={draft} standard={standard} locked={onSiteJoined} onChange={change} />
      )}
      <KindField draft={draft} locked={joined} onChange={change} />
      {draft.kind === TestKind.window ? (
        <>
          <WindowFields draft={draft} onChange={change} />
          <LinkNameField draft={draft} onChange={change} />
        </>
      ) : (
        <StartField draft={draft} locked={onSiteJoined} onChange={change} />
      )}
      <TestStudents
        draft={draft}
        students={students}
        groups={groups}
        attempts={attempts}
        testId={test?.id ?? null}
        onChange={change}
      />
      <SaveProblem
        problem={tried ? problemOf(draft) : null}
        failed={saving.failed}
        status={saving.status}
      />
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={saving.pending}>
          <Trans>Save the test</Trans>
        </Button>
        <Link to="/teacher/tests" className={cn(buttonVariants({ variant: "outline" }))}>
          <Trans>Back to tests</Trans>
        </Link>
      </div>
    </form>
  );
}

/** The student picker and the chosen students, over the draft's students. */
function TestStudents({
  draft,
  students,
  groups,
  attempts,
  testId,
  onChange,
}: {
  draft: TestDraft;
  students: Student[];
  groups: Group[];
  attempts: ReadonlyMap<number, AttemptTime>;
  testId: number | null;
  onChange: (patch: Partial<TestDraft>) => void;
}) {
  const started: ReadonlySet<number> = new Set(attempts.keys());
  const choose = (ids: number[], chosen: boolean) => {
    const next = new Map(draft.students);
    for (const id of ids) {
      if (!chosen && !started.has(id)) {
        next.delete(id);
      } else if (chosen && !next.has(id)) {
        next.set(id, "0");
      }
    }
    onChange({ students: next });
  };
  const setExtra = (id: number, text: string) =>
    onChange({ students: new Map(draft.students).set(id, text) });
  return (
    <>
      <StudentPicker
        students={students}
        groups={groups}
        chosen={draft.students}
        started={started}
        onChoose={choose}
      />
      <ChosenStudents
        testId={testId}
        students={students}
        chosen={draft.students}
        attempts={attempts}
        onExtra={setExtra}
        onRemove={(id) => choose([id], false)}
      />
    </>
  );
}

/** What stops the save, or why the server refused it, in the teacher's language. */
function SaveProblem({
  problem,
  failed,
  status,
}: {
  problem: DraftProblem | null;
  failed: boolean;
  status: number | undefined;
}) {
  const { t } = useLingui();
  const words = useProblemWords();
  if (problem !== null) {
    return <Problem>{words[problem]}</Problem>;
  }
  if (failed) {
    return <Problem>{t`The server cannot be reached. Try again.`}</Problem>;
  }
  if (status === undefined || status === 201 || status === 204) {
    return null;
  }
  if (status === 409) {
    return (
      <Problem>{t`A student has started this test, so its exam, papers, kind and started students stay, and on site its start and minutes. Reload the page.`}</Problem>
    );
  }
  if (status === 422) {
    return <Problem>{t`The exam is not published any more. Choose another exam.`}</Problem>;
  }
  return <Problem>{t`The test was not saved. Reload the page and try again.`}</Problem>;
}

/** What the teacher fixes for each problem of the draft. */
function useProblemWords(): Record<DraftProblem, ReactNode> {
  const { t } = useLingui();
  return {
    title: t`Give the test a title.`,
    exam: t`Choose an exam.`,
    papers: t`Choose at least one paper.`,
    minutes: t`The minutes must be a whole number from 1 to 600.`,
    times: t`Fill in when the test opens and when it closes.`,
    order: t`The test must close after it opens.`,
    link_name: t`The name in the link takes latin letters, digits and dashes only, up to 30.`,
    extra_minutes: t`Extra minutes must be a whole number from 0 to 600.`,
  };
}
