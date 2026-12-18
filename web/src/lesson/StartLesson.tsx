import { useNavigate } from "@tanstack/react-router";
import { type FormEvent, useState } from "react";
import {
  type AnswerMode,
  type Control,
  useListStudents,
  useOpenLesson,
} from "../api/generated/api.ts";

/**
 * The teacher opens a lesson on a published exam: the students who may
 * join, who has control, and whether the room answers together or each
 * student alone. Then the teacher goes to the room.
 */
export function StartLesson({ examId }: { examId: number }) {
  const students = useListStudents();
  const navigate = useNavigate();
  const [chosen, setChosen] = useState<Set<number>>(new Set());
  const [control, setControl] = useState<Control>("teacher");
  const [answerMode, setAnswerMode] = useState<AnswerMode>("shared");
  const open = useOpenLesson({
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
  if (students.isPending) {
    return <p>Loading the students…</p>;
  }
  if (students.isError || students.data.status !== 200) {
    return <p role="alert">The students cannot be loaded. Reload the page.</p>;
  }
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
    <form onSubmit={submit}>
      <fieldset>
        <legend>Start a lesson on this exam</legend>
        <p>
          {students.data.data.map((student) => (
            <label key={student.id} className="exam-option">
              <input
                type="checkbox"
                checked={chosen.has(student.id)}
                onChange={() => toggle(student.id)}
              />{" "}
              {student.username}
            </label>
          ))}
        </p>
        <p>
          <label>
            <input
              type="radio"
              checked={answerMode === "shared"}
              onChange={() => setAnswerMode("shared")}
            />{" "}
            Answer together
          </label>{" "}
          <label>
            <input
              type="radio"
              checked={answerMode === "individual"}
              onChange={() => setAnswerMode("individual")}
            />{" "}
            Each student answers alone, then check together
          </label>
        </p>
        <p>
          <label>
            <input
              type="checkbox"
              checked={control === "everyone"}
              onChange={() => setControl(control === "everyone" ? "teacher" : "everyone")}
            />{" "}
            Students may also switch sections, play and check
          </label>
        </p>
        <button type="submit" disabled={chosen.size === 0 || open.isPending}>
          Start the lesson
        </button>
        {failed ? <span role="alert"> The lesson could not be started.</span> : null}
      </fieldset>
    </form>
  );
}
