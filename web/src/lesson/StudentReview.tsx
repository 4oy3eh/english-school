import { Trans } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { type Exam, type RoomView, getLessonExamQueryKey } from "../api/generated/api.ts";
import { type Answering, ExamSection } from "../exam/ExamSection.tsx";

/**
 * A student's part of checking a mock exam together (step 5.1g): the part
 * the teacher shows, with the student's own answers and, once the teacher
 * showed its answers, the right ones. The lesson's exam is read again at
 * each check: only then does it carry the checked part's questions and keys.
 */
export function StudentReview({ exam, room }: { exam: Exam; room: RoomView }) {
  const queryClient = useQueryClient();
  const checked = room.checked_sections.length;
  useEffect(() => {
    void queryClient.invalidateQueries({ queryKey: getLessonExamQueryKey(room.lesson_id) });
  }, [queryClient, room.lesson_id, checked]);
  const section = exam.sections[room.section_index];
  const shown = section !== undefined && room.checked_sections.includes(section.id);
  const answering: Answering = {
    valueOf: (itemId) =>
      room.answers.find((answer) => answer.item_id === itemId && answer.user_id === room.you)
        ?.answer ?? "",
    onAnswer: () => undefined,
    disabled: true,
    openTasks: false,
    readOnly: true,
  };
  return (
    <div className="flex flex-col gap-6">
      <h1 className="text-2xl font-semibold">
        <Trans>Checking together</Trans>
      </h1>
      {section !== undefined && shown && section.items.length > 0 ? (
        <ExamSection
          key={section.id}
          examId={exam.id}
          section={section}
          showAnswers
          answering={answering}
        />
      ) : (
        <p className="text-muted-foreground">
          <Trans>Your teacher shows the answers part by part. Wait for the next part.</Trans>
        </p>
      )}
    </div>
  );
}
