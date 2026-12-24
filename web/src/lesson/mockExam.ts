/** The mock exam of the lesson form (step 5.1e): its settings and checks. */
import type { Paper, PaperMinutes } from "../api/generated/api.ts";
import { validMinutes } from "../assignments/draft.ts";

/** A mock exam's settings as the lesson form holds them. */
export interface MockExam {
  /** The papers sat. */
  papers: Paper[];
  /** The minutes as typed; `null` keeps the exam's minutes of the papers. */
  minutes: string | null;
  /** Whether the teacher leads the parts (students answer only in the part shown). */
  teacherPaced: boolean;
}

/** The exam's minutes of `papers` together. */
export function paperMinutes(all: PaperMinutes[], papers: Paper[]): number {
  return all
    .filter((each) => papers.includes(each.paper))
    .reduce((sum, each) => sum + each.minutes, 0);
}

/** Whether the mock exam can open: a paper chosen and the minutes valid. */
export function mockExamReady(mock: MockExam): boolean {
  return mock.papers.length > 0 && (mock.minutes === null || validMinutes(mock.minutes, 1));
}
