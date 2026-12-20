# web/src/cards

The teacher's card entry (step 1.3): a deck's cards as blocks, edited in
place, a new card typed by keyboard, and cards from a file after a preview.
`pages/TeacherCardsPage.tsx` shows them under the deck picker.

| File             | What it holds                                                                                                                                                                                                                                                                                                                                                         |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `DeckCards.tsx`  | `DeckCards`: the deck's cards, each saved when focus leaves a changed field ("Saved", or what went wrong), removed through an in-app dialog; under the last one the empty new card: word, Enter or Tab, translation, Enter or "Add card", then the next word.                                                                                                         |
| `CardFields.tsx` | `CardFields`: one card as a block, the word above the translation, each with a small label under its field; the same on a phone and a desktop. Screen readers hear the card's name first ("Card 3, Word"). `enterkeyhint` names the phone keyboard's Enter key; nothing is pinned to the keyboard (`docs/DECISIONS.md`, "Deck file format").                          |
| `CardImport.tsx` | `CardImport`: "Add cards from a file…" opens the file chooser (the browser's own file control is hidden: its words follow the browser's language, not the app's); the `.txt`, `.tsv` or `.csv` file is read in the browser, a preview of its cards and of the lines it could not read, and "Add N cards" or "Don't add"; nothing is sent before the teacher confirms. |
| `deckFile.ts`    | `parseDeckFile`: one card per line, the word and the translation separated by a tab (Quizlet's export, Anki's import); skips blank lines and Anki's `#` headers; `MAX_FILE_CARDS`, the server's limit per request.                                                                                                                                                    |
| `refresh.ts`     | `useRefreshDeck`: refetches a deck's cards and the deck list after a change.                                                                                                                                                                                                                                                                                          |

Covered by `web/e2e/cards.spec.ts` and by the "deck cards" and "cards
file preview" rows of `web/e2e/pages.spec.ts`.
