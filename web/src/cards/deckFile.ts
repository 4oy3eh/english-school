/**
 * Reads a deck file: plain text, one card per line, the word and the
 * translation separated by a tab (Quizlet's export, Anki's import;
 * docs/DECISIONS.md, "Deck file format").
 */

/** A card read from a line of the file. */
export interface FileCard {
  /** The word. */
  front: string;
  /** The translation. */
  back: string;
}

/** A line that is not a card: no tab, an empty side, or more than two sides. */
export interface UnreadLine {
  /** Its number in the file, from 1. */
  line: number;
  /** Its text as written. */
  text: string;
}

/** What a file holds. */
export interface DeckFile {
  /** The cards, in the file's order. */
  cards: FileCard[];
  /** The lines that could not be read as cards. */
  unread: UnreadLine[];
}

/** Most cards one request adds (`MAX_NEW_CARDS` on the server). */
export const MAX_FILE_CARDS = 1000;

/**
 * Splits the text into cards and unread lines. Blank lines and Anki's
 * header lines (`#separator:tab`) are skipped; empty fields at the end of a
 * line (Anki's unused fields) are ignored.
 */
export function parseDeckFile(text: string): DeckFile {
  const cards: FileCard[] = [];
  const unread: UnreadLine[] = [];
  const lines = text.replace(/^﻿/, "").split(/\r\n|\r|\n/);
  lines.forEach((raw, index) => {
    const trimmed = raw.trim();
    if (trimmed === "" || trimmed.startsWith("#")) {
      return;
    }
    const card = cardOf(raw);
    if (card) {
      cards.push(card);
    } else {
      unread.push({ line: index + 1, text: trimmed });
    }
  });
  return { cards, unread };
}

/** The card a line holds, or `null` when it is not exactly two sides. */
function cardOf(line: string): FileCard | null {
  const fields = line.split("\t").map((field) => field.trim());
  while (fields.length > 2 && fields.at(-1) === "") {
    fields.pop();
  }
  const [front, back] = fields;
  if (fields.length !== 2 || !front || !back) {
    return null;
  }
  return { front, back };
}
