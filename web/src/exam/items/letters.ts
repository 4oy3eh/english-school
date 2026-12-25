/** Code point of A, the letter of the first option shown. */
const LETTER_A = 0x41;

/** The letter of the option shown at `place` (0 is A). */
export function letterAt(place: number): string {
  return String.fromCodePoint(LETTER_A + place);
}
