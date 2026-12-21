/**
 * Times of a test: the server sends and takes RFC 3339 in UTC; the form's
 * `datetime-local` fields hold the browser's local time without a zone.
 */

/** Two digits, as `datetime-local` writes hours and days. */
function twoDigits(value: number): string {
  return String(value).padStart(2, "0");
}

/**
 * A moment as a `datetime-local` value in the browser's time zone, to the
 * minute: `2026-12-22T09:00`.
 *
 * @param date - The moment.
 * @returns The field's value.
 */
export function toLocalInput(date: Date): string {
  const day = `${date.getFullYear()}-${twoDigits(date.getMonth() + 1)}-${twoDigits(date.getDate())}`;
  return `${day}T${twoDigits(date.getHours())}:${twoDigits(date.getMinutes())}`;
}

/**
 * A `datetime-local` value as the server takes it, or `null` when the
 * field is empty or not a time.
 *
 * @param value - The field's value, read in the browser's time zone.
 * @returns RFC 3339 in UTC.
 */
export function fromLocalInput(value: string): string | null {
  const date = new Date(value);
  return value === "" || Number.isNaN(date.getTime()) ? null : date.toISOString();
}

/**
 * The window of a test in the interface language: "22 Dec, 09:00 – 11:00",
 * or both days when it spans more than one; the year only when it is not
 * this year's.
 *
 * @param opensAt - When it opens, RFC 3339.
 * @param closesAt - When it closes, RFC 3339.
 * @param locale - The interface language (`i18n.locale`).
 * @returns The two moments as one range.
 */
export function windowText(opensAt: string, closesAt: string, locale: string): string {
  const opens = new Date(opensAt);
  const closes = new Date(closesAt);
  const thisYear = opens.getFullYear() === new Date().getFullYear();
  // English as in the Cambridge exams the school teaches: day first.
  return new Intl.DateTimeFormat(locale === "en" ? "en-GB" : locale, {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
    ...(thisYear ? {} : { year: "numeric" }),
  }).formatRange(opens, closes);
}
