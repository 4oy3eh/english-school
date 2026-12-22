/**
 * A short date in the interface language: "12 Dec", "12 груд.", "12 дек.";
 * the year only when it is not this year's.
 *
 * @param date - The moment to show, in the browser's time zone.
 * @param locale - The interface language (`i18n.locale`).
 * @returns The day and the short month, and the year if it differs from now.
 */
export function shortDate(date: Date, locale: string): string {
  const thisYear = date.getFullYear() === new Date().getFullYear();
  // English as in the Cambridge exams the school teaches: day first.
  return new Intl.DateTimeFormat(locale === "en" ? "en-GB" : locale, {
    day: "numeric",
    month: "short",
    ...(thisYear ? {} : { year: "numeric" }),
  }).format(date);
}

/**
 * A full date in the interface language: "22 December 2026",
 * "22 грудня 2026 р.", "22 декабря 2026 г.".
 *
 * @param date - The moment to show, in the browser's time zone.
 * @param locale - The interface language (`i18n.locale`).
 * @returns The day, the month in words and the year.
 */
export function longDate(date: Date, locale: string): string {
  return new Intl.DateTimeFormat(locale === "en" ? "en-GB" : locale, { dateStyle: "long" }).format(
    date,
  );
}
