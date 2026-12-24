import type { Assignment, AssignmentInput, ExamOption, Paper } from "../api/generated/api.ts";
import { fromLocalInput, toLocalInput } from "./times.ts";

/** Longest a test, or a student's extra time, may take, as the server checks it. */
export const MAX_MINUTES = 600;

/** How long a new test stays open unless the teacher changes it. */
const DEFAULT_OPEN_HOURS = 3;

/** A test as the form holds it while the teacher fills it in. */
export interface TestDraft {
  /** The title as typed. */
  title: string;
  /** The chosen exam, `null` before one is chosen. */
  examId: number | null;
  /** The chosen papers. */
  papers: Paper[];
  /** The minutes as typed; `null` keeps the exam's minutes of the papers. */
  minutes: string | null;
  /** When it opens, as a `datetime-local` value. */
  opensAt: string;
  /** When it closes, the same way. */
  closesAt: string;
  /** The chosen students with their extra minutes as typed, in the order chosen. */
  students: Map<number, string>;
}

/**
 * The form's start: the test as saved, or a new one open from now for a
 * few hours.
 *
 * @param test - The test to edit; `undefined` for a new one.
 * @param now - The moment a new test opens.
 * @returns The draft.
 */
export function draftOf(test: Assignment | undefined, now: Date): TestDraft {
  if (test === undefined) {
    const closes = new Date(now.getTime() + DEFAULT_OPEN_HOURS * 60 * 60 * 1000);
    return {
      title: "",
      examId: null,
      papers: [],
      minutes: null,
      opensAt: toLocalInput(now),
      closesAt: toLocalInput(closes),
      students: new Map(),
    };
  }
  return {
    title: test.title,
    examId: test.exam_id,
    papers: test.papers,
    minutes: test.minutes == null ? null : String(test.minutes),
    // An on-site test has no window; the form edits windows until it learns
    // the kind (step 5.1c).
    opensAt: toLocalInput(test.opens_at == null ? new Date() : new Date(test.opens_at)),
    closesAt: toLocalInput(test.closes_at == null ? new Date() : new Date(test.closes_at)),
    students: new Map(
      test.students.map((student) => [student.student_id, String(student.extra_minutes)]),
    ),
  };
}

/**
 * The exam's minutes of the chosen papers together: the Cambridge times
 * unless they were changed in the bank.
 *
 * @param exam - The chosen exam, if it is published.
 * @param papers - The chosen papers.
 * @returns The minutes, 0 without an exam.
 */
export function examMinutes(exam: ExamOption | undefined, papers: Paper[]): number {
  return (exam?.papers ?? [])
    .filter((paper) => papers.includes(paper.paper))
    .reduce((sum, paper) => sum + paper.minutes, 0);
}

/** Whether `text` is whole minutes from `least` to {@link MAX_MINUTES}. */
export function validMinutes(text: string, least: number): boolean {
  const minutes = Number(text);
  return (
    text.trim() !== "" && Number.isInteger(minutes) && minutes >= least && minutes <= MAX_MINUTES
  );
}

/** The first thing a draft lacks before it can be saved. */
export type DraftProblem =
  | "title"
  | "exam"
  | "papers"
  | "minutes"
  | "extra_minutes"
  | "times"
  | "order";

/**
 * What stops the draft from being saved, the first thing in the form's
 * order, or `null` when nothing does.
 *
 * @param draft - The form's state.
 * @returns The problem.
 */
export function problemOf(draft: TestDraft): DraftProblem | null {
  const opensAt = fromLocalInput(draft.opensAt);
  const closesAt = fromLocalInput(draft.closesAt);
  const problems: [boolean, DraftProblem][] = [
    [draft.title.trim() === "", "title"],
    [draft.examId === null, "exam"],
    [draft.papers.length === 0, "papers"],
    [draft.minutes !== null && !validMinutes(draft.minutes, 1), "minutes"],
    [opensAt === null || closesAt === null, "times"],
    [opensAt !== null && closesAt !== null && closesAt <= opensAt, "order"],
    [![...draft.students.values()].every((extra) => validMinutes(extra, 0)), "extra_minutes"],
  ];
  return problems.find(([found]) => found)?.[1] ?? null;
}

/**
 * The draft as the server takes it, or `null` while it has a problem
 * ({@link problemOf}).
 *
 * @param draft - The form's state.
 * @param standard - The exam's minutes of the chosen papers: typed minutes
 *   equal to them keep following the exam.
 * @returns The body of the save.
 */
export function inputOf(draft: TestDraft, standard: number): AssignmentInput | null {
  const opensAt = fromLocalInput(draft.opensAt);
  const closesAt = fromLocalInput(draft.closesAt);
  if (problemOf(draft) !== null || draft.examId === null || opensAt === null || closesAt === null) {
    return null;
  }
  const minutes = draft.minutes === null ? null : Number(draft.minutes);
  return {
    title: draft.title,
    exam_id: draft.examId,
    papers: draft.papers,
    minutes: minutes === standard ? null : minutes,
    opens_at: opensAt,
    closes_at: closesAt,
    students: [...draft.students].map(([id, extra]) => ({
      student_id: id,
      extra_minutes: Number(extra),
    })),
  };
}
