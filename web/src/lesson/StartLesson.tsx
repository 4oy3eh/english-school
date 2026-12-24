import { Trans } from "@lingui/react/macro";
import { useNavigate } from "@tanstack/react-router";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import {
  AnswerMode,
  type Control,
  type Student,
  useListStudents,
  useOpenLesson,
} from "../api/generated/api.ts";
import { Problem } from "@/components/states/Problem";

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
 * join and who has control; the room answers together. The mock exam, each
 * student alone with the server timer, comes back here in step 5.1d. Then
 * the teacher goes to the room.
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
      data: { exam_id: examId, student_ids: [...chosen], control, answer_mode: AnswerMode.shared },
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
        <ControlOption control={control} onControl={setControl} />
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
