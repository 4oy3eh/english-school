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
function windowText(opensAt: string, closesAt: string, locale: string): string {
  const opens = new Date(opensAt);
  return momentFormat(opens, locale).formatRange(opens, new Date(closesAt));
}

/**
 * The format of a test's moments in the interface language: day, month and
 * time; the year only when `first` is not this year's.
 *
 * @param first - The first moment shown.
 * @param locale - The interface language (`i18n.locale`).
 * @returns The format.
 */
function momentFormat(first: Date, locale: string): Intl.DateTimeFormat {
  const thisYear = first.getFullYear() === new Date().getFullYear();
  // English as in the Cambridge exams the school teaches: day first.
  return new Intl.DateTimeFormat(locale === "en" ? "en-GB" : locale, {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
    ...(thisYear ? {} : { year: "numeric" }),
  });
}

/** When a test is sat: its window, or on site its start. */
export interface Schedule {
  /** RFC 3339; set in a window. */
  opens_at?: string | null;
  /** RFC 3339; set in a window. */
  closes_at?: string | null;
  /** RFC 3339; on site, once a start is set. */
  starts_at?: string | null;
}

/**
 * When a test is sat, in the interface language: its window, or the start
 * of an on-site test.
 *
 * @param schedule - The test's window or start.
 * @param locale - The interface language (`i18n.locale`).
 * @returns The text; `null` for an on-site test waiting for the teacher's start.
 */
export function scheduleText(schedule: Schedule, locale: string): string | null {
  const { opens_at: opensAt, closes_at: closesAt, starts_at: startsAt } = schedule;
  if (opensAt != null && closesAt != null) {
    return windowText(opensAt, closesAt, locale);
  }
  return startsAt == null ? null : momentText(new Date(startsAt), locale);
}

/**
 * A moment of a test in the interface language: "22 Dec, 09:00"; the year
 * only when it is not this year's.
 *
 * @param moment - The moment.
 * @param locale - The interface language (`i18n.locale`).
 * @returns The text.
 */
export function momentText(moment: Date, locale: string): string {
  return momentFormat(moment, locale).format(moment);
}
