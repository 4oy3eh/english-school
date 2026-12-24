import { Trans, useLingui } from "@lingui/react/macro";
import { useNavigate } from "@tanstack/react-router";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import {
  AnswerMode,
  Control,
  type NewLesson,
  Pace,
  type PaperMinutes,
  type Student,
  useListStudents,
  useOpenLesson,
} from "../api/generated/api.ts";
import { Problem } from "@/components/states/Problem";
import { MockExamFields } from "./MockExamFields.tsx";
import { type MockExam, mockExamReady, paperMinutes } from "./mockExam.ts";

/** Opens a lesson and, once it exists, goes to its room. */
function useOpenLessonAndJoin() {
  const navigate = useNavigate();
  return useOpenLesson({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 201) {
          await navigate({
            to: "/lessons/$lessonId",
            params: { lessonId: String(response.data.id) },
          });
        }
      },
    },
  });
}

/**
 * The teacher opens a lesson on a published exam: the students who may
 * join, and either answering together (who has control) or a mock exam,
 * each student alone with the server timer (papers, minutes, who leads the
 * parts). Then the teacher goes to the room.
 */
export function StartLesson({ examId, papers }: { examId: number; papers: PaperMinutes[] }) {
  const students = useListStudents();
  if (students.isPending) {
    return (
      <p className="text-muted-foreground">
        <Trans>Loading the students…</Trans>
      </p>
    );
  }
  if (students.isError || students.data.status !== 200) {
    return (
      <Problem>
        <Trans>The students cannot be loaded. Reload the page.</Trans>
      </Problem>
    );
  }
  return <StartLessonForm examId={examId} papers={papers} students={students.data.data} />;
}

/** The body that opens the lesson: answering together, or a mock exam. */
function lessonOf(
  examId: number,
  studentIds: number[],
  control: Control,
  mock: MockExam | null,
  standard: number,
): NewLesson {
  if (mock === null) {
    return { exam_id: examId, student_ids: studentIds, control, answer_mode: AnswerMode.shared };
  }
  const minutes = mock.minutes === null ? null : Number(mock.minutes);
  return {
    exam_id: examId,
    student_ids: studentIds,
    control: Control.teacher,
    answer_mode: AnswerMode.individual,
    papers: mock.papers,
    minutes: minutes === standard ? null : minutes,
    pace: mock.teacherPaced ? Pace.teacher : Pace.student,
  };
}

/** The lesson's students and options, and the button that opens it. */
function StartLessonForm({
  examId,
  papers,
  students,
}: {
  examId: number;
  papers: PaperMinutes[];
  students: Student[];
}) {
  const [chosen, setChosen] = useState<Set<number>>(new Set());
  const [control, setControl] = useState<Control>("teacher");
  const [mockExam, setMockExam] = useState(false);
  const [mock, setMock] = useState<MockExam>(() => ({
    papers: papers.map((each) => each.paper),
    minutes: null,
    teacherPaced: false,
  }));
  const open = useOpenLessonAndJoin();
  const toggle = (id: number) => {
    const next = new Set(chosen);
    if (!next.delete(id)) {
      next.add(id);
    }
    setChosen(next);
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const standard = paperMinutes(papers, mock.papers);
    open.mutate({ data: lessonOf(examId, [...chosen], control, mockExam ? mock : null, standard) });
  };
  const ready = chosen.size > 0 && (!mockExam || mockExamReady(mock));
  const failed = open.isError || (open.data !== undefined && open.data.status !== 201);
  return (
    <form onSubmit={submit} className="rounded-lg border p-4">
      <fieldset className="flex flex-col gap-4">
        <legend className="mb-4 font-medium">
          <Trans>Start a lesson on this exam</Trans>
        </legend>
        <StudentChoice students={students} chosen={chosen} onToggle={toggle} />
        <LessonKind mockExam={mockExam} onMockExam={setMockExam} />
        {mockExam ? (
          <MockExamFields papers={papers} mock={mock} onChange={setMock} />
        ) : (
          <ControlOption control={control} onControl={setControl} />
        )}
        <div>
          <Button type="submit" disabled={!ready || open.isPending}>
            <Trans>Start the lesson</Trans>
          </Button>
        </div>
        {failed ? (
          <Problem>
            <Trans>The lesson could not be started.</Trans>
          </Problem>
        ) : null}
      </fieldset>
    </form>
  );
}

/** How the lesson runs: the class answers together, or a mock exam, each alone. */
function LessonKind({
  mockExam,
  onMockExam,
}: {
  mockExam: boolean;
  onMockExam: (mockExam: boolean) => void;
}) {
  const { t } = useLingui();
  return (
    <fieldset className="flex flex-col gap-2">
      <legend id="lesson-kind" className="mb-2 text-muted-foreground">
        <Trans>How the lesson runs</Trans>
      </legend>
      <RadioGroup
        aria-labelledby="lesson-kind"
        value={mockExam ? "mock" : "together"}
        onValueChange={(value) => onMockExam(value === "mock")}
      >
        <Label className="items-start leading-normal font-normal">
          <RadioGroupItem value="together" className="mt-1" />
          {t`Together: the class discusses one set of answers, no timer`}
        </Label>
        <Label className="items-start leading-normal font-normal">
          <RadioGroupItem value="mock" className="mt-1" />
          {t`Mock exam: each student sits the test alone, with the exam's time`}
        </Label>
      </RadioGroup>
    </fieldset>
  );
}

/** A checkbox per student; the ticked ones may join. */
function StudentChoice({
  students,
  chosen,
  onToggle,
}: {
  students: Student[];
  chosen: Set<number>;
  onToggle: (id: number) => void;
}) {
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-2 text-muted-foreground">
        <Trans>Students</Trans>
      </legend>
      <div className="flex flex-wrap gap-x-6 gap-y-2">
        {students.map((student) => (
          <Label key={student.id} className="font-normal">
            <Checkbox
              checked={chosen.has(student.id)}
              onCheckedChange={() => onToggle(student.id)}
            />
            {student.username}
          </Label>
        ))}
      </div>
    </fieldset>
  );
}

/** Whether students have control. */
function ControlOption({
  control,
  onControl,
}: {
  control: Control;
  onControl: (control: Control) => void;
}) {
  return (
    <Label className="font-normal leading-normal">
      <Checkbox
        checked={control === "everyone"}
        onCheckedChange={() => onControl(control === "everyone" ? "teacher" : "everyone")}
      />
      <Trans>Students may also switch sections, play and check</Trans>
    </Label>
  );
}
