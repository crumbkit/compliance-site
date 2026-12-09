// The headings count the checks that are not readable, and a repository's
// page gives the limit its report judged it by, on the desktop and at 390 px.
import { pathToFileURL } from "node:url";
import { expect, type Page } from "@playwright/test";
import { limitsSampleJson, sampleJson } from "../fixtures/compliance/sample";
import { test } from "./checks";
import { pageWith } from "./pages";

const limits = pageWith(limitsSampleJson());
const sample = pageWith(sampleJson);

/** Opens `hash` of the page at `path` and returns its heading's text. */
async function heading(page: Page, path: string, hash: string): Promise<string> {
  await page.goto(`${pathToFileURL(path).href}${hash}`);
  const h1 = page.getByRole("heading", { level: 1 });
  await expect(h1).toBeVisible();
  return (await h1.textContent()) ?? "";
}

/** Returns the Checker cell of the word limit's row in the measured rules of the repository page now open. */
function limitChecker(page: Page) {
  return page.locator("td.cs-kind", { hasText: /^budget · words · / });
}

for (const width of [1280, 390]) {
  test.describe(`at ${width} px`, () => {
    test.use({ viewport: { width, height: 844 } });

    test("the Compliance page's heading counts the check that is not readable", async ({
      page,
    }) => {
      expect(await heading(page, limits, "#/")).toMatch(
        /, 1 is not readable, and 1 repository sent no report$/,
      );
      expect(await heading(page, sample, "#/")).not.toContain("not readable");
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
        width,
      );
    });

    test("a repository's heading counts its check that is not readable", async ({ page }) => {
      expect(await heading(page, limits, "#/repositories/infra-terraform")).toBe(
        "infra-terraform fails nothing, and 1 of its checks is not readable",
      );
      expect(await heading(page, sample, "#/repositories/infra-terraform")).toBe(
        "infra-terraform passes every check",
      );
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
        width,
      );
    });

    test("a repository's page gives the limit that judged it beside the shared one", async ({
      page,
    }) => {
      await heading(page, limits, "#/repositories/payments-api");
      await expect(limitChecker(page)).toHaveText(
        "budget · words · max 2,000 here, shared limit 1,000",
      );
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
        width,
      );
      await heading(page, sample, "#/repositories/payments-api");
      await expect(limitChecker(page)).toHaveText("budget · words · max 1,000");
    });
  });
}
