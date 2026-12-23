// The app shell: where each role lands, the sections it reaches through the
// main navigation (the sidebar on a desktop, the bottom bar on a phone),
// the guards on the routes, and the dialog before a lesson ends.
import { type Page, expect, test } from "@playwright/test";
import { type Role, readSeed, storageStateOf } from "./env.ts";

/**
 * A section of the main navigation: its link's name, path and page's `h1`;
 * `inAccountMenuOnPhone`: a phone reaches it through the account menu.
 */
interface SectionCheck {
  link: string;
  path: RegExp;
  heading: string;
  inAccountMenuOnPhone?: true;
}

/** Each role's sections in order; the first is where `/` leads. */
const SECTIONS: Record<Role, SectionCheck[]> = {
  teacher: [
    { link: "Exams", path: /\/teacher\/exams$/, heading: "Exams" },
    { link: "Tests", path: /\/teacher\/tests$/, heading: "Tests" },
    { link: "Lessons", path: /\/lessons$/, heading: "Lessons" },
    { link: "Flashcards", path: /\/teacher\/cards$/, heading: "Flashcards" },
    { link: "Students", path: /\/teacher\/students$/, heading: "Students" },
    {
      link: "Explanations",
      path: /\/teacher\/explanations$/,
      heading: "Explanations",
      inAccountMenuOnPhone: true,
    },
    {
      link: "Settings",
      path: /\/teacher\/settings\/ai$/,
      heading: "Settings",
      inAccountMenuOnPhone: true,
    },
  ],
  student: [
    { link: "Flashcards", path: /\/cards$/, heading: "Flashcards" },
    { link: "My tests", path: /\/tests$/, heading: "My tests" },
    { link: "Lessons", path: /\/lessons$/, heading: "Lessons" },
  ],
};

/** Waits for the page's `h1`. */
async function expectHeading(page: Page, name: string): Promise<void> {
  await expect(page.getByRole("heading", { level: 1, name })).toBeVisible();
}

for (const role of ["teacher", "student"] as const) {
  test.describe(`${role}'s navigation`, () => {
    test.use({ storageState: storageStateOf(role) });

    test("the start page is the first section", async ({ page }) => {
      const [first] = SECTIONS[role];
      await page.goto("/");
      await expect(page).toHaveURL(first?.path ?? /never/);
      await expectHeading(page, first?.heading ?? "");
    });

    test("reaches every section through the main navigation", async ({ page, viewport }) => {
      const phone = (viewport?.width ?? 0) < 768;
      const inMenu = (section: SectionCheck) => phone && section.inAccountMenuOnPhone === true;
      await page.goto("/");
      const main = page.getByRole("navigation", { name: "Main" });
      const links = main.getByRole("link");
      await expect(links).toHaveCount(SECTIONS[role].filter((section) => !inMenu(section)).length);
      for (const section of SECTIONS[role]) {
        if (inMenu(section)) {
          await page.getByRole("button", { name: role }).click();
          await page.getByRole("menuitem", { name: section.link }).click();
          await expect(page).toHaveURL(section.path);
          await expectHeading(page, section.heading);
          continue;
        }
        await main.getByRole("link", { name: section.link }).click();
        await expect(page).toHaveURL(section.path);
        await expectHeading(page, section.heading);
        await expect(main.getByRole("link", { name: section.link })).toHaveAttribute(
          "aria-current",
          "page",
        );
      }
    });
  });
}

test.describe("guards", () => {
  test.describe("without a session", () => {
    test.use({ storageState: { cookies: [], origins: [] } });

    test("a user's page leads to the login page", async ({ page }) => {
      await page.goto("/teacher/exams");
      await expect(page).toHaveURL(/\/login$/);
      await expectHeading(page, "Log in");
    });
  });

  test.describe("as a student", () => {
    test.use({ storageState: storageStateOf("student") });

    test("a teacher's page leads to the student's first section", async ({ page }) => {
      await page.goto("/teacher/exams");
      await expect(page).toHaveURL(/\/cards$/);
      await expectHeading(page, "Flashcards");
    });
  });
});

test.describe("ending a lesson", () => {
  test.use({ storageState: storageStateOf("teacher") });

  test("asks first; keeping it leaves the room open, ending closes it", async ({ page }) => {
    // A lesson of this test's own: the seeded one stays open for the others.
    const { examId } = readSeed();
    const students = (await (await page.request.get("/api/students")).json()) as { id: number }[];
    const response = await page.request.post("/api/lessons", {
      data: {
        exam_id: examId,
        student_ids: students.map((student) => student.id),
        control: "teacher",
        answer_mode: "shared",
      },
    });
    expect(response.ok(), `POST /api/lessons: ${response.status()}`).toBe(true);
    const { id } = (await response.json()) as { id: number };

    await page.goto(`/lessons/${id}`);
    const end = page.getByRole("button", { name: "End the lesson" });
    await end.click();
    const dialog = page.getByRole("alertdialog", { name: "End the lesson for everyone?" });
    await dialog.getByRole("button", { name: "Keep the lesson" }).click();
    await expect(dialog).toBeHidden();
    await expect(end).toBeVisible();

    await end.click();
    await dialog.getByRole("button", { name: "End the lesson" }).click();
    await expect(page.getByText("The lesson has ended.")).toBeVisible();
  });
});
