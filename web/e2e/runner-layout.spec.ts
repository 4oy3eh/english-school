// The runner's layouts on the made-up Movers exam (movers.ts), at each
// viewport: the strip of parts over and under a part, a picture beside the
// questions that a tap enlarges, a picture once over a form, a form's gap
// inside its line, a pool of pictures beside the questions, a word pool
// struck through once per question that chose it ("Rule icy"), gaps
// chosen or typed inside the text in sync with the questions under it, a
// second task under the same story, a writing task's picture as large as
// a part's, and a story's three pictures equal and centred.
import { type Page, expect } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { type AnonymousPage, createStudent, logInAs, nameOf } from "./accounts.ts";
import { animationsDone, axeViolations } from "./axe.ts";
import { readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/** Password of the accounts these tests make, new for each run. */
const PASSWORD = randomUUID();

/** An hour, in milliseconds. */
const HOUR_MS = 60 * 60 * 1000;

/** Gives the Movers exam's two papers to a new student; logs them in and starts it. */
async function startMovers(page: Page, anonymousPage: AnonymousPage, name: string): Promise<Page> {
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
  const student = await logInAs(anonymousPage, username, PASSWORD);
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
  anonymousPage,
  cdpPort,
  viewport,
}) => {
  test.setTimeout(90_000);
  const wide = (viewport?.width ?? 0) >= 768;
  const student = await startMovers(page, anonymousPage, "strip");
  const strip = navigator(student);
  await expect(strip.getByText("Listening", { exact: true })).toBeVisible();
  await expect(strip.getByText("Reading & Writing", { exact: true })).toBeVisible();
  // Part 3's second task shares its square: it sits under the same story.
  for (const code of ["L1", "L2", "L3", "RW1", "RW3", "RW4", "RW5", "RW6", "RW7"]) {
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
  // A picture that only illustrates the form: once on top, the part's whole
  // width. Measured first, as `pictureBoxes` waits for the picture to load:
  // the form measured before sat where the picture still had no height.
  const banner = await pictureBoxes(student);
  const [fieldBox, labelBox] = [await field.boundingBox(), await label.boundingBox()];
  // The field sits on the label's line, not under it.
  expect(fieldBox && labelBox && fieldBox.y < labelBox.y + labelBox.height).toBe(true);
  const [farm] = banner.pictures;
  expect(farm?.width ?? 0, "the picture spans the part").toBeGreaterThan(banner.article.width - 2);
  expect(fieldBox?.y ?? 0, "the form under the picture").toBeGreaterThan(
    (farm?.y ?? 0) + (farm?.height ?? 0),
  );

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

  await expectPicturePool(student, wide);
  await expectClean(student, cdpPort, "a question's picture beside a picture pool");
});

/**
 * Listening Part 3: the pool of pictures beside the questions (a bar at a
 * phone's foot), a question's own picture as wide as the pool's on a
 * computer, and a choice strikes its pool letter through.
 */
async function expectPicturePool(student: Page, wide: boolean): Promise<void> {
  await student.getByRole("button", { name: "Next part" }).click();
  await expect(student.getByText("her cousin")).toBeVisible();
  const pool = student.getByRole("region", { name: "Choose from" });
  const [poolBox, question] = [
    await pool.boundingBox(),
    await student.getByText("her cousin").boundingBox(),
  ];
  if (wide) {
    expect(poolBox?.x ?? 0, "the pool beside the questions").toBeGreaterThan(question?.x ?? 0);
    const widths = (await pictureBoxes(student)).pictures.map((picture) => picture.width);
    expect(widths.length, "eight pool pictures and the question's").toBe(9);
    expect(Math.max(...widths) - Math.min(...widths), "one width for all").toBeLessThan(1);
  } else {
    // Held at the screen's foot while the questions scroll.
    const place = await pool.evaluate((element) => {
      const style = getComputedStyle(element);
      return `${style.position} ${style.bottom}`;
    });
    expect(place, "a bar at the screen's foot").toBe("sticky 0px");
  }
  await student.getByRole("radio", { name: "A", exact: true }).click();
  await expect(pool.getByRole("listitem").first().locator("[data-uses]")).toHaveAttribute(
    "data-uses",
    "1",
  );
}

/** A phone's screen as Safari leaves it on an iPhone 12 Pro: 390 px wide, 664 px high. */
const SHORT_PHONE = { width: 390, height: 664 };

/** The boxes of a pool's pictures, the pool's, and whether the pool scrolls inside. */
async function poolBoxes(page: Page) {
  const pool = page.getByRole("region", { name: "Choose from" });
  await expect
    .poll(() =>
      pool
        .locator("img")
        .evaluateAll((all) =>
          all.every((image) => (image as HTMLImageElement).complete && image.clientHeight > 0),
        ),
    )
    .toBe(true);
  await animationsDone(page);
  return pool.evaluate((element) => {
    const boxOf = (each: Element) => {
      const { x, y, width, height } = each.getBoundingClientRect();
      return { x, y, width, height };
    };
    return {
      pool: boxOf(element),
      scrolls: element.scrollHeight > element.clientHeight,
      pictures: [...element.querySelectorAll("img")].map(boxOf),
    };
  });
}

test("on a phone every picture of a pool shows at once, four in a row", async ({
  page,
  anonymousPage,
  cdpPort,
  viewport,
}) => {
  test.skip((viewport?.width ?? 0) >= 768, "the bar at a phone's foot");
  test.setTimeout(90_000);
  const student = await startMovers(page, anonymousPage, "pool bar");
  await student.setViewportSize(SHORT_PHONE);
  await openSquare(student, "L3", "Listening Part 3");
  // The question at the screen's top: the bar is held at its foot.
  await student
    .locator(`li[id^="question-"]`)
    .first()
    .evaluate((question) => question.scrollIntoView({ block: "start" }));
  const { pool, scrolls, pictures } = await poolBoxes(student);
  expect(pictures.length, "the pool's eight pictures").toBe(8);
  expect(scrolls, "the bar does not scroll inside").toBe(false);
  expect(pool.y + pool.height, "the bar on the screen").toBeLessThanOrEqual(SHORT_PHONE.height + 1);
  for (const [place, picture] of pictures.entries()) {
    const letter = String.fromCodePoint(0x41 + place);
    expect(picture.y, `${letter} inside the bar`).toBeGreaterThanOrEqual(pool.y);
    expect(picture.y + picture.height, `${letter} on the screen`).toBeLessThanOrEqual(
      SHORT_PHONE.height,
    );
  }
  const rows = new Set(pictures.map((picture) => Math.round(picture.y)));
  expect(rows.size, "four in a row: two rows").toBe(2);
  await expectClean(student, cdpPort, "a pool of pictures on a short phone");

  // Scrolled to the end, the last question sits above the bar, not under it.
  await student.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const last = await student.locator(`li[id^="question-"]`).last().boundingBox();
  const bar = (await poolBoxes(student)).pool;
  expect((last?.y ?? 0) + (last?.height ?? 0), "the last question clear of the bar").toBeLessThan(
    bar.y + 1,
  );
});

test("a word pool is struck through once per question that chose it", async ({
  page,
  anonymousPage,
  cdpPort,
}) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, anonymousPage, "icy");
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
  anonymousPage,
  cdpPort,
}) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, anonymousPage, "gaps");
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

test("a gap to write in is a field in the text, in sync with its question", async ({
  page,
  anonymousPage,
  cdpPort,
}) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, anonymousPage, "typed");
  await openSquare(student, "RW5", "Reading & Writing Part 5");
  // The example "(0) ......" stays as printed: two gaps for two questions.
  await expect(student.getByText("Tom lives (0) ...... a farm.")).toBeVisible();
  const inText = student.getByRole("textbox", { name: "Gap 1" });
  const inList = student.getByRole("textbox", { name: "Gap (1): one word." });
  await inText.fill("at");
  await inText.press("Enter");
  await expect(inList).toHaveValue("at");
  await inList.fill("on");
  await inList.press("Enter");
  await expect(inText).toHaveValue("on");
  await expectClean(student, cdpPort, "gaps to write in inside a text");
});

/** The width of the part's article and the boxes of its pictures that a tap enlarges. */
async function pictureBoxes(page: Page) {
  const images = page.getByRole("button", { name: "Enlarge the picture" }).locator("img");
  // Measured once every picture has loaded and the page is still.
  await expect
    .poll(() =>
      images.evaluateAll((all) =>
        all.every((image) => (image as HTMLImageElement).complete && image.clientHeight > 0),
      ),
    )
    .toBe(true);
  await animationsDone(page);
  const article = await page.locator("article").first().boundingBox();
  const pictures = await images.evaluateAll((images) =>
    images.map((image) => {
      const { x, y, width, height } = image.getBoundingClientRect();
      return { x, y, width, height };
    }),
  );
  return { article: article ?? { x: 0, width: 0 }, pictures };
}

test("a writing task's picture is as large as a part's picture", async ({
  page,
  anonymousPage,
  cdpPort,
  viewport,
}) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, anonymousPage, "writing");
  const stage = (await pictureBoxes(student)).pictures[0]?.width ?? 0;
  await openSquare(student, "RW6", "Reading & Writing Part 6");
  await expect(student.getByRole("textbox", { name: "What is in the picture?" })).toBeVisible();
  const { article, pictures } = await pictureBoxes(student);
  const [picture] = pictures;
  expect(pictures.length, "one picture").toBe(1);
  // Listening Part 1's size beside the task; the column's whole width on a phone.
  expect(picture?.width ?? 0, "as wide as the Listening Part 1 picture").toBeGreaterThanOrEqual(
    stage - 1,
  );
  const share = (viewport?.width ?? 0) < 768 ? 0.9 : 0.5;
  expect((picture?.width ?? 0) / article.width, "share of the part's width").toBeGreaterThan(share);
  await expectClean(student, cdpPort, "a writing task with a picture");
});

test("a story's three pictures are equal and centred", async ({
  page,
  anonymousPage,
  cdpPort,
  viewport,
}) => {
  test.setTimeout(90_000);
  const student = await startMovers(page, anonymousPage, "story");
  await openSquare(student, "RW7", "Reading & Writing Part 7");
  await expect(
    student.getByRole("textbox", { name: "What happens to the boy and his kite?" }),
  ).toBeVisible();
  const { article, pictures } = await pictureBoxes(student);
  expect(pictures.length, "three pictures").toBe(3);
  const widths = pictures.map((picture) => picture.width);
  expect(Math.max(...widths) - Math.min(...widths), "one width for all").toBeLessThan(1);
  const [first, , last] = pictures;
  if (first === undefined || last === undefined) {
    throw new Error("the story's pictures have no boxes");
  }
  if ((viewport?.width ?? 0) < 768) {
    // One under another at the column's width.
    expect(first.width / article.width, "full width on a phone").toBeGreaterThan(0.9);
    expect(last.y, "under one another").toBeGreaterThan(first.y + first.height - 1);
  } else {
    expect(last.y, "in one row").toBe(first.y);
    const left = first.x - article.x;
    const right = article.x + article.width - (last.x + last.width);
    expect(Math.abs(left - right), "centred in the part").toBeLessThan(2);
    expect(first.width / article.width, "large enough to read").toBeGreaterThan(0.25);
  }
  await expectClean(student, cdpPort, "a story to write from three pictures");
});
