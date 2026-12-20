import { Trans } from "@lingui/react/macro";
import { useNavigate } from "@tanstack/react-router";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import {
  type AnswerMode,
  type Control,
  type Student,
  useListStudents,
  useOpenLesson,
} from "../api/generated/api.ts";
import { Problem } from "../pages/ServerProblem.tsx";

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
 * join, who has control, and whether the room answers together or each
 * student alone. Then the teacher goes to the room.
 */
export function StartLesson({ examId }: { examId: number }) {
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
  return <StartLessonForm examId={examId} students={students.data.data} />;
}

/** The lesson's students and options, and the button that opens it. */
function StartLessonForm({ examId, students }: { examId: number; students: Student[] }) {
  const [chosen, setChosen] = useState<Set<number>>(new Set());
  const [control, setControl] = useState<Control>("teacher");
  const [answerMode, setAnswerMode] = useState<AnswerMode>("shared");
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
    open.mutate({
      data: { exam_id: examId, student_ids: [...chosen], control, answer_mode: answerMode },
    });
  };
  const failed = open.isError || (open.data !== undefined && open.data.status !== 201);
  return (
    <form onSubmit={submit} className="rounded-lg border p-4">
      <fieldset className="flex flex-col gap-4">
        <legend className="mb-4 font-medium">
          <Trans>Start a lesson on this exam</Trans>
        </legend>
        <StudentChoice students={students} chosen={chosen} onToggle={toggle} />
        <LessonOptions
          answerMode={answerMode}
          onAnswerMode={setAnswerMode}
          control={control}
          onControl={setControl}
        />
        <div>
          <Button type="submit" disabled={chosen.size === 0 || open.isPending}>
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
    <div role="group" aria-labelledby="lesson-students" className="flex flex-col gap-2">
      <p id="lesson-students" className="text-muted-foreground">
        <Trans>Students</Trans>
      </p>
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
    </div>
  );
}

/** Whether the room answers together, and whether students have control. */
function LessonOptions({
  answerMode,
  onAnswerMode,
  control,
  onControl,
}: {
  answerMode: AnswerMode;
  onAnswerMode: (mode: AnswerMode) => void;
  control: Control;
  onControl: (control: Control) => void;
}) {
  return (
    <>
      <div className="flex flex-col gap-2">
        <p id="lesson-answer-mode" className="text-muted-foreground">
          <Trans>Answers</Trans>
        </p>
        <RadioGroup
          aria-labelledby="lesson-answer-mode"
          value={answerMode}
          onValueChange={(mode) => onAnswerMode(mode === "individual" ? "individual" : "shared")}
        >
          <Label className="font-normal leading-normal">
            <RadioGroupItem value="shared" />
            <Trans>Answer together</Trans>
          </Label>
          <Label className="font-normal leading-normal">
            <RadioGroupItem value="individual" />
            <Trans>Each student answers alone, then check together</Trans>
          </Label>
        </RadioGroup>
      </div>
      <Label className="font-normal leading-normal">
        <Checkbox
          checked={control === "everyone"}
          onCheckedChange={() => onControl(control === "everyone" ? "teacher" : "everyone")}
        />
        <Trans>Students may also switch sections, play and check</Trans>
      </Label>
    </>
  );
}
