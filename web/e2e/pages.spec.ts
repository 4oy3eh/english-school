// Every main page for the roles that use it, at each viewport of the config:
// it renders its `h1` in the role's theme, has no sideways scroll, axe
// finds no WCAG 2.2 AA violation and Impeccable's detector finds nothing.
import { type Page, expect } from "@playwright/test";
import { axeViolations } from "./axe.ts";
import { type Role, type Seed, readSeed, storageStateOf } from "./env.ts";
import { EXAM_TITLE } from "./exam.ts";
import { impeccableFindings, test } from "./impeccable.ts";

/** One page as one role sees it. */
interface PageCheck {
  /** What the test is called. */
  name: string;
  /** Who opens it; `null` for no session. */
  role: Role | null;
  /** Where it is, from the seeded ids. */
  path: (seed: Seed) => string;
  /** Its `h1`. */
  heading: string;
  /** What to do after the `h1` shows, to reach the state under test. */
  reach?: (page: Page) => Promise<void>;
}

/** Opens the deck's topic and waits for the first card. */
async function openCard(page: Page): Promise<void> {
  await page.getByRole("button", { name: "Animals" }).click();
  await expect(page.getByLabel("Translation")).toBeVisible();
}

/** Opens the seeded deck in the teacher's deck picker and waits for its cards. */
async function openDeck(page: Page): Promise<void> {
  await page.getByRole("combobox", { name: "Deck" }).click();
  await page.getByRole("option", { name: "Animals (" }).click();
  await expect(page.getByRole("textbox", { name: "Card 1, Word", exact: true })).toBeVisible();
}

/** Opens the seeded deck and chooses a file with one unread line. */
async function previewFile(page: Page): Promise<void> {
  await openDeck(page);
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Add cards from a file…" }).click();
  await (
    await chooser
  ).setFiles({
    name: "words.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("bird\tптах\nno tab here\n"),
  });
  await expect(page.getByText("Line 2: no tab here")).toBeVisible();
}

/** Waits for the students of the lesson form under the preview's header. */
async function waitForStudents(page: Page): Promise<void> {
  await expect(page.getByRole("checkbox", { name: "student", exact: true })).toBeVisible();
}

/** Opens the form of a new group and waits for its students. */
async function openGroupForm(page: Page): Promise<void> {
  await page.getByRole("button", { name: "New group" }).click();
  await expect(page.getByRole("checkbox", { name: "student", exact: true })).toBeVisible();
}

/** Chooses the seeded exam in the form of a new test, which shows its papers. */
async function chooseExam(page: Page): Promise<void> {
  await page.getByRole("combobox", { name: "Exam" }).click();
  await page.getByRole("option", { name: EXAM_TITLE, exact: true }).click();
  await expect(page.getByRole("checkbox", { name: /^Listening/ })).toBeVisible();
}

/** Waits for the room's sections, shown once the room is joined. */
async function waitForRoom(page: Page): Promise<void> {
  await expect(page.getByRole("navigation", { name: "Sections" })).toBeVisible();
}

const PAGES: PageCheck[] = [
  { name: "login", role: null, path: () => "/login", heading: "Log in" },
  { name: "not found", role: null, path: () => "/no-such-page", heading: "Page not found" },
  { name: "cards", role: "teacher", path: () => "/teacher/cards", heading: "Flashcards" },
  {
    name: "deck cards",
    role: "teacher",
    path: () => "/teacher/cards",
    heading: "Flashcards",
    reach: openDeck,
  },
  {
    name: "cards file preview",
    role: "teacher",
    path: () => "/teacher/cards",
    heading: "Flashcards",
    reach: previewFile,
  },
  { name: "exams", role: "teacher", path: () => "/teacher/exams", heading: "Exams" },
  {
    name: "exam preview",
    role: "teacher",
    path: (seed) => `/teacher/exams/${seed.examId}`,
    heading: EXAM_TITLE,
    reach: waitForStudents,
  },
  { name: "tests", role: "teacher", path: () => "/teacher/tests", heading: "Tests" },
  {
    name: "new test",
    role: "teacher",
    path: () => "/teacher/tests/new",
    heading: "New test",
    reach: chooseExam,
  },
  {
    name: "test form",
    role: "teacher",
    path: (seed) => `/teacher/tests/${seed.testId}`,
    heading: "Made-up test for the student",
  },
  { name: "students", role: "teacher", path: () => "/teacher/students", heading: "Students" },
  {
    name: "new group form",
    role: "teacher",
    path: () => "/teacher/students",
    heading: "Students",
    reach: openGroupForm,
  },
  { name: "AI settings", role: "teacher", path: () => "/teacher/settings/ai", heading: "Settings" },
  {
    name: "content settings",
    role: "teacher",
    path: () => "/teacher/settings/content",
    heading: "Settings",
  },
  {
    name: "explanations",
    role: "teacher",
    path: () => "/teacher/explanations",
    heading: "Explanations",
  },
  { name: "study topics", role: "student", path: () => "/cards", heading: "Flashcards" },
  { name: "my tests", role: "student", path: () => "/tests", heading: "My tests" },
  {
    name: "study card",
    role: "student",
    path: () => "/cards",
    heading: "Flashcards",
    reach: openCard,
  },
  ...(["teacher", "student"] as const).flatMap((role) => [
    { name: "lessons", role, path: () => "/lessons", heading: "Lessons" },
    {
      name: "lesson room",
      role,
      path: (seed: Seed) => `/lessons/${seed.lessonId}`,
      heading: EXAM_TITLE,
      reach: waitForRoom,
    },
  ]),
];

for (const check of PAGES) {
  test.describe(`${check.name} (${check.role ?? "no session"})`, () => {
    test.use({
      storageState: check.role ? storageStateOf(check.role) : { cookies: [], origins: [] },
    });

    test("renders, fits the width, passes axe and Impeccable", async ({ page, cdpPort }) => {
      await page.goto(check.path(readSeed()));
      await expect(page.getByRole("heading", { level: 1, name: check.heading })).toBeVisible();
      await check.reach?.(page);
      await expect(page.locator("html")).toHaveAttribute(
        "data-theme",
        check.role === "teacher" ? "teacher" : "student",
      );

      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow, "pixels of sideways scroll").toBe(0);
      expect(await axeViolations(page), "axe violations (rule: elements)").toEqual([]);
      expect(
        await impeccableFindings(page, cdpPort),
        "Impeccable findings (rule: element (what it saw))",
      ).toEqual([]);
    });
  });
}
