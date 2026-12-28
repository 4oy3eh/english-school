// The test runner (steps 3.2b and 3.2c), at each viewport of the config: a
// student answers, flags a question, reloads mid-test and resumes where
// they were, reviews and hands in; a test whose time runs out ends by
// itself, the teacher gives more minutes and the student starts them with
// the answers kept; the Listening paper plays its recordings in order, a
// reload does not give a play back, and a recording that fails twice is
// skipped. Each test makes its own student and test, named for its
// viewport. The runner records the student's behaviour (step 3.4a): leaving
// the page, answers and pastes; a paste from outside the test is refused;
// and where they were (step 3.5b): every part shown, the review too, every
// question opened, and the device's screen once per browser; and which
// paragraphs of a long text stayed on screen (step 3.5c). The page asks
// browsers not to translate it, and a translation that happens anyway is
// recorded with its end (owner, 2026-12-28).
import { type Page, expect } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { type AnonymousPage, createStudent, logInAs, nameOf } from "./accounts.ts";
import { axeViolations } from "./axe.ts";
import { readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/** Password of the accounts these tests make, new for each run. */
const PASSWORD = randomUUID();

/** An hour, in milliseconds. */
const HOUR_MS = 60 * 60 * 1000;

/**
 * Gives the seeded exam's `papers` (Reading & Writing unless said) to one
 * student as the teacher: 30 minutes, open from an hour ago until
 * `closesInMs` from now; its id.
 */
async function giveTest(
  page: Page,
  title: string,
  studentId: number,
  closesInMs: number,
  papers = ["reading_writing"],
  examId = readSeed().examId,
): Promise<number> {
  const now = Date.now();
  const response = await page.request.post("/api/assignments", {
    data: {
      title,
      exam_id: examId,
      papers,
      minutes: 30,
      opens_at: new Date(now - HOUR_MS).toISOString(),
      closes_at: new Date(now + closesInMs).toISOString(),
      students: [{ student_id: studentId, extra_minutes: 0 }],
    },
  });
  expect(response.status(), `give ${title}`).toBe(201);
  return ((await response.json()) as { id: number }).id;
}

/** Logs a new student in; their first page. */
async function logInStudent(anonymousPage: AnonymousPage, username: string): Promise<Page> {
  const page = await logInAs(anonymousPage, username, PASSWORD);
  await expect(page.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  return page;
}

/** Starts the test `title` from "My tests"; the runner opens. */
async function startTest(page: Page, title: string): Promise<void> {
  await page.getByRole("link", { name: "My tests" }).click();
  const item = page.getByRole("listitem").filter({ hasText: title });
  await item.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start the test" }).click();
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
}

/** The navigator of a running test. */
function navigator(page: Page) {
  return page.getByRole("navigation", { name: "Parts and questions" });
}

/** Opens a part through its square in the strip of parts and waits for its heading. */
async function openPart(page: Page, title: string): Promise<void> {
  await navigator(page)
    .getByRole("button", { name: new RegExp(`, ${title}:`) })
    .click();
  await expect(page.getByRole("heading", { level: 2, name: title, exact: true })).toBeVisible();
}

/** Waits until the server took an answer the page sends. */
function answerSaved(page: Page) {
  return page.waitForResponse(
    (response) =>
      response.request().method() === "PUT" &&
      response.url().includes("/answers/") &&
      response.status() === 200,
  );
}

/** Checks the page as shown: no sideways scroll, axe and Impeccable clean. */
async function expectClean(page: Page, cdpPort: number, what: string): Promise<void> {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow, `${what}: pixels of sideways scroll`).toBe(0);
  expect(await axeViolations(page), `${what}: axe violations`).toEqual([]);
  expect(await impeccableFindings(page, cdpPort), `${what}: Impeccable findings`).toEqual([]);
}

test("a student answers, reloads mid-test, reviews and hands in", async ({
  page,
  anonymousPage,
  cdpPort,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("rita", testInfo);
  const title = nameOf("Runner hand in", testInfo);
  await giveTest(page, title, await createStudent(page, username, PASSWORD), 3 * HOUR_MS);
  const student = await logInStudent(anonymousPage, username);
  await startTest(student, title);
  await expect(student.getByText("Time left: 30 min")).toBeVisible();

  const saved = answerSaved(student);
  await student.getByRole("radio", { name: /Closed/ }).click();
  await saved;
  await expect(student.getByText("Saved", { exact: true })).toBeVisible();
  await student.getByRole("button", { name: "Review later" }).click();
  await expect(
    navigator(student).getByRole("button", { name: "Question 1, answered, to review" }),
  ).toBeVisible();
  await expectClean(student, cdpPort, "a part");

  const shown = student.waitForResponse((response) => response.url().endsWith("/section"));
  await student.getByRole("button", { name: "Next part" }).click();
  await shown;
  await student.reload();
  await expect(
    student.getByRole("heading", { level: 2, name: "Reading Part 2", exact: true }),
  ).toBeVisible();
  await openPart(student, "Reading Part 1");
  await expect(student.getByRole("radio", { name: /Closed/ })).toBeChecked();
  await expect(
    navigator(student).getByRole("button", { name: "Question 1, answered, to review" }),
  ).toBeVisible();

  await openPart(student, "Writing Part 1");
  const typed = answerSaved(student);
  // No blur: the answer is sent after a pause in typing. Typed key by key:
  // `fill` puts the text in at once, as a keyboard's clipboard does, and a
  // text from outside the test is refused.
  await student
    .getByRole("textbox", { name: "Write 25 words." })
    .pressSequentially("See you on Tuesday.");
  await typed;
  await student.reload();
  await expect(student.getByRole("textbox", { name: "Write 25 words." })).toHaveValue(
    "See you on Tuesday.",
  );

  await student.getByRole("banner").getByRole("button", { name: "Review and hand in" }).click();
  await expect(student.getByRole("heading", { name: "Review your answers" })).toBeVisible();
  await expect(student.getByText("1 question is flagged to review.")).toBeVisible();
  await expectClean(student, cdpPort, "the review");
  await student.getByRole("button", { name: "Hand in the test" }).click();
  const dialog = student.getByRole("alertdialog", { name: "Hand in the test?" });
  await dialog.getByRole("button", { name: "Hand in", exact: true }).click();
  await expect(student.getByText("You handed in the test. Your answers are saved.")).toBeVisible();
  await student.getByRole("link", { name: "Back to My tests" }).click();
  const item = student.getByRole("listitem").filter({ hasText: title });
  await expect(item.getByText("You have finished this test.")).toBeVisible();
});

/** An attempt as the runner reads it, only what the letters test touches. */
interface AttemptJson {
  sections: { items: { id: number; item: { item_type: string; options?: unknown[] } }[] }[];
  answers: { item_id: number; answer: string }[];
}

test("a single choice's letters follow the order shown; the answer is the option's key", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("lina", testInfo);
  const title = nameOf("Runner letters", testInfo);
  await giveTest(page, title, await createStudent(page, username, PASSWORD), 3 * HOUR_MS);
  const student = await logInStudent(anonymousPage, username);
  // The made-up question keeps its printed order (A Open, B Closed); the
  // attempt is served with its options reversed, as a shuffle may give them.
  let attemptUrl = "";
  await student.route(/\/api\/my\/attempts\/\d+$/, async (route) => {
    attemptUrl = route.request().url();
    const response = await route.fetch();
    const attempt = (await response.json()) as AttemptJson;
    for (const each of attempt.sections.flatMap((section) => section.items)) {
      each.item.options?.reverse();
    }
    await route.fulfill({ response, json: attempt });
  });
  await startTest(student, title);

  const radios = student
    .getByRole("radiogroup", { name: "What does the sign say?" })
    .getByRole("radio");
  await expect(radios.nth(0)).toHaveAccessibleName(/^A Closed/);
  await expect(radios.nth(1)).toHaveAccessibleName(/^B Open/);
  const saved = answerSaved(student);
  await radios.nth(0).click();
  await saved;
  // The server's own view (not the reordered one) holds the key, B.
  const attempt = (await (await student.request.get(attemptUrl)).json()) as AttemptJson;
  expect(attempt.answers.map((answer) => answer.answer)).toEqual(["B"]);
});

test("the time runs out, the teacher gives more and the student goes on", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("timur", testInfo);
  const title = nameOf("Runner time up", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  // Logged in first: the test closes 20 s after it is made, and the close
  // time cuts its minutes, so its time runs out then.
  const student = await logInStudent(anonymousPage, username);
  const testId = await giveTest(page, title, studentId, 20_000);
  await startTest(student, title);
  await expect(student.getByText(/Time left: 0:\d\d/)).toBeVisible();
  await student.getByRole("radio", { name: /Closed/ }).click();
  await expect(student.getByText("The time is up. Your answers are saved.")).toBeVisible({
    timeout: 40_000,
  });

  await page.goto(`/teacher/tests/${testId}`);
  const row = page.getByRole("row").filter({ hasText: username });
  await expect(row).toContainText("time is up");
  await row.getByRole("button", { name: "Give time" }).click();
  const dialog = page.getByRole("dialog", { name: `Give ${username} more time` });
  await dialog.getByLabel("Minutes (1–600)").fill("10");
  await dialog.getByRole("button", { name: "Give the minutes" }).click();
  await expect(dialog).toBeHidden();
  await expect(row).toContainText("10 min given, not started yet");

  await student.reload();
  await student.getByRole("button", { name: "Start (10 min)" }).click();
  await expect(student.getByText("Time left: 10 min")).toBeVisible();
  await expect(student.getByRole("radio", { name: /Closed/ })).toBeChecked();
});

/**
 * Pastes `text` into the field `name` as the browser would announce it;
 * whether the page let the paste happen.
 */
function paste(page: Page, name: string, text: string): Promise<boolean> {
  return page.getByRole("textbox", { name }).evaluate((field, pasted) => {
    const data = new DataTransfer();
    data.setData("text/plain", pasted);
    const event = new ClipboardEvent("paste", {
      clipboardData: data,
      bubbles: true,
      cancelable: true,
    });
    return field.dispatchEvent(event);
  }, text);
}

/** Hides the page and shows it again, as a switch to another tab does. */
async function leaveAndReturn(page: Page): Promise<void> {
  await page.evaluate(() => {
    for (const hidden of [true, false]) {
      Object.defineProperty(document, "hidden", { value: hidden, configurable: true });
      document.dispatchEvent(new Event("visibilitychange"));
    }
  });
}

/** An event as the teacher's route lists it. */
interface Recorded {
  kind: string;
  page: string;
  chars: number | null;
  refused_text: string | null;
  device: string | null;
  item_id: number | null;
  section_id: number | null;
  screen_w: number | null;
  page_ms: number;
  para_from: number | null;
  para_to: number | null;
  input_type: string | null;
  input_stats: InputStats | null;
  translated_to: string | null;
  detected_by: string | null;
}

/** How a field's text arrived, as an `input_stats` event counts it. */
interface InputStats {
  typed: number;
  words: number;
  word_chars: number;
  phrases: number;
  phrase_chars: number;
  replaced: number;
  replaced_chars: number;
}

/** The sum of the `input_stats` events of `events`. */
function summed(events: Recorded[]): InputStats {
  const total: InputStats = {
    typed: 0,
    words: 0,
    word_chars: 0,
    phrases: 0,
    phrase_chars: 0,
    replaced: 0,
    replaced_chars: 0,
  };
  for (const stats of events.map((event) => event.input_stats)) {
    for (const name of Object.keys(total) as (keyof InputStats)[]) {
      total[name] += stats?.[name] ?? 0;
    }
  }
  return total;
}

/**
 * Puts `word` at the end of the field named `name` as autocorrect does: an
 * `insertReplacementText` input (made by a script here; a browser makes no
 * trusted one on demand).
 */
function autocorrect(page: Page, name: string, word: string): Promise<void> {
  return page.getByRole("textbox", { name }).evaluate((field, data) => {
    const area = field as HTMLTextAreaElement;
    const options = { inputType: "insertReplacementText", data, bubbles: true };
    area.dispatchEvent(new InputEvent("beforeinput", { ...options, cancelable: true }));
    const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set;
    setter?.call(area, `${area.value} ${data}`);
    area.dispatchEvent(new InputEvent("input", options));
  }, word);
}

/** The events the teacher's route lists for a student's attempt at a test. */
async function recordedEvents(page: Page, testId: number, studentId: number): Promise<Recorded[]> {
  const response = await page.request.get(
    `/api/assignments/${testId}/students/${studentId}/behaviour`,
  );
  return ((await response.json()) as { events: Recorded[] }).events;
}

test("the runner records leaving, pastes and answers; a refused paste is a signal for the teacher", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("irina", testInfo);
  const title = nameOf("Runner integrity", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, title, studentId, 3 * HOUR_MS);
  const student = await logInStudent(anonymousPage, username);
  await startTest(student, title);
  await student.getByRole("radio", { name: /Closed/ }).click();
  await leaveAndReturn(student);

  await openPart(student, "Writing Part 1");
  const outside = "An essay found on a website, about forty characters or more.";
  expect(await paste(student, "Write 25 words.", outside), "a paste from outside").toBe(false);
  await expect(student.getByText("Only text from this test can be pasted.")).toBeVisible();
  expect(await paste(student, "Write 25 words.", "Write 25 words."), "a paste of the test").toBe(
    true,
  );
  await student.reload();
  await expect(student.getByRole("heading", { level: 1, name: title })).toBeVisible();

  const events = () => recordedEvents(page, testId, studentId);
  // Every kind, and a page load before and after the reload.
  const kinds = ["page_load", "answer", "hidden", "visible", "paste_blocked", "paste"];
  await expect
    .poll(
      async () => {
        const got = (await events()).map((event) => event.kind);
        const loads = got.filter((kind) => kind === "page_load").length;
        return [...kinds.filter((kind) => !got.includes(kind)), ...(loads < 2 ? ["reload"] : [])];
      },
      { timeout: 30_000 },
    )
    .toEqual([]);
  const recorded = await events();
  const loads = recorded.filter((event) => event.kind === "page_load");
  expect(new Set(loads.map((load) => load.device)).size, "one browser").toBe(1);
  // A click in a field moves the focus inside the page, not the window's.
  const focus = recorded.filter((event) => event.kind === "focus" || event.kind === "blur");
  expect(focus, "no window focus change").toEqual([]);
  const blocked = recorded.find((event) => event.kind === "paste_blocked");
  expect(blocked?.chars, "the length of the refused paste").toBe(outside.length);
  expect(blocked?.refused_text, "the text of the refused paste, for the review").toBe(outside);
  const allowed = recorded.find((event) => event.kind === "paste");
  expect(allowed?.refused_text ?? null, "an allowed paste keeps no text").toBeNull();

  // The refused paste of 61 characters is a medium signal for the teacher.
  await page.goto(`/teacher/tests/${testId}/results`);
  await expect(page.getByRole("row", { name: new RegExp(username) })).toContainText(
    "Medium signal",
  );
  await page.getByRole("link", { name: username }).click();
  await expect(page.getByRole("heading", { level: 2, name: "Behaviour" })).toBeVisible();
  const flag = page.getByRole("listitem").filter({ hasText: "Pastes from outside refused" });
  await expect(flag).toContainText("1 paste from outside the test was refused.");
  await flag.getByRole("button", { name: "Its events" }).click();
  await expect(
    flag.getByText(`A paste of ${outside.length} characters from outside was refused`),
  ).toBeVisible();
  await expect(flag.getByRole("blockquote")).toHaveText(outside);
});

test("the page asks not to be translated, and a translation and its end are recorded", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("olena", testInfo);
  const title = nameOf("Runner translation", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, title, studentId, 3 * HOUR_MS);
  const student = await logInStudent(anonymousPage, username);
  await startTest(student, title);
  const markers = await student.evaluate(() => ({
    translate: document.documentElement.translate,
    notranslate: document.documentElement.classList.contains("notranslate"),
    google: document.querySelector('meta[name="google"]')?.getAttribute("content"),
  }));
  expect(markers).toEqual({ translate: false, notranslate: true, google: "notranslate" });

  // What Chrome does: its class on <html>, then the target language.
  const appLang = await student.evaluate(() => document.documentElement.lang);
  await student.evaluate(() => {
    document.documentElement.classList.add("translated-ltr");
    document.documentElement.lang = "ru";
  });
  await student.getByRole("radio", { name: /Closed/ }).click();
  await student.evaluate((lang) => {
    document.documentElement.classList.remove("translated-ltr");
    document.documentElement.lang = lang;
  }, appLang);
  // Another translator that only replaces the text: the hidden sentence.
  await student.evaluate(() => {
    const sentinel = document.querySelector("[data-translation-sentinel]");
    if (sentinel) {
      sentinel.textContent = "Прочитайте текст и ответьте на вопросы.";
    }
  });
  await student.waitForTimeout(1500);
  await student.evaluate(() => {
    const sentinel = document.querySelector("[data-translation-sentinel]");
    if (sentinel) {
      sentinel.textContent = "Read the text and answer the questions.";
    }
  });

  const translation = async () =>
    (await recordedEvents(page, testId, studentId)).filter(
      (event) => event.kind === "translated" || event.kind === "untranslated",
    );
  await expect
    .poll(async () => (await translation()).map((event) => event.kind), { timeout: 30_000 })
    .toEqual(["translated", "untranslated", "translated", "untranslated"]);
  const [byClass, , bySentinel] = await translation();
  expect([byClass?.detected_by, byClass?.translated_to]).toEqual(["class,lang", "ru"]);
  expect([bySentinel?.detected_by, bySentinel?.translated_to]).toEqual(["sentinel", null]);
  const all = await recordedEvents(page, testId, studentId);
  const kinds = all.map((event) => event.kind);
  expect(kinds.indexOf("answer"), "the answer came while translated").toBeGreaterThan(
    kinds.indexOf("translated"),
  );
  expect(kinds.indexOf("answer")).toBeLessThan(kinds.indexOf("untranslated"));

  await page.goto(`/teacher/tests/${testId}/results`);
  await page.getByRole("link", { name: username }).click();
  await page.getByRole("button", { name: /Everything recorded/ }).click();
  await expect(
    page.getByText(
      "The browser translated the page into ru: answers given while it is translated do not count",
    ),
  ).toBeVisible();
  await expect(page.getByText("The page is back in English")).toHaveCount(2);
});

test("the runner records every part shown, the questions opened and the device once", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("yulia", testInfo);
  const title = nameOf("Runner places", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, title, studentId, 3 * HOUR_MS);
  const student = await logInStudent(anonymousPage, username);
  await startTest(student, title);
  await openPart(student, "Reading Part 2");
  await student.getByRole("combobox", { name: "Who likes tea?" }).focus();
  await openPart(student, "Reading Part 1");
  await student.getByRole("banner").getByRole("button", { name: "Review and hand in" }).click();
  await expect(student.getByRole("heading", { name: "Review your answers" })).toBeVisible();

  // Part 1, Part 2, Part 1 again and the review, on the first page load.
  const firstPage = async () => {
    const events = await recordedEvents(page, testId, studentId);
    return events.filter((event) => event.page === events[0]?.page);
  };
  await expect
    .poll(async () => (await firstPage()).filter((event) => event.kind === "part").length, {
      timeout: 30_000,
    })
    .toBe(4);
  const first = await firstPage();
  const parts = first.filter((event) => event.kind === "part").map((event) => event.section_id);
  expect(parts[0], "Part 1 is a part").not.toBeNull();
  expect(parts, "Part 1, Part 2, Part 1, the review").toEqual([parts[0], parts[1], parts[0], null]);
  expect(parts[1]).not.toBe(parts[0]);
  const opened = first.filter((event) => event.kind === "open");
  expect(opened.length, "the select of Part 2 opened its question").toBe(1);
  expect(opened[0]?.item_id).not.toBeNull();
  await expect
    .poll(async () => (await firstPage()).filter((event) => event.kind === "device_info").length)
    .toBe(1);
  // The page notes it only once the server took it.
  await expect
    .poll(() => student.evaluate(() => localStorage.getItem("integrity:device-info")))
    .not.toBeNull();

  // A reload is another page load of the same browser: no device info again.
  await student.reload();
  await expect(student.getByRole("heading", { level: 1, name: title })).toBeVisible();
  await expect
    .poll(
      async () =>
        (await recordedEvents(page, testId, studentId)).filter(
          (event) => event.kind === "page_load",
        ).length,
      { timeout: 30_000 },
    )
    .toBe(2);
  const all = await recordedEvents(page, testId, studentId);
  const infos = all.filter((event) => event.kind === "device_info");
  expect(infos.length, "one device info for the browser").toBe(1);
  expect(infos[0]?.screen_w).toBeGreaterThan(0);

  // The teacher sees the moves only after the switch.
  await page.goto(`/teacher/tests/${testId}/results`);
  await page.getByRole("link", { name: username }).click();
  await page.getByRole("button", { name: /Everything recorded/ }).click();
  await expect(page.getByText("Went to the review of the answers")).toHaveCount(0);
  await page.getByRole("switch", { name: /Show moves between parts/ }).click();
  await expect(page.getByText("Went to the review of the answers")).toBeVisible();
});

test("typing on right after leaving the window is recorded, though Writing's answers are thinned", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("kira", testInfo);
  const title = nameOf("Runner thinning", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, title, studentId, 3 * HOUR_MS);
  const student = await logInStudent(anonymousPage, username);
  await startTest(student, title);
  await openPart(student, "Writing Part 1");
  const text = student.getByRole("textbox", { name: "Write 25 words." });
  await text.pressSequentially("See you");
  // Another window takes the focus; the typing goes on within 10 s.
  await student.evaluate(() => window.dispatchEvent(new Event("blur")));
  await text.pressSequentially(" soon");

  const afterBlur = async () => {
    const events = await recordedEvents(page, testId, studentId);
    const blur = events.findIndex((event) => event.kind === "blur");
    return blur >= 0 && events.slice(blur + 1).some((event) => event.kind === "answer");
  };
  await expect.poll(afterBlur, { timeout: 30_000 }).toBe(true);
});

test("the runner counts how a text arrived and refuses a keyboard's text from outside", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("ulyana", testInfo);
  const title = nameOf("Runner keyboard", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, title, studentId, 3 * HOUR_MS);
  const student = await logInStudent(anonymousPage, username);
  await startTest(student, title);
  await openPart(student, "Writing Part 1");
  const text = student.getByRole("textbox", { name: "Write 25 words." });
  // The keyboard is asked for no suggestions, autocorrect, capitals or spelling marks.
  const asked: [string, string][] = [
    ["autocomplete", "off"],
    ["autocorrect", "off"],
    ["autocapitalize", "off"],
    ["spellcheck", "false"],
  ];
  for (const [name, value] of asked) {
    await expect(text, name).toHaveAttribute(name, value);
  }
  await text.click();
  // Two letters typed, a word at once (a suggestion or a swipe), a word
  // composed and replaced, a word autocorrected.
  await text.pressSequentially("Hi");
  await student.keyboard.insertText(" there");
  const cdp = await student.context().newCDPSession(student);
  for (const word of [" form", " from"]) {
    await cdp.send("Input.imeSetComposition", {
      text: word,
      selectionStart: word.length,
      selectionEnd: word.length,
    });
  }
  // The keyboard commits the composed word as it stands.
  await student.keyboard.insertText(" from");
  await autocorrect(student, "Write 25 words.", "friend");
  // The keyboard's clipboard: a text from outside is refused and kept, the
  // text of the page is let in.
  const outside = "A ready letter from a website, forty characters long.";
  await student.keyboard.insertText(outside);
  await expect(student.getByText("Only text from this test can be pasted.")).toBeVisible();
  await expect(text).not.toHaveValue(/website/);
  await student.keyboard.insertText("Write 25 words.");
  await expect(text).toHaveValue(/Write 25 words\.$/);
  // Leaving the field sends the counts.
  await text.blur();

  const events = () => recordedEvents(page, testId, studentId);
  await expect
    .poll(async () => (await events()).filter((event) => event.kind === "input_stats").length, {
      timeout: 30_000,
    })
    .toBeGreaterThan(0);
  const recorded = await events();
  const stats = summed(recorded.filter((event) => event.kind === "input_stats"));
  expect(stats.typed, "letters typed one by one").toBe(2);
  expect([stats.words, stats.word_chars], "' there' and ' form' at once").toEqual([2, 11]);
  expect([stats.phrases, stats.phrase_chars], "the page's text at once").toEqual([1, 15]);
  expect(stats.replaced, "' form' composed into ' from', 'friend' autocorrected").toBe(2);
  const blocked = recorded.filter((event) => event.kind === "paste_blocked");
  expect(blocked.map((event) => [event.input_type, event.chars, event.refused_text])).toEqual([
    ["insertText", outside.length, outside],
  ]);
  // The page's own text is an allowed paste, not text that came in without typing.
  const own = recorded.filter((event) => event.kind === "paste");
  expect(own.map((event) => [event.input_type, event.chars])).toEqual([["insertText", 15]]);
  // (The test's autocorrect is a script's replacement: an insert of its own kind.)
  const typedIn = recorded.filter(
    (event) => event.kind === "insert" && event.input_type === "insertText",
  );
  expect(typedIn, "no insert of the page's text").toEqual([]);

  // The teacher reads both in the list of events.
  await page.goto(`/teacher/tests/${testId}/results`);
  await page.getByRole("link", { name: username }).click();
  await page.getByRole("button", { name: /Everything recorded/ }).click();
  await expect(
    page.getByText(
      `A keyboard's text of ${outside.length} characters (its clipboard or dictation)`,
    ),
  ).toBeVisible();
  await expect(page.getByText(/2 characters typed one by one, 2 whole words/)).toBeVisible();
  await expect(
    page.getByText("The keyboard put in 15 characters of the test's own text"),
  ).toBeVisible();
});

/** Paragraphs of the long text of {@link longTextExam}. */
const PARAGRAPHS = 12;

/**
 * A made-up text of {@link PARAGRAPHS} paragraphs parted by blank lines,
 * each about seven lines long, so the text is taller than any viewport.
 */
function longText(): string {
  const sentence = "The river ran past the old mill, and the children counted the boats. ";
  return Array.from(
    { length: PARAGRAPHS },
    (_, index) => `Paragraph ${index + 1}. ${sentence.repeat(6)}`,
  ).join("\n\n");
}

/**
 * A published copy of the seeded exam whose Reading Part 5 reads
 * {@link longText}; its id and the section ids of its parts by title.
 */
async function longTextExam(page: Page): Promise<{ id: number; sections: Map<string, number> }> {
  const copied = await page.request.post(`/api/exams/${readSeed().examId}/copy`);
  expect(copied.status(), "copy the exam").toBe(201);
  const id = ((await copied.json()) as { id: number }).id;
  type Part = { id: number; title: string; skill: string; reported_skill: string | null };
  const draft = (await (await page.request.get(`/api/exams/${id}`)).json()) as { sections: Part[] };
  const part = draft.sections.find((section) => section.title === "Reading Part 5");
  const set = await page.request.put(`/api/exams/${id}/draft/sections/${part?.id}`, {
    data: {
      title: part?.title,
      skill: part?.skill,
      reported_skill: part?.reported_skill,
      stimulus: { kind: "passage_text", text: longText() },
    },
  });
  expect(set.status(), "the long text").toBe(204);
  expect((await page.request.post(`/api/exams/${id}/publish`)).status(), "publish").toBe(204);
  const exam = (await (await page.request.get(`/api/exams/${id}`)).json()) as { sections: Part[] };
  return { id, sections: new Map(exam.sections.map((section) => [section.title, section.id])) };
}

/** The page's own clock (`page_ms` of what it records now). */
function pageClock(page: Page): Promise<number> {
  return page.evaluate(() => Math.round(performance.now()));
}

test("the runner records the paragraphs of a long text that stayed on screen, only those", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("oksana", testInfo);
  const title = nameOf("Runner reading", testInfo);
  const exam = await longTextExam(page);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, title, studentId, 3 * HOUR_MS, ["reading_writing"], exam.id);
  const student = await logInStudent(anonymousPage, username);
  await startTest(student, title);
  const passage = student.locator("[data-passage]");

  // A short text, in the middle of the screen and held: nothing.
  await openPart(student, "Reading Part 2");
  await passage.evaluate((element) => {
    element.scrollIntoView({ block: "center" });
    window.dispatchEvent(new Event("scroll"));
  });
  await student.waitForTimeout(4500);

  // The long text, scrolled back and forth: stops shorter than it settles,
  // then stops that settle but end before the paragraphs held: nothing;
  // then its end held in the middle of the screen: its last paragraph.
  await openPart(student, "Reading Part 5");
  const from = await pageClock(student);
  const stops = [400, 400, 400, 400, 400, 1800, 1800];
  for (const [turn, stop] of stops.entries()) {
    await passage.evaluate(
      (element, down) => {
        const box = element.getBoundingClientRect();
        window.scrollTo(0, window.scrollY + (down ? box.bottom : box.top + box.height / 3));
      },
      turn % 2 === 0,
    );
    await student.waitForTimeout(stop);
  }
  await passage.evaluate((element) => {
    const box = element.getBoundingClientRect();
    window.scrollTo(0, window.scrollY + box.bottom - window.innerHeight / 2);
  });
  await student.waitForTimeout(4500);
  await openPart(student, "Reading Part 1");

  const recorded = async () => {
    const events = await recordedEvents(page, testId, studentId);
    return events.filter((event) => event.page === events[0]?.page);
  };
  const partOne = exam.sections.get("Reading Part 1");
  await expect
    .poll(
      async () =>
        (await recorded()).filter((event) => event.kind === "part" && event.section_id === partOne)
          .length,
      { timeout: 30_000 },
    )
    .toBe(2);
  const paras = (await recorded()).filter((event) => event.kind === "para");
  expect(
    paras.filter((event) => event.section_id === exam.sections.get("Reading Part 2")),
    "a short text records nothing",
  ).toEqual([]);
  const held = paras.filter(
    (event) => event.section_id === exam.sections.get("Reading Part 5") && event.page_ms >= from,
  );
  expect(held.length, "fast scrolling records nothing, the held end once").toBe(1);
  expect(held[0]?.para_to, "the last paragraph").toBe(PARAGRAPHS - 1);
  expect(held[0]?.para_from ?? PARAGRAPHS).toBeLessThan(PARAGRAPHS);

  // The teacher reads it among the moves.
  await page.goto(`/teacher/tests/${testId}/results`);
  await page.getByRole("link", { name: username }).click();
  await page.getByRole("button", { name: /Everything recorded/ }).click();
  await page.getByRole("switch", { name: /Show moves between parts/ }).click();
  await expect(
    page.getByText(new RegExp(`Reading Part 5: paragraphs? (\\d+–)?${PARAGRAPHS} on screen`)),
  ).toBeVisible();
});

/** A WAV file of `seconds` of silence: a recording the browser plays. */
function silentWav(seconds: number): Buffer {
  const rate = 8000;
  const samples = Math.round(rate * seconds);
  const wav = Buffer.alloc(44 + samples);
  wav.write("RIFF", 0);
  wav.writeUInt32LE(36 + samples, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20); // PCM
  wav.writeUInt16LE(1, 22); // mono
  wav.writeUInt32LE(rate, 24);
  wav.writeUInt32LE(rate, 28); // bytes per second
  wav.writeUInt16LE(1, 32); // bytes per sample
  wav.writeUInt16LE(8, 34); // bits per sample
  wav.write("data", 36);
  wav.writeUInt32LE(samples, 40);
  wav.fill(128, 44); // silence in 8-bit PCM
  return wav;
}

/** Waits until the server took the player's `action` on a track. */
function reported(page: Page, action: string) {
  return page.waitForResponse(
    (response) =>
      response.url().includes("/tracks/") &&
      response.request().postData()?.includes(`"${action}"`) === true &&
      response.status() === 200,
  );
}

test("the recordings play in order, a reload keeps the limit, a failed one is skipped", async ({
  page,
  anonymousPage,
  cdpPort,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("lena", testInfo);
  const title = nameOf("Runner listening", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  await giveTest(page, title, studentId, 3 * HOUR_MS, ["listening"]);
  const student = await logInStudent(anonymousPage, username);
  // Part 1's recording plays; Part 4's is missing, as a broken file would be.
  await student.route("**/assets/talk.mp3", (route) =>
    route.fulfill({ status: 200, contentType: "audio/wav", body: silentWav(4) }),
  );
  await student.route("**/assets/part4.mp3", (route) => route.fulfill({ status: 404 }));
  await startTest(student, title);
  await expect(student.getByText("It plays once, without a pause.")).toBeVisible();
  await expectClean(student, cdpPort, "a listening part");

  await openPart(student, "Listening Part 4");
  await expect(
    student.getByText("This recording starts after the recording before it has ended."),
  ).toBeVisible();
  await openPart(student, "Listening Part 1");
  const started = reported(student, "start");
  await student.getByRole("button", { name: "Play the recording" }).click();
  await started;
  await expect(student.getByText("The recording is playing.")).toBeVisible();
  await expect(student.getByRole("slider", { name: "Volume" })).toBeVisible();

  // A reload in the middle of the play: it goes on, no play is given back.
  await student.reload();
  await expect(student.getByText(/The recording stopped at 0:0\d\./)).toBeVisible();
  await expect(student.getByRole("button", { name: "Play the recording" })).toHaveCount(0);
  const ended = reported(student, "ended");
  await student.getByRole("button", { name: "Go on with the recording" }).click();
  await ended;
  await expect(student.getByText("The recording has ended.")).toBeVisible();
  await student.reload();
  await expect(student.getByText("The recording has ended.")).toBeVisible();
  await expect(student.getByRole("button", { name: /Play the recording/ })).toHaveCount(0);

  await openPart(student, "Listening Part 4");
  const failed = reported(student, "error");
  await student.getByRole("button", { name: "Play the recording" }).click();
  await failed;
  await expect(student.getByText("The recording did not load.")).toBeVisible();
  const skipped = reported(student, "error");
  await student.getByRole("button", { name: "Go on with the recording" }).click();
  await skipped;
  await expect(
    student.getByText("The recording could not be played. Tell your teacher."),
  ).toBeVisible();
  await expectClean(student, cdpPort, "a skipped recording");
});
