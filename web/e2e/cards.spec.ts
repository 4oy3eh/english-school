// Card entry (step 1.3), at each viewport of the config: the teacher adds
// cards by keyboard, fixes a word, removes a card through the dialog, and
// adds cards from a file after its preview. Each test makes its own deck, so
// the viewports can run side by side.
import { type FileChooser, type Page, type TestInfo, expect, test } from "@playwright/test";
import { storageStateOf } from "./env.ts";

test.use({ storageState: storageStateOf("teacher") });

/** A card as the server takes it. */
interface NewCard {
  front: string;
  back: string;
}

/** A deck title no other test or viewport uses. */
function deckTitle(testInfo: TestInfo): string {
  return `${testInfo.title} (${testInfo.project.name})`;
}

/** Makes a deck with `cards` through the API, then opens it on the page. */
async function openNewDeck(page: Page, title: string, cards: NewCard[] = []): Promise<void> {
  const created = await page.request.post("/api/decks", { data: { title, student_ids: [] } });
  expect(created.status()).toBe(201);
  const { id } = (await created.json()) as { id: number };
  if (cards.length > 0) {
    const added = await page.request.post(`/api/decks/${id}/cards`, { data: { cards } });
    expect(added.status()).toBe(201);
  }
  await page.goto("/teacher/cards");
  await pickDeck(page, title);
}

/** Picks the deck in the deck picker and waits for its cards. */
async function pickDeck(page: Page, title: string): Promise<void> {
  await page.getByRole("combobox", { name: "Deck" }).click();
  await page.getByRole("option", { name: `${title} (` }).click();
  await expect(page.getByRole("heading", { level: 2, name: "Cards" })).toBeVisible();
}

/** Chooses `file` through the "Add cards from a file…" button. */
async function chooseFile(page: Page, file: Parameters<FileChooser["setFiles"]>[0]): Promise<void> {
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Add cards from a file…" }).click();
  await (await chooser).setFiles(file);
}

/** The word or translation field of a card block, by its name. */
function field(page: Page, card: string, side: "Word" | "Translation") {
  return page.getByRole("textbox", { name: `${card}, ${side}`, exact: true });
}

test("adds cards by keyboard: word, Enter or Tab, translation, Enter or the button", async ({
  page,
}, testInfo) => {
  await openNewDeck(page, deckTitle(testInfo));
  await expect(field(page, "New card", "Word")).toBeFocused();

  await page.keyboard.type("cat");
  await page.keyboard.press("Enter");
  await expect(field(page, "New card", "Translation")).toBeFocused();
  await page.keyboard.type("кіт");
  await page.keyboard.press("Enter");
  await expect(field(page, "Card 1", "Word")).toHaveValue("cat");
  await expect(field(page, "Card 1", "Translation")).toHaveValue("кіт");
  await expect(field(page, "New card", "Word")).toBeFocused();
  await expect(field(page, "New card", "Word")).toHaveValue("");

  await page.keyboard.type("dog");
  await page.keyboard.press("Tab");
  await page.keyboard.type("пес");
  await page.getByRole("button", { name: "Add card", exact: true }).click();
  await expect(field(page, "Card 2", "Word")).toHaveValue("dog");

  // An empty card is not sent: the button leads to the missing word.
  await page.getByRole("button", { name: "Add card", exact: true }).click();
  await expect(field(page, "New card", "Word")).toBeFocused();
  await expect(field(page, "Card 3", "Word")).toHaveCount(0);
});

test("fixes a word in a deck and removes a card", async ({ page }, testInfo) => {
  const title = deckTitle(testInfo);
  await openNewDeck(page, title, [
    { front: "cat", back: "кіт" },
    { front: "dgo", back: "пес" },
  ]);

  await field(page, "Card 2", "Word").fill("dog");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
  await page.reload();
  await pickDeck(page, title);
  await expect(field(page, "Card 2", "Word")).toHaveValue("dog");

  await page.getByRole("button", { name: "Remove the card “cat”" }).click();
  const dialog = page.getByRole("alertdialog", { name: "Remove the card “cat”?" });
  await dialog.getByRole("button", { name: "Remove the card" }).click();
  await expect(field(page, "Card 1", "Word")).toHaveValue("dog");
  await expect(field(page, "Card 2", "Word")).toHaveCount(0);
});

test("a long translation grows its field and stays one line", async ({ page }, testInfo) => {
  await openNewDeck(page, deckTitle(testInfo), [{ front: "to drizzle", back: "мрячити" }]);
  const word = field(page, "Card 1", "Word");
  const translation = field(page, "Card 1", "Translation");
  const wordBox = await word.boundingBox();
  expect(Math.round((await translation.boundingBox())?.height ?? 0)).toBe(
    Math.round(wordBox?.height ?? -1),
  );

  // On a phone and on a desktop alike, this wraps to more than one line.
  const long = "мрячити, накрапати (про дрібний дощ, що ледь падає рано вранці над рікою)".repeat(
    2,
  );
  await translation.fill(`${long}\nсіяти`);
  await expect(translation).toHaveValue(`${long} сіяти`);
  expect((await translation.boundingBox())?.height ?? 0).toBeGreaterThan(
    (wordBox?.height ?? 0) * 1.5,
  );
});

test("adds cards from a file only after the preview", async ({ page }, testInfo) => {
  await openNewDeck(page, deckTitle(testInfo));
  const file = {
    name: "words.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("﻿#separator:tab\r\ncat\tкіт\r\nno tab here\r\n\r\ndog\tпес\t\r\n"),
  };

  await chooseFile(page, file);
  const preview = page.getByRole("region", { name: "New cards from “words.txt”" });
  await expect(preview.getByText("Line 3: no tab here")).toBeVisible();
  await preview.getByRole("button", { name: "Don’t add" }).click();
  await expect(preview).toHaveCount(0);
  await expect(field(page, "Card 1", "Word")).toHaveCount(0);

  await chooseFile(page, file);
  await preview.getByRole("button", { name: "Add 2 cards" }).click();
  await expect(preview).toHaveCount(0);
  await expect(field(page, "Card 1", "Word")).toHaveValue("cat");
  await expect(field(page, "Card 2", "Translation")).toHaveValue("пес");
});
