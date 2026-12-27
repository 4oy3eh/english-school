// The teacher's exam preview shows every item type as students see it,
// with the answer key, under the runner's strip of parts: each section of the made-up exam renders, fits the
// width and passes axe and Impeccable; the new fields work (a word count,
// a pool letter that fits once, the key word's limits, marking a row); a
// picture is coloured and drawn on in its window.
import { type Page, expect } from "@playwright/test";
import { animationsDone, axeViolations } from "./axe.ts";
import { readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/** The sections of the made-up exam. */
const SECTIONS = [
  "Reading Part 1",
  "Reading Part 2",
  "Listening Part 1",
  "Writing Part 1",
  "Reading Part 5",
  "Listening Part 4",
  "Listening Part 5",
  "Reasoning",
];

/** The strip of parts over the part shown, as the runner has it. */
function partNav(page: Page) {
  return page.getByRole("navigation", { name: "Parts and questions" });
}

/** Opens the preview of the seeded exam. */
async function openPreview(page: Page): Promise<void> {
  await page.goto(`/teacher/exams/${readSeed().examId}`);
  await expect(partNav(page)).toBeVisible();
}

/** Shows the section `title` through its square ("R1, Reading Part 1: …") and waits for its heading. */
async function openSection(page: Page, title: string): Promise<void> {
  await partNav(page)
    .getByRole("button", { name: new RegExp(`^[A-Z]+[\\d.]*, ${title}:`, "u") })
    .click();
  await expect(page.getByRole("heading", { level: 2, name: title, exact: true })).toBeVisible();
}

test("the preview shows the runner's strip of parts, not a list beside the part", async ({
  page,
}) => {
  await openPreview(page);
  await expect(page.getByRole("navigation", { name: "Sections" })).toHaveCount(0);
  const nav = partNav(page);
  for (const paper of ["Reading & Writing", "Listening"]) {
    await expect(nav.getByText(paper, { exact: true }).first()).toBeVisible();
  }
  const first = nav.getByRole("button", { name: /^R1[.\d]*, Reading Part 1:/u });
  await expect(first).toHaveAttribute("aria-current", "step");
  await expect(nav.getByRole("button", { name: "Question 1, not answered" })).toBeVisible();
  // The same strip again at the foot of the part.
  await expect(page.getByRole("button", { name: /^R1[.\d]*, Reading Part 1:/u })).toHaveCount(2);

  await openSection(page, "Listening Part 1");
  await expect(nav.getByRole("button", { name: /^L1[.\d]*, Listening Part 1:/u })).toHaveAttribute(
    "aria-current",
    "step",
  );
});

// One test per section, each in the default 30 s: the detector takes about
// 5.5 s a section (a process of its own, outside the trace), so eight in one
// test took 53 s alone and ran past 120 s under the gate's load.
for (const title of SECTIONS) {
  test(`${title} renders, fits the width, passes axe and Impeccable`, async ({ page, cdpPort }) => {
    await openPreview(page);
    await openSection(page, title);
    // The square turning current fades; axe reads the colours once it is still.
    await animationsDone(page);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow, "pixels of sideways scroll").toBe(0);
    expect(await axeViolations(page), "axe violations").toEqual([]);
    expect(await impeccableFindings(page, cdpPort), "Impeccable findings").toEqual([]);
  });
}

test("a writing task counts the words typed", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Writing Part 1");
  await expect(page.getByText("Choose one of the tasks in this part.")).toBeVisible();
  await page.getByRole("textbox", { name: "Write 25 words." }).fill("Dear Ann, see you soon.");
  await expect(page.getByText("5 words", { exact: true })).toBeVisible();
  await expect(page.getByText("Marking guide: Mentions the day.")).toBeVisible();
});

test("a pool letter is struck through once per question that chose it", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Listening Part 4");
  const pool = page.getByRole("region", { name: "Choose from" });
  await page.getByRole("combobox", { name: "Ann talks about" }).click();
  await page.getByRole("option", { name: "A", exact: true }).click();
  await expect(pool.getByText("(chosen once)")).toBeAttached();
  // "Rule icy": a taken letter can be chosen again, and is struck through again.
  await page.getByRole("combobox", { name: "Ben talks about" }).click();
  await page.getByRole("option", { name: "A (chosen once)" }).click();
  await expect(pool.getByText("(chosen 2 times)")).toBeAttached();
});

test("a key word transformation shows its limits and its halves", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Reading Part 5");
  await expect(page.getByText("Use of English", { exact: true })).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Missing words" })).toBeVisible();
  await expect(
    page.getByText("Use between 2 and 5 words, including the word given."),
  ).toBeVisible();
  await expect(page.getByText("it is / it's | a good idea")).toBeVisible();
  await expect(page.getByText("Use no more than 1 word.")).toBeVisible();
  await expect(page.getByText("Partly right, 1 mark:")).toBeVisible();
});

test("a row is marked and unmarked", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Reasoning");
  const row = page.getByRole("checkbox", { name: "3874 — 3847" });
  await row.click();
  await expect(row).toBeChecked();
  await row.click();
  await expect(row).not.toBeChecked();
  await expect(page.getByText("mark it", { exact: true })).toBeVisible();
});

/** Draws a stroke across the middle of the picture in the open window. */
async function drawStroke(page: Page): Promise<void> {
  const box = await page.getByRole("dialog").locator("img").boundingBox();
  if (!box) {
    throw new Error("the picture of the drawing window has no box");
  }
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x - 40, y);
  await page.mouse.down();
  await page.mouse.move(x, y + 20, { steps: 5 });
  await page.mouse.move(x + 40, y, { steps: 5 });
  await page.mouse.up();
}

test("a picture is coloured, and closing with changes asks first", async ({ page, cdpPort }) => {
  test.setTimeout(60_000);
  await openPreview(page);
  await openSection(page, "Listening Part 5");
  await page.getByRole("button", { name: "Colour the picture" }).click();
  const window = page.getByRole("dialog", { name: "Colour the ball." });
  await expect(window.getByRole("button", { name: "blue" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await window.getByRole("button", { name: "red" }).click();
  await expect(window.getByRole("button", { name: "red" })).toHaveAttribute("aria-pressed", "true");
  expect(await axeViolations(page), "drawing window: axe violations").toEqual([]);
  expect(await impeccableFindings(page, cdpPort), "drawing window: Impeccable").toEqual([]);
  await drawStroke(page);
  await window.getByRole("button", { name: "Done" }).click();
  await expect(window).toBeHidden();
  const picture = page.getByRole("button", { name: "Change your colouring" });
  await expect(picture.locator("[data-strokes] path")).toHaveCount(1);

  await picture.click();
  await window.getByRole("button", { name: "Undo" }).click();
  await window.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "Keep drawing" }).click();
  await expect(window).toBeVisible();
  await window.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "Close without them" }).click();
  await expect(window).toBeHidden();
  await expect(picture.locator("[data-strokes] path")).toHaveCount(1);
  await expect(page.getByText("Answer: The ball is red.")).toBeVisible();
});

test("on a phone the colouring window gives the picture its width", async ({ page, viewport }) => {
  test.skip((viewport?.width ?? 0) >= 768, "Runs once, at a phone's width");
  // An iPhone 12 Pro's screen.
  await page.setViewportSize({ width: 390, height: 844 });
  await openPreview(page);
  await openSection(page, "Listening Part 5");
  await page.getByRole("button", { name: "Colour the picture" }).click();
  const window = page.getByRole("dialog", { name: "Colour the ball." });
  const picture = window.locator("img");
  await expect(picture).toBeVisible();
  const box = await picture.boundingBox();
  const width = await page.evaluate(() => document.documentElement.clientWidth);
  expect(box?.width ?? 0, "the picture's share of the screen's width").toBeGreaterThanOrEqual(
    0.9 * width,
  );
  // The colours stay one row (scrolling sideways), with their names for screen readers.
  const brushes = window.getByRole("button", { name: /^(blue|red|Eraser)$/u });
  const tops = await brushes.evaluateAll((buttons) =>
    buttons.map((button) => Math.round(button.getBoundingClientRect().top)),
  );
  expect(new Set(tops).size, "one row of colours").toBe(1);

  // A tap lands in the picture's own pixels, whatever its size on the screen.
  if (box === null) {
    throw new Error("the colouring picture has no box");
  }
  await page.mouse.move(box.x + box.width / 4, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 5 });
  await page.mouse.up();
  const [start, natural] = await Promise.all([
    window.locator("[data-strokes] path").first().getAttribute("d"),
    picture.evaluate((image: HTMLImageElement) => ({
      w: image.naturalWidth,
      h: image.naturalHeight,
    })),
  ]);
  const [x, y] = (start ?? "").match(/-?\d+(?:\.\d+)?/gu)?.map(Number) ?? [];
  expect(Math.abs((x ?? 0) - natural.w / 4), "x in the picture's pixels").toBeLessThan(
    natural.w * 0.03,
  );
  expect(Math.abs((y ?? 0) - natural.h / 2), "y in the picture's pixels").toBeLessThan(
    natural.h * 0.03,
  );
});

test("a drawing is drawn with a pen, and the key shows on the picture", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Reasoning");
  await expect(page.getByRole("img", { name: "The answer drawn on the picture" })).toBeVisible();
  await expect(page.getByText("Answer: ink in the marked areas")).toBeVisible();
  await page.getByRole("button", { name: "Draw on the picture" }).click();
  const window = page.getByRole("dialog", { name: "Draw what is missing." });
  await expect(window.getByRole("button", { name: "Eraser" })).toHaveCount(0);
  await drawStroke(page);
  await window.getByRole("button", { name: "Done" }).click();
  await expect(window).toBeHidden();
  await expect(
    page.getByRole("button", { name: "Change your drawing" }).locator("[data-strokes] path"),
  ).toHaveCount(1);
});
