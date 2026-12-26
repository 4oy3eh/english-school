// The teacher's "Settings › AI" page: the AI providers' order and which of
// them are on, kept by the server; an API without its key stays off. One test, at one width, because it
// changes the shared server's order; it puts the order back afterwards. The
// page's layout and axe at both widths are in `pages.spec.ts`; the queue's
// side of the order has its own tests (`crates/server/tests/ai.rs`).
import { type Locator, type Page, expect, test } from "@playwright/test";
import { storageStateOf } from "./env.ts";

test.skip(({ viewport }) => (viewport?.width ?? 0) < 1024, "Runs once, at desktop width");

/** The providers in the order the server starts with. */
const DEFAULT_ORDER = ["Claude Code", "OpenAI API", "Claude API", "Gemini API"];

/** The providers' rows on the page, in order. */
function rowsOf(page: Page): Locator {
  return page.getByRole("region", { name: "AI providers" }).getByRole("listitem");
}

/** Checks the rows name the providers in `order`. */
async function expectOrder(page: Page, order: string[]): Promise<void> {
  const rows = rowsOf(page);
  await expect(rows).toHaveCount(order.length);
  for (const [index, name] of order.entries()) {
    await expect(rows.nth(index)).toContainText(name);
  }
}

test.describe("teacher", () => {
  test.use({ storageState: storageStateOf("teacher") });

  test.afterEach(async ({ page }) => {
    // No API has its key on the test server, so only Claude Code can be on.
    const reset = await page.request.put("/api/ai/providers", {
      data: ["claude_code", "openai", "claude_api", "gemini"].map((name) => ({
        name,
        enabled: name === "claude_code",
      })),
    });
    expect(reset.status()).toBe(200);
  });

  test("the teacher reorders the providers and turns Claude Code off; a reload keeps it", async ({
    page,
  }) => {
    await page.goto("/teacher/settings");
    await expect(page).toHaveURL(/\/teacher\/settings\/ai$/);
    await expect(page.getByRole("heading", { level: 1, name: "Settings" })).toBeVisible();
    await expectOrder(page, DEFAULT_ORDER);
    // No skill came by and no API is set up on the test server.
    await expect(page.getByRole("note")).toContainText("AI tasks wait");
    await expect(rowsOf(page).nth(0)).toContainText("it has not asked for work yet");
    await expect(rowsOf(page).nth(1)).toContainText("OPENAI_API_KEY");
    await expect(rowsOf(page).nth(1)).toContainText("cannot be turned on");
    const openai = page.getByRole("switch", { name: "OpenAI API" });
    await expect(openai).toBeDisabled();
    await expect(openai).not.toBeChecked();
    await expect(page.getByRole("button", { name: "Move Claude Code up" })).toBeDisabled();

    await page.getByRole("button", { name: "Move Gemini API up" }).click();
    await expectOrder(page, ["Claude Code", "OpenAI API", "Gemini API", "Claude API"]);
    const claudeCode = page.getByRole("switch", { name: "Claude Code" });
    await claudeCode.click();
    await expect(claudeCode).not.toBeChecked();
    await expect(rowsOf(page).nth(0)).toContainText("Off: it gets no tasks.");
    await expect(page.getByText("Claude Code is off.")).toBeAttached();

    // Wait until the server has both changes, then read them back.
    await expect
      .poll(async () => {
        const providers = (await (await page.request.get("/api/ai/providers")).json()) as {
          name: string;
          enabled: boolean;
        }[];
        return providers.map(({ name, enabled }) => `${name}:${enabled}`).join(" ");
      })
      .toBe("claude_code:false openai:false gemini:false claude_api:false");
    await page.reload();
    await expectOrder(page, ["Claude Code", "OpenAI API", "Gemini API", "Claude API"]);
    await expect(page.getByRole("switch", { name: "Claude Code" })).not.toBeChecked();
  });
});
