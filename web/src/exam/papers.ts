import type { Paper } from "../api/generated/api.ts";

/**
 * Cambridge's own names of the papers, as the exam prints them; exam
 * content, so never translated (docs/DESIGN.md).
 */
export const PAPER_NAMES: Record<Paper, string> = {
  reading_writing: "Reading & Writing",
  reading: "Reading",
  reading_use_of_english: "Reading & Use of English",
  writing: "Writing",
  listening: "Listening",
  iq: "IQ test",
};

/**
 * Minutes in the interface language: "60 min", "60 мин", "60 хв".
 *
 * @param minutes - Whole minutes.
 * @param locale - The interface language (`i18n.locale`).
 * @returns The number with the short unit.
 */
export function minutesText(minutes: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    style: "unit",
    unit: "minute",
    unitDisplay: "short",
  }).format(minutes);
}
