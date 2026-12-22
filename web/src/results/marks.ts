import type { SkillMarks, StudentResult } from "../api/generated/api.ts";

/** Marks given and the maximum over `skills`; `undefined` when there are none yet. */
export function totalOf(skills: SkillMarks[]): { awarded: number; max: number } | undefined {
  if (skills.length === 0) {
    return undefined;
  }
  return skills.reduce(
    (sum, skill) => ({ awarded: sum.awarded + skill.awarded, max: sum.max + skill.max }),
    { awarded: 0, max: 0 },
  );
}

/** Marks in the interface language, to one decimal: "7", "7,5". */
export function marksText(marks: number, locale: string): string {
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(marks);
}

/** `awarded` of `max` as a whole percentage in the interface language: "58 %". */
export function percentText(awarded: number, max: number, locale: string): string {
  return new Intl.NumberFormat(locale, { style: "percent", maximumFractionDigits: 0 }).format(
    max > 0 ? awarded / max : 0,
  );
}

/** The work that waits for the teacher first, then the rest in the server's order (by username). */
export function waitingFirst(results: StudentResult[]): StudentResult[] {
  return [...results].sort(
    (first, second) => Number(second.state === "waiting") - Number(first.state === "waiting"),
  );
}
