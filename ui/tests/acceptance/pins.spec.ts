// The pinned standards and a row that the config names itself, in Chromium
// and in WebKit: the matrix's section, the panel, the summary's lines and the
// card on a repository's page, at desktop and phone width.
import { pathToFileURL } from "node:url";
import { type Browser, chromium, expect, type Page, webkit } from "@playwright/test";
import { pinnedJson, pinnedUnknownJson } from "../fixtures/compliance/pinned";
import { expectNoAccessibilityViolations, test } from "./checks";
import { pageWith } from "./pages";

const known = pathToFileURL(pageWith(pinnedJson())).href;
const unknown = pathToFileURL(pageWith(pinnedUnknownJson())).href;

/** Checks the page with axe, and that nothing but the matrix scrolls sideways. */
async function expectSound(page: Page) {
  await expectNoAccessibilityViolations(page);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
}

for (const [name, engine] of [
  ["Chromium", chromium],
  ["WebKit", webkit],
] as const) {
  test.describe(name, () => {
    let browser: Browser;
    test.beforeAll(async () => {
      browser = await engine.launch();
    });
    test.afterAll(async () => {
      await browser.close();
    });

    /** Opens `url` in a window of `width` with the project's colours. */
    async function open(url: string, width: number, colorScheme: "light" | "dark") {
      const context = await browser.newContext({
        colorScheme,
        viewport: { width, height: 900 },
      });
      const page = await context.newPage();
      const errors: string[] = [];
      page.on("console", (message) => {
        if (message.type() === "error") errors.push(message.text());
      });
      await page.goto(url);
      return { page, errors };
    }

    for (const width of [1440, 390]) {
      const phone = width === 390;

      test(`the matrix shows the pinned standards at ${width} px`, async ({ colorScheme }) => {
        const { page, errors } = await open(
          `${known}#/`,
          width,
          colorScheme === "dark" ? "dark" : "light",
        );
        const heading = phone ? "Pinned standards" : "Standards each repository pins";
        await expect(page.getByText(heading, { exact: true })).toBeVisible();
        const row = page.getByRole("row").filter({ hasText: "counts releases" });
        await expect(row.getByText("5 behind").first()).toBeVisible();
        await expect(row.getByText("not in report").first()).toBeAttached();
        await expect(row.getByText("counts releases")).toBeVisible({ visible: !phone });
        const chip = (text: string) =>
          row
            .getByText(text, { exact: true })
            .first()
            .evaluate((each) => {
              const style = getComputedStyle(each);
              return `${style.color} ${style.backgroundColor}`;
            });
        expect(await chip("0.6.16")).not.toBe(await chip("0.7.1"));
        if (!phone) {
          // The fourteen repositories fit beside the name column.
          const name = await row.getByRole("cell").first().boundingBox();
          expect(name?.width).toBeCloseTo(170, 0);
          // Each rule's id under the named row's title stands on one line.
          const lines = await page
            .locator(".cs-ids-names", { hasText: "SVC-3" })
            .evaluate((each) => {
              const text = each.firstChild;
              return ["KIT-4", "BASE-21", "SVC-3"].map((id) => {
                const at = text?.textContent?.indexOf(id) ?? -1;
                const range = document.createRange();
                if (text === null || at < 0) return 0;
                range.setStart(text, at);
                range.setEnd(text, at + id.length);
                return new Set([...range.getClientRects()].map((rect) => rect.top)).size;
              });
            });
          expect(lines).toEqual([1, 1, 1]);
          const hidden = await page
            .locator(".cs-scroll")
            .evaluate((each) => each.scrollWidth - each.clientWidth);
          expect(hidden).toBe(0);
        }
        await expectSound(page);
        expect(errors).toEqual([]);
        await page.context().close();
      });

      test(`the stale count of a named row leads to its panel at ${width} px`, async ({
        colorScheme,
      }) => {
        const { page } = await open(`${known}#/`, width, colorScheme === "dark" ? "dark" : "light");
        await page
          .getByRole("link", { name: "Wire types and schemas, stale: 2 repositories" })
          .click();
        await expect(page.getByRole("status")).toContainText(
          "the 1 Wire types and schemas row where hammer or inkwell is stale",
        );
        await page
          .getByRole("button", { name: "acme/hammer, Wire types and schemas: stale, 1 of 3" })
          .press("Enter");
        const panel = page.getByRole("region", { name: "Wire types and schemas for acme/hammer" });
        await expect(panel).toBeVisible();
        await expect(
          panel.getByText("no check bound · pins typescript-standards 0531f36, 8 behind"),
        ).toBeVisible();
        await expectSound(page);
        await panel.getByRole("button", { name: "Close" }).click();
        await expect(panel).toHaveCount(0);
        await page.context().close();
      });

      test(`an unknown newest version reads the same everywhere at ${width} px`, async ({
        colorScheme,
      }) => {
        const { page } = await open(
          `${unknown}#/`,
          width,
          colorScheme === "dark" ? "dark" : "light",
        );
        await expect(
          page.getByText("The newest version of 5 pinned standards is not known:").last(),
        ).toBeVisible();
        await expect(page.getByText("newest unknown").first()).toBeAttached();
        const matrix = page.locator("section[aria-labelledby=matrix-heading]");
        await expect(matrix.getByText("7c9a757", { exact: true })).toBeAttached();
        await expectSound(page);
        await page.goto(`${unknown}#/repositories/acme%2Finkwell`);
        const card = page.getByRole("region", { name: "Standards it pins · 4" });
        await expect(card.locator(".cs-chip")).toHaveText(Array(4).fill("unknown"));
        await expectSound(page);
        await page.context().close();
      });

      test(`a repository's page lists what it pins at ${width} px`, async ({ colorScheme }) => {
        const { page } = await open(
          `${known}#/repositories/acme%2Finkwell`,
          width,
          colorScheme === "dark" ? "dark" : "light",
        );
        const card = page.getByRole("region", { name: "Standards it pins · 4" });
        await expect(card.getByRole("row").filter({ hasText: "crumbkit" })).toContainText("0.6.18");
        await expect(card.locator(".cs-chip")).toHaveText([
          "3 behind",
          "2 behind",
          "1 behind",
          "7 behind",
        ]);
        await expectSound(page);
        await page.context().close();
      });
    }

    test("a phone scrolls the table sideways and keeps the names in place", async () => {
      const { page } = await open(`${known}#/`, 390, "light");
      const scroll = page.locator(".cs-scroll");
      const name = page.getByRole("cell", { name: /^crumbkit/ }).first();
      const before = await name.boundingBox();
      const moved = await scroll.evaluate((each) => {
        each.scrollLeft = 300;
        return each.scrollLeft;
      });
      expect(moved).toBe(300);
      expect((await name.boundingBox())?.x).toBe(before?.x);
      await page.context().close();
    });
  });
}
