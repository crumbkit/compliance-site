// The pinned standards and a row that the config names itself, drawn by the
// whole site.
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { Site } from "@/compliance-site/Site";
import { pinnedDocument } from "../../../headless/src/testPins.ts";
import { pinnedJson, pinnedUnknownJson } from "../../../tests/fixtures/compliance/pinned.ts";
import { rollUpSampleJson } from "../../../tests/fixtures/compliance/rollup.ts";

/** Draws the site at `hash` over `json`. */
async function drawAt(hash: string, json: unknown = pinnedJson()) {
  window.location.hash = hash;
  render(<Site source={{ read: async () => structuredClone(json) }} />);
  await screen.findByRole("heading", { level: 1 });
}

/** Goes to `hash`, which jsdom does not follow by itself. */
async function go(hash: string) {
  await act(async () => {
    window.location.hash = hash;
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
}

/** Returns the matrix's card. */
const matrix = () => screen.getByRole("region", { name: /Rules and checks by repository/ });

/** Returns the row of the matrix whose name starts with `name`. */
function rowOf(name: string) {
  const row = within(matrix())
    .getAllByRole("row")
    .find((each) => each.querySelector(".cs-name")?.textContent?.startsWith(name));
  if (row === undefined) throw new Error(`no row ${name}`);
  return row;
}

/** Returns the text of `name`'s cell in the acme repository `repository`. */
function cellOf(name: string, repository: string) {
  const at = pinnedDocument().repositories.findIndex((each) => each.name === `acme/${repository}`);
  return rowOf(name).querySelectorAll("td.cs-r")[at];
}

beforeEach(() => {
  window.location.hash = "";
  window.localStorage.clear();
});
afterEach(() => {
  window.location.hash = "";
});

describe("the section of the pinned standards", () => {
  it("stands above the written rules, with a chip and an age for each pin", async () => {
    await drawAt("#/");
    const headings = [...matrix().querySelectorAll("tr.cs-grp")].map((row) => row.textContent);
    expect(headings.at(-2)).toContain("Standards each repository pins");
    expect(headings.at(-1)).toContain("Written rules, one row per group");
    expect(cellOf("crumbkit", "anvil")?.textContent).toBe("0.6.165 behind");
    expect(cellOf("crumbkit", "garnet")?.textContent).toBe("0.6.174 behind0.7.1newest");
    expect(cellOf("crumbkit", "easel")?.textContent).toBe("not in report");
    expect(cellOf("crumbkit", "needle")?.textContent).toBe("–acme/needle, crumbkit: not used");
    expect(cellOf("crumbkit", "jar")?.querySelector(".cs-current")?.textContent).toBe("0.7.1");
    // An old pin is grey, and never in the colour of a stale rule.
    expect(cellOf("crumbkit", "anvil")?.querySelector(".cs-quiet")?.textContent).toBe("0.6.16");
    expect(matrix().querySelectorAll("div > .cs-chip.cs-stale")).toHaveLength(0);
  });

  it("is left out where a filter keeps the rows in one state, and on a page without pins", async () => {
    await drawAt("#/");
    const heading = () => within(matrix()).queryByText("Standards each repository pins");
    expect(heading()).not.toBeNull();
    await go("#/?tile=stale");
    expect(heading()).toBeNull();
    await go("#/?show=not_current");
    expect(heading()).toBeNull();
    await go("#/?by=language&line=Rust&state=stale");
    expect(heading()).toBeNull();
  });

  it("is absent from a page whose reports name no pins", async () => {
    await drawAt("#/", rollUpSampleJson);
    expect(screen.queryByText("Standards each repository pins")).toBeNull();
    expect(screen.queryByText("Standard pins")).toBeNull();
  });

  it("names above the table the standards whose newest version is not known", async () => {
    await drawAt("#/", pinnedUnknownJson(["python-standards"]));
    const line = "The newest version of 1 pinned standard is not known: python-standards.";
    expect(within(matrix()).getByText(line)).toBeTruthy();
    expect(cellOf("python-standards", "lantern")?.textContent).toBe("0c8ed8anewest unknown");
  });
});

describe("the By configuration card", () => {
  it("has a sentence for the pinned standards in place of counts", async () => {
    await drawAt("#/");
    const card = screen.getByRole("region", { name: "By configuration" });
    const line = within(card).getByRole("row", { name: /^Standard pins/ });
    expect(line.textContent).toBe(
      "Standard pinshow old the rules are that each repository follows1 of 8 repositories that use crumbkit pins its newest release. None pins the newest of every standard it uses.",
    );
    expect(line.querySelector("b")?.textContent).toBe("1 of 8");
    expect(within(line).queryByRole("link")).toBeNull();
  });
});

describe("a row that the config names itself", () => {
  it("opens a panel with each rule's state, sentence and pin, and closes it", async () => {
    await drawAt("#/");
    const cell = within(matrix()).getByRole("button", {
      name: "acme/inkwell, Wire types and schemas: stale, 2 of 3",
    });
    await userEvent.click(cell);
    const panel = screen.getByRole("region", { name: "Wire types and schemas for acme/inkwell" });
    expect(panel.textContent).toContain("2 of 3 members that reach inkwell are stale");
    const members = [...panel.querySelectorAll(".cs-mem")].map((each) => [
      each.querySelector(".cs-mono")?.textContent,
      each.querySelector(".cs-chip")?.textContent,
      each.querySelector("p")?.textContent,
      each.querySelector(".cs-val")?.textContent,
    ]);
    expect(members[0]).toEqual([
      "/rules/typescript-standards/BASE-21",
      "not reported",
      "Wire types and fixtures are generated from the published schema.",
      "no check bound · pins typescript-standards 59d74aa, 7 behind",
    ]);
    expect(members).toHaveLength(3);
    await userEvent.click(within(panel).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("region", { name: /Wire types and schemas for/ })).toBeNull();
  });

  it("is what the stale count of its concern leads to", async () => {
    await drawAt("#/");
    const link = screen.getByRole("link", {
      name: "Wire types and schemas, stale: 2 repositories",
    });
    await go(link.getAttribute("href") ?? "");
    const rows = [...matrix().querySelectorAll("td.cs-name")].map((each) => each.textContent);
    expect(rows).toHaveLength(1);
    expect(rows[0]).toContain("Wire types and schemas");
  });
});

describe("the card of the pinned standards on a repository's page", () => {
  it("lists each pin with the newest version and its age", async () => {
    await drawAt("#/repositories/acme%2Finkwell", pinnedUnknownJson(["rust-standards"]));
    const card = screen.getByRole("region", { name: "Standards it pins · 4" });
    const rows = within(card)
      .getAllByRole("row")
      .slice(1)
      .map((row) =>
        within(row)
          .getAllByRole("cell")
          .map((cell) => cell.textContent),
      );
    expect(rows).toEqual([
      ["crumbkit", "pinned 0.6.18", "newest 0.7.1", "3 behind"],
      ["repo-standards", "pinned 177cb9c", "newest ae5ca3b", "2 behind"],
      ["rust-standards", "pinned d721385", "newest unknown", "unknown"],
      ["typescript-standards", "pinned 59d74aa", "newest 857f028", "7 behind"],
    ]);
  });

  it("is absent where the report names no pinned standard", async () => {
    await drawAt("#/repositories/acme%2Fneedle");
    expect(screen.queryByRole("region", { name: /Standards it pins/ })).toBeNull();
  });
});
