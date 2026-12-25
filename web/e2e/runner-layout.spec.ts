// The runner's layouts on the made-up Movers exam (movers.ts), at each
// viewport: the strip of parts over and under a part, a picture beside the
// questions that a tap enlarges, a form's gap inside its line, a word pool
// struck through once per question that chose it ("Rule icy"), gaps
// answered inside the text in sync with the questions under it, a second
// task under the same story, and a writing task's picture.
import { type Browser, type Page, expect } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { createStudent, logInAs, nameOf } from "./accounts.ts";
import { axeViolations } from "./axe.ts";
import { readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/** Password of the accounts these tests make, new for each run. */
const PASSWORD = randomUUID();

/** An hour, in milliseconds. */
const HOUR_MS = 60 * 60 * 1000;

/** Gives the Movers exam's two papers to a new student; logs them in and starts it. */
async function startMovers(page: Page, browser: Browser, name: string): Promise<Page> {
  const username = nameOf(name, test.info());
  const title = nameOf(`Layout ${name}`, test.info());
  const studentId = await createStudent(page, username, PASSWORD);
  const now = Date.now();
  const response = await page.request.post("/api/assignments", {
    data: {
      title,
      exam_id: readSeed().moversId,
      papers: ["listening", "reading_writing"],
      minutes: 30,
      opens_at: new Date(now - HOUR_MS).toISOString(),
      closes_at: new Date(now + 3 * HOUR_MS).toISOString(),
      students: [{ student_id: studentId, extra_minutes: 0 }],
    },
  });
  expect(response.status(), `give ${title}`).toBe(201);
  const student = await logInAs(browser, username, PASSWORD);
  await expect(student.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  await student.getByRole("link", { name: "My tests" }).click();
  await student
    .getByRole("listitem")
    .filter({ hasText: title })
    .getByRole("button", { name: "Start" })
    .click();
  await student.getByRole("button", { name: "Start the test" }).click();
  await expect(student.getByRole("heading", { level: 1, name: title })).toBeVisible();
  return student;
}

/** The strip of parts over the part, with the current part's questions. */
function navigator(page: Page) {
  return page.getByRole("navigation", { name: "Parts and questions" });
}

/** Opens a screen by its square ("RW1") and waits for its part's heading. */
async function openSquare(page: Page, code: string, heading: string): Promise<void> {
  await navigator(page)
    .getByRole("button", { name: new RegExp(`^${code},`) })
    .click();
  await expect(page.getByRole("heading", { level: 2, name: heading }).first()).toBeVisible();
}

/**
 * Waits for the page's finite animations and transitions to end: a check
 * mid-fade measures half-mixed colours (a square turning current, a
 * chooser fading out), not the ones the student reads.
 */
async function animationsDone(page: Page): Promise<void> {
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((animation) => animation.effect?.getComputedTiming().endTime !== Infinity)
        .map((animation) => animation.finished.catch(() => undefined)),
    ),
  );
}

/** Checks the page as shown, once it is still: no sideways scroll, axe and Impeccable clean. */
async function expectClean(page: Page, cdpPort: number, what: string): Promise<void> {
  await animationsDone(page);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow, `${what}: pixels of sideways scroll`).toBe(0);
  expect(await axeViolations(page), `${what}: axe violations`).toEqual([]);
  expect(await impeccableFindings(page, cdpPort), `${what}: Impeccable findings`).toEqual([]);
}

test("the strip of parts, a picture beside the questions and a gap in its line", async ({
  page,
  browser,
  cdpPort,
}) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, browser, "strip");
  const strip = navigator(student);
  await expect(strip.getByText("Listening", { exact: true })).toBeVisible();
  await expect(strip.getByText("Reading & Writing", { exact: true })).toBeVisible();
  // Part 3's second task shares its square: it sits under the same story.
  for (const code of ["L1", "L2", "L3", "RW1", "RW3", "RW4", "RW6"]) {
    await expect(strip.getByRole("button", { name: new RegExp(`^${code},`) })).toBeVisible();
  }
  await expect(strip.getByRole("button", { name: /^L1,/ })).toHaveAttribute("aria-current", "step");

  const enlarge = student.getByRole("button", { name: "Enlarge the picture" });
  const shape = await enlarge.locator("img").evaluate((image: HTMLImageElement) => ({
    natural: image.naturalWidth / image.naturalHeight,
    shown: image.clientWidth / image.clientHeight,
    contained: getComputedStyle(image).objectFit === "contain",
  }));
  // Either its box has the picture's shape, or the picture is fitted inside it.
  expect(
    shape.contained || Math.abs(shape.shown - shape.natural) < 0.02,
    "the picture keeps its shape",
  ).toBe(true);
  await expectClean(student, cdpPort, "a picture beside the questions");

  await enlarge.click();
  const enlarged = student.getByRole("dialog", { name: "The picture, enlarged" });
  await expect(enlarged).toBeVisible();
  await expectClean(student, cdpPort, "the enlarged picture");
  await enlarged.getByRole("button", { name: "Close the picture" }).click();
  await expect(enlarged).toBeHidden();
  await expect(enlarge).toBeFocused();
  await enlarge.click();
  await student.keyboard.press("Escape");
  await expect(enlarged).toBeHidden();

  await student.getByRole("button", { name: "Next part" }).click();
  const field = student.getByRole("textbox", { name: "Name of farm: Sunny ___" });
  const label = student.getByText("Name of farm: Sunny");
  const [fieldBox, labelBox] = [await field.boundingBox(), await label.boundingBox()];
  // The field sits on the label's line, not under it.
  expect(fieldBox && labelBox && fieldBox.y < labelBox.y + labelBox.height).toBe(true);

  // Typing slowly (a save after each key) moves nothing on the page, not even
  // for a moment: every change to the page is checked for a moved heading.
  await field.focus();
  await student.evaluate(() => {
    const heading = [...document.querySelectorAll("h2")].find(
      (element) => element.textContent === "Listening Part 2",
    );
    const topOf = (): number => (heading?.getBoundingClientRect().top ?? 0) + window.scrollY;
    const flags = window as unknown as { moved: boolean };
    const start = topOf();
    flags.moved = false;
    new MutationObserver(() => {
      flags.moved ||= topOf() !== start;
    }).observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      characterData: true,
    });
  });
  for (const key of ["H", "i"]) {
    const saved = student.waitForResponse((answer) => answer.url().includes("/answers/"));
    await field.press(key);
    await saved;
  }
  await expect(student.getByText("Saved", { exact: true })).toBeVisible();
  expect(
    await student.evaluate(() => (window as unknown as { moved: boolean }).moved),
    "typing moves nothing",
  ).toBe(false);

  // A question's own picture is as large as the pool's pictures it is matched with.
  await student.getByRole("button", { name: "Next part" }).click();
  await expect(student.getByText("her cousin")).toBeVisible();
  const widths = await student
    .getByRole("button", { name: "Enlarge the picture" })
    .locator("img")
    .evaluateAll((images) => images.map((image) => image.getBoundingClientRect().width));
  expect(widths.length, "three pool pictures and the question's").toBe(4);
  expect(Math.max(...widths) - Math.min(...widths), "one width for all").toBeLessThan(1);
  await expectClean(student, cdpPort, "a question's picture beside a picture pool");
});

test("a word pool is struck through once per question that chose it", async ({
  page,
  browser,
  cdpPort,
}) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, browser, "icy");
  await openSquare(student, "RW1", "Reading & Writing Part 1");
  const pool = student.getByRole("region", { name: "Choose from" });
  const kite = pool.getByRole("listitem").filter({ hasText: "a kite" });
  await expect(kite.locator("[data-uses]")).toHaveAttribute("data-uses", "0");

  const pick = async (question: string, option: RegExp) => {
    await student.getByRole("combobox", { name: question }).click();
    await student.getByRole("option", { name: option }).click();
  };
  await pick("It flies in the wind.", /^A/);
  await expect(kite.locator("[data-uses]")).toHaveAttribute("data-uses", "1");
  await expect(kite).toContainText("(chosen once)");
  await pick("You walk over a river on it.", /^A/);
  await expect(kite.locator("[data-uses]")).toHaveAttribute("data-uses", "2");
  await expect(kite).toContainText("(chosen 2 times)");
  await expectClean(student, cdpPort, "a struck-through pool");
  // Taking an answer back takes a line away.
  await pick("You walk over a river on it.", /^–$/);
  await expect(kite.locator("[data-uses]")).toHaveAttribute("data-uses", "1");
});

test("a gap answered in the text shows in the question under it, and back", async ({
  page,
  browser,
  cdpPort,
}) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, browser, "gaps");
  await openSquare(student, "RW4", "Reading & Writing Part 4");
  await student.getByRole("button", { name: "(1) no answer" }).click();
  const chooser = student.getByRole("dialog", { name: "Gap 1" });
  await expect(chooser).toBeVisible();
  await animationsDone(student);
  // axe only: the detector's own connection takes the focus, which closes the chooser.
  expect(await axeViolations(student), "a gap's chooser: axe violations").toEqual([]);
  // The options may come shuffled: the word, not its letter.
  await chooser.getByRole("button", { name: /^[A-C] on$/ }).click();
  await expect(chooser).toBeHidden();
  await expect(student.getByRole("button", { name: "(1) on" })).toBeVisible();
  const first = student.locator("li").filter({ hasText: "Choose the word for gap 1." });
  await expect(first.getByRole("radio", { name: /on/ })).toBeChecked();
  await first.getByRole("radio", { name: /at/ }).click();
  await expect(student.getByRole("button", { name: "(1) at" })).toBeVisible();

  // Part 3: the pool's gaps strike their word through; the second task is under the story.
  await openSquare(student, "RW3", "Reading & Writing Part 3");
  await expect(student.getByText("Now choose the best name for the story.")).toBeVisible();
  await expect(student.getByRole("radio", { name: /Songs at bedtime/ })).toBeVisible();
  await student.getByRole("button", { name: "(1) no answer" }).click();
  const poolChooser = student.getByRole("dialog", { name: "Gap 1" });
  await poolChooser.getByRole("button", { name: /^A/ }).click();
  // Closed and gone, past its fade-out, before the page is checked.
  await expect(poolChooser).toHaveCount(0);
  await expect(student.getByRole("button", { name: "(1) station" })).toBeVisible();
  const station = student
    .getByRole("region", { name: "Choose from" })
    .getByRole("listitem")
    .filter({ hasText: "station" });
  await expect(station.locator("[data-uses]")).toHaveAttribute("data-uses", "1");
  await expect(student.getByRole("combobox", { name: "Gap 1" })).toContainText("A");
  await expectClean(student, cdpPort, "a story with a pool and a second task");
});

test("a writing task shows its picture beside it", async ({ page, browser, cdpPort }) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, browser, "writing");
  await openSquare(student, "RW6", "Reading & Writing Part 6");
  await expect(student.getByRole("button", { name: "Enlarge the picture" })).toBeVisible();
  await expect(student.getByRole("textbox", { name: "What is in the picture?" })).toBeVisible();
  await expectClean(student, cdpPort, "a writing task with a picture");
});
