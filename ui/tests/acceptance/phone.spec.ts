// Every page at 390 px wide, the width of signed artboards 53, 56 and 73:
// no page is wider than the window, the Rules page and a repository's page
// stack, and the controls can be pressed.
import { pathToFileURL } from "node:url";
import { type ComplianceDocument, parseDocument } from "@crumbkit/compliance-headless/document";
import { expect, type Locator, type Page } from "@playwright/test";
import { groupedSampleJson } from "../fixtures/compliance/grouped";
import {
  refusedSampleJson,
  sampleJson,
  trewSampleJson,
  trialSampleJson,
  v3SampleJson,
} from "../fixtures/compliance/sample";
import { expectNoAccessibilityViolations, test } from "./checks";
import { pageWith } from "./pages";

const WIDTH = 390;

test.use({ viewport: { width: WIDTH, height: 844 } });

const BASE_24 = "/rules/rust-standards/BASE-24";

const sample = pageWith(sampleJson);

const trew = pageWith(trewSampleJson());

/** Returns the address of `repository`'s page, with `rule` selected when there is one. */
function repositoryHash(repository: string, rule: string | null = null): string {
  const selected = rule === null ? "" : `?rule=${encodeURIComponent(rule)}`;
  return `#/repositories/${encodeURIComponent(repository)}${selected}`;
}

/** Returns the addresses of the Compliance page, the Rules page, and each repository's page alone and with each rule that reaches it selected. */
function addresses(document: ComplianceDocument): string[] {
  return [
    "#/",
    "#/rules",
    ...document.repositories.flatMap((column, index) => [
      repositoryHash(column.name),
      ...document.rows
        .filter((row) => row.cells[index]?.state !== "absent")
        .map((row) => repositoryHash(column.name, row.id)),
    ]),
  ];
}

/** Opens `hash` of the page at `path`. */
async function open(page: Page, path: string, hash: string) {
  await page.goto(`${pathToFileURL(path).href}${hash}`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
}

/** Returns where `element` is on the page, failing the test when it draws nothing. */
async function boxOf(element: Locator) {
  const box = await element.boundingBox();
  if (box === null) throw new Error("the element draws nothing");
  return box;
}

/** Returns where the first line of `element`'s text starts, from the window's left edge. */
async function textStart(element: Locator): Promise<number> {
  return element.evaluate((node) => {
    const range = document.createRange();
    range.selectNodeContents(node);
    return Math.round(range.getClientRects()[0]?.left ?? -1);
  });
}

for (const [label, json] of [
  ["the sample", sampleJson],
  ["trew's reports", trewSampleJson()],
  ["a refused report", refusedSampleJson()],
  ["trial rows", trialSampleJson()],
  ["the v3 checkers", v3SampleJson()],
  ["a grouped matrix", groupedSampleJson()],
] as const) {
  test(`no page of ${label} is wider than the window`, async ({ page }) => {
    test.slow();
    const path = pageWith(json);
    const wide: string[] = [];
    for (const hash of addresses(parseDocument(json))) {
      await open(page, path, hash);
      const more = page.getByRole("button", { name: /^Show \d+ more rules/ });
      if (await more.isVisible()) await more.click();
      const width = await page.evaluate(() => document.documentElement.scrollWidth);
      if (width > WIDTH) wide.push(`${hash}: ${width} px`);
    }
    expect(wide).toEqual([]);
  });
}

test("a rule in a repository's measured rules can be pressed, and its detail comes first", async ({
  page,
}) => {
  await open(page, sample, repositoryHash("data-pipeline"));
  const measured = page.getByRole("region", { name: /Rules measured at/ });
  // Playwright presses only what no other element covers.
  await measured.getByRole("button").nth(1).click();
  const detail = page.getByRole("region", {
    name: "Current · Agent context stays under 1,000 words",
  });
  await expect(detail).toBeVisible();
  const [first, then] = [await boxOf(detail), await boxOf(measured)];
  expect(first.y + first.height).toBeLessThanOrEqual(then.y);
  expect(first.width).toBe(then.width);
});

test("each row of a repository's tables shows its name and state, then its measure under them", async ({
  page,
}) => {
  await open(page, sample, repositoryHash("data-pipeline"));
  const row = page
    .getByRole("region", { name: /Rules measured at/ })
    .locator("tbody tr")
    .first();
  const [name, , measure, state] = await row.locator("td").all();
  if (name === undefined || measure === undefined || state === undefined)
    throw new Error("no cells");
  const [named, measured, chip] = [await boxOf(name), await boxOf(measure), await boxOf(state)];
  expect(chip.x).toBeGreaterThanOrEqual(named.x + named.width);
  expect(chip.y).toBeLessThan(named.y + named.height);
  expect(measured.y).toBeGreaterThanOrEqual(named.y + named.height);
});

test("the Rules page's filters wrap, and its sort buttons and filters are 44 px tall", async ({
  page,
}) => {
  await open(page, sample, "#/rules");
  const filters = page.getByRole("group").getByRole("button");
  for (const button of await filters.all()) {
    const box = await boxOf(button);
    expect(box.height).toBeGreaterThanOrEqual(44);
    expect(box.x + box.width).toBeLessThanOrEqual(WIDTH);
  }
  const rules = page.getByRole("region", { name: /^Rules · / });
  const sort = rules.getByRole("button", { name: /^Rule/ });
  expect((await boxOf(sort)).height).toBeGreaterThanOrEqual(44);
  // A rule's caption starts where its name does, under the repositories.
  const rule = rules.locator("tbody tr").filter({ hasText: "data-pipeline: " }).first();
  const caption = rule.getByText(/^data-pipeline: /);
  expect(await textStart(caption)).toBe(await textStart(rule.locator("td").first()));
  await sort.click();
  await expect(rules).toContainText("Sorted by rule, A to Z");
});

test("a report's age and its number of rules say what they are, which the hidden headings said", async ({
  page,
}) => {
  await open(page, sample, "#/rules");
  const reports = page.getByRole("region", { name: /Reports by repository/ });
  const line = reports.locator("tbody tr").filter({ hasText: "data-pipeline" });
  await expect(line.getByText("6 h old")).toBeVisible();
  await expect(line.getByText("9 rules")).toBeVisible();
  await page.setViewportSize({ width: 1280, height: 900 });
  await expect(line).toHaveText(/6 h\s*9\s*current/, { useInnerText: true });
});

for (const [label, hash] of [
  ["Compliance", "#/"],
  ["Rules", "#/rules"],
  ["repository", repositoryHash("data-pipeline", BASE_24)],
] as const) {
  test(`the ${label} page passes axe at phone width`, async ({ page }) => {
    await open(page, trew, hash);
    await expectNoAccessibilityViolations(page);
  });
}
