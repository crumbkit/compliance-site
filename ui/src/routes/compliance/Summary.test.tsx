// The summary of a page built from a compliance-site/config/v2 file, drawn
// by the whole site: a count narrows the matrix through the page's address,
// and every text of the config and of a report is drawn as text.
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { Site } from "@/compliance-site/Site";
import {
  rollUpDocument,
  rollUpSampleJson,
  rollUpSampleOf,
} from "../../../tests/fixtures/compliance/rollup.ts";
import { sampleJson } from "../../../tests/fixtures/compliance/sample.ts";
import { chosenCount, filtersAddress } from "./filters.ts";

/** Draws the site at `hash` over `json`. */
async function drawAt(hash: string, json: unknown = rollUpSampleJson) {
  window.location.hash = hash;
  const view = render(<Site source={{ read: async () => structuredClone(json) }} />);
  await screen.findByRole("heading", { level: 1 });
  return view;
}

/** Follows `link`, whose hash jsdom does not follow by itself when it only differs in its query. */
async function follow(link: HTMLElement) {
  await act(async () => {
    window.location.hash = link.getAttribute("href") ?? "";
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
}

/** Returns the repositories that head the matrix's columns. */
function matrixColumns() {
  const card = screen.getByRole("region", { name: /Rules and checks by repository/ });
  return within(card)
    .getAllByRole("columnheader")
    .slice(2)
    .map((head) => within(head).getAllByRole("link")[0]?.textContent);
}

beforeEach(() => {
  window.location.hash = "";
  window.localStorage.clear();
});
afterEach(() => {
  window.location.hash = "";
});

describe("the summary of the Compliance page", () => {
  it("draws the coverage statement and the four roll-ups", async () => {
    await drawAt("#/");
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("example compliance");
    const covers = screen.getByRole("region", { name: "What this page covers" });
    expect(covers.textContent).toContain("This page covers 6 example repositories.");
    const items = covers.querySelectorAll("li");
    expect([...items].map((item) => item.textContent)).toEqual([
      "example/postcards: It holds only a README.",
      "example/attic, example/kite and example/raft: They are archived.",
    ]);
    for (const name of ["By language", "By tool or service", "By configuration", "By repository"]) {
      expect(screen.getByRole("region", { name })).toBeTruthy();
    }
    expect(screen.getByText("No shell standard exists.", { exact: false })).toBeTruthy();
  });

  it("draws nothing of it on a page built from a v1 config", async () => {
    await drawAt("#/", sampleJson);
    expect(screen.queryByRole("region", { name: "What this page covers" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Summary" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Rules" })).toBeNull();
  });

  it("links a count that is not zero and draws a zero as text", async () => {
    await drawAt("#/");
    const card = screen.getByRole("region", { name: "By language" });
    expect(within(card).getByRole("link", { name: "Rust, stale: 2 repositories" })).toBeTruthy();
    expect(within(card).queryByRole("link", { name: /Rust, failing/ })).toBeNull();
  });

  it("narrows the matrix to a pressed count, names it and moves the focus there", async () => {
    await drawAt("#/?group=&rows=shared");
    await follow(screen.getByRole("link", { name: "Rust, stale: 2 repositories" }));
    expect(screen.getByRole("status").textContent).toContain(
      "Rust · Stale: the 2 Rust rows where ferry or lantern is stale or not reported",
    );
    expect(matrixColumns()).toEqual(["example/ferry", "example/lantern"]);
    expect(screen.queryByRole("button", { name: /written rules/ })).toBeNull();
    for (const name of ["Shared rules", "All rules"]) {
      expect(screen.getByRole("button", { name }).getAttribute("aria-pressed")).toBe("false");
    }
    expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Rules" }));
  });

  it("shows every row and repository again after Show all rows", async () => {
    await drawAt("#/?by=language&line=Rust&state=stale");
    await userEvent.click(screen.getByRole("button", { name: "Show all rows" }));
    expect(screen.queryByRole("status")).toBeNull();
    expect(matrixColumns()).toHaveLength(6);
    expect(window.location.hash).toBe("#/?rows=all");
  });

  it("ends a count's filter when a tile or the Rows choice is pressed", async () => {
    await drawAt("#/?by=language&line=Rust&state=stale");
    await userEvent.click(screen.getByRole("button", { name: /^Stale/ }));
    expect(window.location.hash).toBe("#/?tile=stale");
  });

  it("ignores a count the document does not have", async () => {
    await drawAt("#/?by=language&line=Cobol&state=stale");
    expect(screen.queryByRole("status")).toBeNull();
    expect(matrixColumns()).toHaveLength(6);
  });

  it("draws markup and control characters of the config and of a report as text", async () => {
    const hostile = '<img src=x onerror="alert(1)">\u001b[31m&amp;';
    const document = rollUpDocument();
    const line = document.rollups?.languages[0];
    const concern = document.rollups?.concerns[3];
    const left = document.left_out?.[0];
    const column = document.repositories[4];
    const row = document.rows.find((each) => each.id === "/rules/rust/clock");
    if (!(line && concern && left && column?.source && row)) throw new Error("the sample changed");
    document.title = `example${hostile}`;
    line.name = `Rust${hostile}`;
    line.detail = `detail${hostile}`;
    concern.reason = `reason${hostile}`;
    left.reason = `left${hostile}`;
    left.repositories = [`example/${hostile}`];
    column.source.artifact = `artifact${hostile}`;
    row.requirement = `clock${hostile}`;
    const search = `?by=language&line=${encodeURIComponent(line.name)}&state=stale`;
    const { container } = await drawAt(`#/${search}`, rollUpSampleOf(document));
    expect(container.querySelectorAll("img")).toHaveLength(0);
    for (const start of ["example", "Rust", "detail", "reason", "left", "artifact", "clock"]) {
      expect(container.textContent).toContain(`${start}${hostile}`);
    }
    expect(screen.getByRole("status").textContent).toContain(`Rust${hostile} · Stale`);
  });
});

describe("the address of a count", () => {
  it("names the card, the line and the state, and reads back", () => {
    const choice = { by: "concern", line: "CI & tests?", state: "opted_out" } as const;
    const search = filtersAddress.format({ ...filtersAddress.parse(""), ...choice });
    expect(chosenCount(filtersAddress.parse(search))).toEqual(choice);
  });

  it("is none when the card or the state is missing or unknown", () => {
    expect(chosenCount(filtersAddress.parse("?by=language&line=Rust"))).toBeNull();
    expect(chosenCount(filtersAddress.parse("?by=planet&line=Rust&state=stale"))).toBeNull();
    expect(chosenCount(filtersAddress.parse("?line=Rust&state=stale"))).toBeNull();
  });
});
