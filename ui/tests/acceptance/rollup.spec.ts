// The roll-ups of a page built from a compliance-site/config/v2 file, in
// real browsers: a count narrows the matrix, Show all rows brings every row
// back, and the page passes axe and fits a phone.
import { pathToFileURL } from "node:url";
import { expect, type Page } from "@playwright/test";
import {
  rollUpPrivateJson,
  rollUpSampleJson,
  rollUpUnreportedJson,
} from "../fixtures/compliance/rollup";
import { expectNoAccessibilityViolations, test } from "./checks";
import { pageWith } from "./pages";

const path = pageWith(rollUpSampleJson);

/** Opens the Compliance page and returns the matrix. */
async function open(page: Page) {
  await page.goto(`${pathToFileURL(path).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("example compliance");
  return page.getByRole("region", { name: /Rules and checks by repository/ });
}

test("pressing a count shows the rows and the repositories it stands for, and Show all rows clears it", async ({
  page,
}) => {
  const matrix = await open(page);
  const heads = matrix.getByRole("columnheader").getByRole("link");
  await expect(heads).toHaveCount(6);
  await page.getByRole("link", { name: "Rust, stale: 2 repositories" }).click();
  await expect(heads).toHaveText(["example/ferry", "example/lantern"]);
  await expect(
    matrix.getByRole("cell", { name: "Time comes from one clock", exact: true }),
  ).toBeVisible();
  await expect(matrix.getByRole("cell", { name: /README/ })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Rules", exact: true })).toBeFocused();
  await expect(page.getByRole("heading", { name: "Rules", exact: true })).toBeInViewport();
  await page.getByRole("button", { name: "Show all rows" }).click();
  await expect(heads).toHaveCount(6);
  await expect(page.getByText("Rust · Stale")).toHaveCount(0);
});

test("the browser's Back button returns to the whole matrix", async ({ page }) => {
  const matrix = await open(page);
  await page.getByRole("link", { name: "Services, failing: 1 repository" }).click();
  await expect(matrix.getByRole("columnheader").getByRole("link")).toHaveText(["example/charts"]);
  await page.goBack();
  await expect(matrix.getByRole("columnheader").getByRole("link")).toHaveCount(6);
});

test("the list of repositories left out opens from the keyboard", async ({ page }) => {
  await open(page);
  const reason = page.getByText("They are archived.");
  await expect(reason).toBeHidden();
  await page.getByText("4 repositories left out").focus();
  await page.keyboard.press("Enter");
  await expect(reason).toBeVisible();
});

const withPrivate = pageWith(rollUpPrivateJson(5));
const unreported = pageWith(rollUpUnreportedJson(["/rules/rust/fuzz", "/rules/rust/spawn"]));

test("the page says how many rules are in no count, and each repository's page lists those its report names", async ({
  page,
}) => {
  const base = pathToFileURL(unreported).href;
  await page.goto(`${base}#/`);
  await expect(
    page.getByText("2 more rules have no check and no opt-out in any report"),
  ).toBeVisible();
  for (const name of ["example/cabin", "example/ferry"]) {
    await page.goto(`${base}#/repositories/${encodeURIComponent(name)}`);
    const card = page.getByRole("region", { name: "Not reported, not in the matrix · 2" });
    await expect(card.getByRole("listitem")).toHaveText(["rust fuzz", "rust spawn"]);
  }
  // No report of lantern names such a rule, as with a report in an older
  // format, and notes has no report.
  for (const name of ["example/lantern", "example/notes"]) {
    await page.goto(`${base}#/repositories/${encodeURIComponent(name)}`);
    await expect(page.getByRole("heading", { level: 1 })).toContainText(name);
    await expect(page.getByText("Not reported, not in the matrix")).toHaveCount(0);
  }
});

for (const width of [1280, 390]) {
  test(`the page that names rules in no count passes axe and fits a ${width} px window`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.goto(`${pathToFileURL(unreported).href}#/`);
    await expect(page.getByText("2 more rules have no check and no opt-out")).toBeVisible();
    await expectNoAccessibilityViolations(page);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    expect(overflow).toBeLessThanOrEqual(0);
  });

  test(`the open list that ends with private repositories passes axe and fits a ${width} px window`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.goto(`${pathToFileURL(withPrivate).href}#/`);
    await page.getByText("9 repositories left out").click();
    const last = page.getByRole("listitem").filter({ hasText: "private" });
    await expect(last).toHaveText("This page leaves out 5 private repositories.");
    await expect(last).toHaveCSS("font-weight", "400");
    await expectNoAccessibilityViolations(page);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    expect(overflow).toBeLessThanOrEqual(0);
  });

  test(`the page passes axe and is no wider than a ${width} px window, whole and narrowed`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 844 });
    await open(page);
    const overflow = () =>
      page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    await page.getByText("4 repositories left out").click();
    await expectNoAccessibilityViolations(page);
    expect(await overflow()).toBeLessThanOrEqual(0);
    await page.getByRole("link", { name: "Rust, stale: 2 repositories" }).click();
    await expect(page.getByRole("button", { name: "Show all rows" })).toBeVisible();
    await expectNoAccessibilityViolations(page);
    expect(await overflow()).toBeLessThanOrEqual(0);
  });
}
