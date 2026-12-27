// What several specs do with accounts: names of their own viewport, a
// student account made through the API, and a login in a browser of its
// own.
import { type Browser, type Page, type TestInfo, expect } from "@playwright/test";
import { WEB_URL } from "./env.ts";

/**
 * A name no other test, viewport or repeat uses: `base` with the viewport's
 * name, and the repeat's number under `--repeat-each` (repeats of one test
 * run side by side, and the server refuses a second group or account of the
 * same name).
 */
export function nameOf(base: string, testInfo: TestInfo): string {
  const repeat = testInfo.repeatEachIndex === 0 ? "" : `-${testInfo.repeatEachIndex}`;
  return `${base}-${testInfo.project.name}${repeat}`;
}

/** Creates a student account as the teacher of `page`; its id. */
export async function createStudent(
  page: Page,
  username: string,
  password: string,
): Promise<number> {
  const response = await page.request.post("/api/students", { data: { username, password } });
  expect(response.status(), `create ${username}`).toBe(201);
  return ((await response.json()) as { id: number }).id;
}

/**
 * Logs in through the login page in a new browser context; the page after
 * it. The context starts without the teacher's session, which `test.use`
 * would otherwise give it too.
 */
export async function logInAs(browser: Browser, username: string, password: string): Promise<Page> {
  const context = await browser.newContext({
    baseURL: WEB_URL,
    storageState: { cookies: [], origins: [] },
  });
  const page = await context.newPage();
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password").fill(password);
  await page.getByRole("button", { name: "Log in" }).click();
  return page;
}
