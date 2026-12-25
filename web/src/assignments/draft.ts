import {
  type Assignment,
  type AssignmentInput,
  type ExamOption,
  type Paper,
  TestKind,
} from "../api/generated/api.ts";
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
  /** In a window (each student starts when they like) or on site (everyone at once). */
  kind: TestKind;
  /** In a window: when it opens, as a `datetime-local` value. */
  opensAt: string;
  /** In a window: when it closes, the same way. */
  closesAt: string;
  /** On site: when everyone starts, the same way; empty until the teacher starts it. */
  startsAt: string;
  /**
   * The start as saved, RFC 3339 to the second ("Start now" is not on a
   * whole minute); sent back as it is while `startsAt` still shows it, so a
   * save does not move the start.
   */
  savedStart: string | null;
  /** The chosen students with their extra minutes as typed, in the order chosen. */
  students: Map<number, string>;
  /** In a window: the readable name of the students' link as typed; empty for the exam's level. */
  linkName: string;
}

/** Longest readable name of a link, as the server checks it. */
const MAX_LINK_NAME = 30;

/**
 * Whether `text` is a readable name of a link as the server takes it:
 * latin letters and digits in groups joined by single dashes, in any case,
 * or nothing.
 *
 * @param text - The name as typed.
 * @returns Whether the server takes it.
 */
function validLinkName(text: string): boolean {
  const name = text.trim();
  return name === "" || (name.length <= MAX_LINK_NAME && /^[a-z0-9]+(?:-[a-z0-9]+)*$/i.test(name));
}

/**
 * The form's start: the test as saved, or a new one in a window open from
 * now for a few hours. The kind not in use keeps those defaults, so a
 * switch of the kind shows sensible times.
 *
 * @param test - The test to edit; `undefined` for a new one.
 * @param now - The moment a new test opens.
 * @returns The draft.
 */
export function draftOf(test: Assignment | undefined, now: Date): TestDraft {
  if (test === undefined) {
    return {
      title: "",
      examId: null,
      papers: [],
      minutes: null,
      kind: TestKind.window,
      ...windowFrom(now),
      startsAt: "",
      savedStart: null,
      students: new Map(),
      linkName: "",
    };
  }
  const window = windowFrom(now);
  return {
    title: test.title,
    examId: test.exam_id,
    papers: test.papers,
    minutes: test.minutes == null ? null : String(test.minutes),
    kind: test.kind,
    opensAt: test.opens_at == null ? window.opensAt : toLocalInput(new Date(test.opens_at)),
    closesAt: test.closes_at == null ? window.closesAt : toLocalInput(new Date(test.closes_at)),
    startsAt: test.starts_at == null ? "" : toLocalInput(new Date(test.starts_at)),
    savedStart: test.starts_at ?? null,
    students: new Map(
      test.students.map((student) => [student.student_id, String(student.extra_minutes)]),
    ),
    linkName: test.link_name ?? "",
  };
}

/** A window from `now` for {@link DEFAULT_OPEN_HOURS}, as the form's fields hold it. */
function windowFrom(now: Date): Pick<TestDraft, "opensAt" | "closesAt"> {
  const closes = new Date(now.getTime() + DEFAULT_OPEN_HOURS * 60 * 60 * 1000);
  return { opensAt: toLocalInput(now), closesAt: toLocalInput(closes) };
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
  | "order"
  | "link_name";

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
  const inWindow = draft.kind === TestKind.window;
  const problems: [boolean, DraftProblem][] = [
    [draft.title.trim() === "", "title"],
    [draft.examId === null, "exam"],
    [draft.papers.length === 0, "papers"],
    [draft.minutes !== null && !validMinutes(draft.minutes, 1), "minutes"],
    [inWindow && (opensAt === null || closesAt === null), "times"],
    [inWindow && opensAt !== null && closesAt !== null && closesAt <= opensAt, "order"],
    [inWindow && !validLinkName(draft.linkName), "link_name"],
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
  if (problemOf(draft) !== null || draft.examId === null) {
    return null;
  }
  const minutes = draft.minutes === null ? null : Number(draft.minutes);
  const inWindow = draft.kind === TestKind.window;
  return {
    title: draft.title,
    exam_id: draft.examId,
    papers: draft.papers,
    minutes: minutes === standard ? null : minutes,
    kind: draft.kind,
    opens_at: inWindow ? fromLocalInput(draft.opensAt) : null,
    closes_at: inWindow ? fromLocalInput(draft.closesAt) : null,
    starts_at: inWindow ? null : startOf(draft),
    link_name: inWindow ? draft.linkName.trim() : null,
    students: [...draft.students].map(([id, extra]) => ({
      student_id: id,
      extra_minutes: Number(extra),
    })),
  };
}

/** The draft's start as the server takes it: the saved one while the field still shows it. */
function startOf(draft: TestDraft): string | null {
  const saved = draft.savedStart;
  if (saved !== null && draft.startsAt === toLocalInput(new Date(saved))) {
    return saved;
  }
  return fromLocalInput(draft.startsAt);
}
