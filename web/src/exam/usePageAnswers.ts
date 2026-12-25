import { useState } from "react";
import type { Answering } from "./ExamSection.tsx";

/**
 * Answers kept on the page, for a section shown without a lesson or a
 * test (the teacher's preview keeps one set for all its parts).
 */
export function usePageAnswers(): Answering {
  const [answers, setAnswers] = useState<ReadonlyMap<number, string>>(new Map());
  return {
    valueOf: (itemId) => answers.get(itemId) ?? "",
    onAnswer: (itemId, answer) => setAnswers((before) => new Map(before).set(itemId, answer)),
    disabled: false,
    openTasks: true,
  };
}
