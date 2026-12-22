/**
 * Words in a text: runs of characters between spaces, as Cambridge counts.
 *
 * @param text - The student's text.
 * @returns How many words it has.
 */
export function countWords(text: string): number {
  return text.split(/\s+/u).filter(Boolean).length;
}
