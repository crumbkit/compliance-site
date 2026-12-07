// A contains rule whose expressions no report checked, as the signed mockup
// draws it: the Compliance matrix, a group cell's panel and the Rules page say
// "not checked". The stored view of compliance-site 0.1.0 is read once from
// its old key and kept under the new one.
import { pathToFileURL } from "node:url";
import { type Browser, chromium, expect, type Page, webkit } from "@playwright/test";
import { uncheckedGroupedSampleJson } from "../fixtures/compliance/grouped";
import {
  sampleJson,
  UNCHECKED_REPOSITORY,
  uncheckedSampleJson,
} from "../fixtures/compliance/sample";
import { expectNoAccessibilityViolations, test } from "./checks";
import { pageWith } from "./pages";

const unchecked = pageWith(uncheckedSampleJson());

const grouped = pageWith(uncheckedGroupedSampleJson());

const sample = pageWith(sampleJson);

/** The matrix card. */
function matrix(page: Page) {
  return page.getByRole("region", { name: /by repository/i });
}

test("the matrix says not checked under a current contains cell whose expressions no report checked", async ({
  page,
}) => {
  await page.goto(`${pathToFileURL(unchecked).href}#/`);
  const commands = matrix(page).locator("tr", {
    hasText: "Each AGENTS.md holds a Commands section",
  });
  const link = commands.getByRole("link", {
    name: `${UNCHECKED_REPOSITORY}, Each AGENTS.md holds a Commands section: current, expressions not checked`,
  });
  await expect(link).toBeVisible();
  const cell = link.locator("xpath=ancestor::td");
  await expect(cell.locator(".cs-cap")).toHaveText("not checked");
  await expect(cell.locator(".cs-cap.cs-bad")).toHaveCount(0);
  const readme = matrix(page).locator("tr", { hasText: "Each README holds" });
  await expect(readme.locator("td", { hasText: "2 lacking" })).toHaveCount(1);
  await expect(readme.locator("td", { hasText: "not checked" })).toHaveCount(1);
  await expectNoAccessibilityViolations(page);
});

test("the Rules page names the repository whose report did not check a current contains rule", async ({
  page,
}) => {
  await page.goto(`${pathToFileURL(unchecked).href}#/rules`);
  const rules = page.locator("table.cs-rt").first();
  await expect(rules.locator("tr", { hasText: "/rules/docs/agents-commands" })).toContainText(
    `${UNCHECKED_REPOSITORY}: not checked`,
  );
  const readme = rules.locator("tr", { hasText: "/rules/docs/readme-sections" });
  await expect(readme).toContainText("web-portal: 2 lacking");
  await expect(readme).not.toContainText("not checked");
});

test("a group cell's panel says not checked for a member whose expressions no report checked", async ({
  page,
}) => {
  await page.goto(`${pathToFileURL(grouped).href}#/`);
  const budgets = matrix(page)
    .locator("tr")
    .filter({ hasText: /^Documentation budgets/ });
  await budgets.getByRole("button").last().click();
  const panel = page.locator(".cs-panel");
  const member = panel.locator(".cs-mem", { hasText: "/rules/standards/agents-md" });
  await expect(member.locator(".cs-val")).toHaveText("not checked");
});

for (const [name, engine] of [
  ["Chromium", chromium],
  ["WebKit", webkit],
] as const) {
  test(`in ${name}, a view stored under the old key is read once, moved to the new key and removed`, async () => {
    const oldKey = "flightdeck.compliance.view.platform-standard";
    const newKey = "compliance-site.view.platform-standard";
    const view = { v: 1, removed: ["web-portal"], hidden: [] };
    const browser: Browser = await engine.launch();
    try {
      const page = await browser.newPage();
      await page.goto(`${pathToFileURL(sample).href}#/`);
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      await page.evaluate(
        ([key, text]) => {
          window.localStorage.clear();
          window.localStorage.setItem(key, text);
        },
        [oldKey, JSON.stringify(view)] as const,
      );
      await page.goto("about:blank");
      await page.goto(`${pathToFileURL(sample).href}#/`);
      const heads = matrix(page).locator("thead th.cs-r a");
      await expect(heads.filter({ hasText: /^payments-api$/ })).toBeVisible();
      await expect(heads.filter({ hasText: /^web-portal$/ })).toHaveCount(0);
      const stored = await page.evaluate(
        ([before, after]) => [
          window.localStorage.getItem(before),
          window.localStorage.getItem(after),
        ],
        [oldKey, newKey] as const,
      );
      expect(stored[0]).toBeNull();
      expect(JSON.parse(stored[1] ?? "null")).toEqual(view);
    } finally {
      await browser.close();
    }
  });
}
