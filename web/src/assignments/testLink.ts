/** The first part of a test's link: a season and its year, such as `winter-2026`. */
const SEASON = /^(?:winter|spring|summer|autumn)-\d{4}$/;

/**
 * Whether `season` may start a test's link
 * (`/winter-2026/a2-0900-green-apple`); a path with any other first part
 * is a page that does not exist.
 *
 * @param season - The first part of the path.
 * @returns Whether it is a season and its year.
 */
export function isLinkSeason(season: string): boolean {
  return SEASON.test(season);
}
