// The cells of trew's own report in real browsers (the opted-out mockup): an
// opted-out, n/a or not reported cell shows its reason when the pointer
// rests on it or its link takes the focus, and hides it otherwise.

import { pathToFileURL } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { declaredSampleJson } from "../fixtures/compliance/sample";
import { expectNoAccessibilityViolations, test } from "./checks";
import { pageWith } from "./pages";

const declared = pageWith(declaredSampleJson());

/** Opens the written rules of the declared sample's Compliance page and returns the cell of `rule` whose link's name matches `state`. */
async function cellOf(page: Page, rule: string, state: RegExp): Promise<Locator> {
  await page.goto(`${pathToFileURL(declared).href}#/`);
  await page.getByRole("button", { name: /^Show \d+ written rules/ }).click();
  const matrix = page.getByRole("region", { name: /Rules and checks by repository/ });
  const row = matrix.getByRole("row").filter({ hasText: rule });
  return row.getByRole("cell").filter({ has: page.getByRole("link", { name: state }) });
}

test("resting the pointer on an opted-out cell shows its reason, and moving away hides it", async ({
  page,
}) => {
  const cell = await cellOf(page, "rust-standards DUR-1", /opted out/);
  const tip = cell.getByRole("tooltip");
  await expect(tip).toBeHidden();
  await cell.hover();
  await expect(tip).toBeVisible();
  await expect(tip).toContainText("Opted out");
  await expect(tip).toContainText("declared in standards.toml");
  await page.getByRole("heading", { level: 1 }).hover();
  await expect(tip).toBeHidden();
});

test("focusing the link of an n/a cell from the keyboard shows its reason", async ({ page }) => {
  const cell = await cellOf(page, "rust-standards DUR-1", /not applicable/);
  const tip = cell.getByRole("tooltip");
  await expect(tip).toBeHidden();
  await cell.getByRole("link").focus();
  await expect(tip).toBeVisible();
  await expect(tip).toContainText("Not applicable");
  await expect(tip).toContainText("trew, from the map's profiles");
  await page.keyboard.press("Tab");
  await expect(tip).toBeHidden();
});

test("the Compliance page with trew's reports passes axe", async ({ page }) => {
  await page.goto(`${pathToFileURL(declared).href}#/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expectNoAccessibilityViolations(page);
});

test("at phone width the blue Opted out · n/a tile comes last across the row, under the bar", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(`${pathToFileURL(declared).href}#/`);
  const bar = page.getByRole("img", { name: /opted out or n\/a/ });
  await expect(bar).toBeVisible();
  const tiles = page.getByRole("group", { name: "Filter the matrix by state" });
  const blue = tiles.getByRole("button", { name: /^Opted out · n\/a/ });
  await expect(blue).toContainText("Counts as green");
  const across = await tiles.boundingBox();
  const box = await blue.boundingBox();
  expect(box?.width).toBeGreaterThan((across?.width ?? 0) - 2);
  await expect(tiles.getByRole("button").last()).toHaveText(/^Opted out · n\/a/);
  const figure = await blue.locator(".cs-big").boundingBox();
  const caption = await blue.getByText("Counts as green").boundingBox();
  expect(caption?.y ?? 0).toBeGreaterThanOrEqual((figure?.y ?? 0) + (figure?.height ?? 0) - 1);
});
