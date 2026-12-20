import { type ExamSummary, Level, Status } from "../api/generated/api.ts";

/** How the bank is sorted. */
const BANK_SORTS = ["level", "year", "title"] as const;

/** One of {@link BANK_SORTS}. */
export type BankSort = (typeof BANK_SORTS)[number];

/** A year filter: a year, or `"none"` for exams without one. */
type YearFilter = number | "none";

/**
 * The bank's search, filters and sort, kept in the page address so the
 * back button and a shared link show the same list. A missing key is no
 * filter (and the level sort).
 */
export interface BankSearch {
  /** Words the title must contain, any case. */
  q?: string;
  /** Only this level. */
  level?: Level;
  /** Only this year, or only exams without a year. */
  year?: YearFilter;
  /** Only drafts or only published exams. */
  status?: Status;
  /** The order; the level sort when missing. */
  sort?: BankSort;
}

/** Cambridge order of the levels, from Starters up; the reasoning test last. */
const LEVEL_ORDER: readonly Level[] = Object.values(Level);

/**
 * Reads the bank's search from the address and drops what is not valid,
 * so a hand-edited link shows the whole bank instead of failing.
 *
 * @param raw - The parsed query string.
 * @returns The valid filters only.
 */
export function validateBankSearch(raw: Record<string, unknown>): BankSearch {
  const search: BankSearch = {};
  if (typeof raw.q === "string" && raw.q.trim() !== "") {
    search.q = raw.q;
  }
  if (LEVEL_ORDER.some((level) => level === raw.level)) {
    search.level = raw.level as Level;
  }
  if (raw.year === "none" || (typeof raw.year === "number" && Number.isInteger(raw.year))) {
    search.year = raw.year;
  }
  if (raw.status === Status.draft || raw.status === Status.published) {
    search.status = raw.status;
  }
  if (BANK_SORTS.some((sort) => sort === raw.sort) && raw.sort !== "level") {
    search.sort = raw.sort as BankSort;
  }
  return search;
}

/** Whether `exam` passes every filter of `search`. */
function matches(exam: ExamSummary, search: BankSearch, words: string[]): boolean {
  const title = exam.title.toLocaleLowerCase();
  return (
    words.every((word) => title.includes(word)) &&
    (search.level === undefined || exam.level === search.level) &&
    (search.status === undefined || exam.status === search.status) &&
    (search.year === undefined || (exam.year ?? "none") === search.year)
  );
}

/** Compares two exams for `sort`; ties fall back to level, then title. */
function compare(sort: BankSort, first: ExamSummary, second: ExamSummary): number {
  const byTitle = first.title.localeCompare(second.title);
  const byLevel = LEVEL_ORDER.indexOf(first.level) - LEVEL_ORDER.indexOf(second.level);
  // Newest first; exams without a year last.
  const byYear = (second.year ?? -1) - (first.year ?? -1);
  switch (sort) {
    case "level":
      return byLevel || byYear || byTitle;
    case "year":
      return byYear || byLevel || byTitle;
    case "title":
      return byTitle || byLevel;
  }
}

/**
 * The exams the search shows, in its order.
 *
 * @param exams - Every exam of the school.
 * @param search - The bank's search, filters and sort.
 * @returns The exams that pass the filters, sorted.
 */
export function applyBankSearch(exams: ExamSummary[], search: BankSearch): ExamSummary[] {
  const words = (search.q ?? "").toLocaleLowerCase().split(/\s+/u).filter(Boolean);
  return exams
    .filter((exam) => matches(exam, search, words))
    .sort((first, second) => compare(search.sort ?? "level", first, second));
}

/**
 * The years to filter by, newest first.
 *
 * @param exams - Every exam of the school.
 * @returns Each year once.
 */
export function yearsOf(exams: ExamSummary[]): number[] {
  const years = new Set(exams.flatMap((exam) => (exam.year == null ? [] : [exam.year])));
  return [...years].sort((first, second) => second - first);
}
