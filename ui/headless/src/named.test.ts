import { describe, expect, it } from "vitest";
import { complianceView } from "./compliance.ts";
import type { ComplianceDocument } from "./document.ts";
import { matrixRows } from "./matrix.ts";
import { namedLine, namedPanel } from "./named.ts";
import { matrixLayout } from "./shown.ts";
import { rollUpRows, summaryView } from "./summary.ts";
import { pinnedDocument, WIRE, withUnknownNewest } from "./testPins.ts";

/** Returns the index of the repository `name`. */
function at(document: ComplianceDocument, name: string): number {
  return document.repositories.findIndex((each) => each.name === `acme/${name}`);
}

/** Returns the matrix row that the config names itself. */
function wireRow(document = pinnedDocument()) {
  const row = matrixRows(document).find((each) => each.named?.title === WIRE);
  if (row?.named == null) throw new Error("the matrix has no named row");
  return { ...row, named: row.named };
}

describe("a row that the config names itself", () => {
  it("follows the joined written rows and comes before the other written rules", () => {
    const written = matrixRows(pinnedDocument()).filter((row) => row.section === "written");
    expect(written.slice(0, 3).map((row) => row.name)).toEqual([
      "Language version",
      WIRE,
      expect.any(String),
    ]);
    // Its rules keep their own rows.
    expect(written.map((row) => row.id)).toContain("/rules/crumbkit/KIT-4");
  });

  it("lists its rules under its title", () => {
    const { ids, checker, named } = wireRow();
    expect(ids).toBe(
      "3 rules · crumbkit KIT-4, typescript-standards BASE-21, rust-standards SVC-3",
    );
    expect(checker).toBe("written");
    const rule = { id: "/rules/a/B-1", sentence: "One.", states: [] };
    expect(namedLine({ ...named, rules: Array(5).fill(rule) })).toBe(
      "5 rules · a B-1, a B-1, a B-1, a B-1, …",
    );
  });

  it("says how many of the rules that reach a repository make it stale", () => {
    const document = pinnedDocument();
    const { cells } = wireRow(document);
    const cell = (name: string) => cells[at(document, name)];
    expect(cell("hammer")).toMatchObject({
      word: "stale",
      caption: "1 of 3",
      spoken: "acme/hammer, Wire types and schemas: stale, 1 of 3",
    });
    expect(cell("inkwell")?.caption).toBe("2 of 3");
    expect(cell("anvil")).toMatchObject({ word: "current", caption: null });
    // A rule that does not apply leaves the row with a dash.
    expect(cell("candle")).toMatchObject({ word: "–", state: "absent" });
  });

  it("is in no list of failing or stale checks and in no count", () => {
    const document = pinnedDocument();
    const without = complianceView({ ...document, named_rows: [] }, { show: "every" });
    const view = complianceView(document, { show: "every" });
    expect(view.tiles).toEqual(without.tiles);
    expect(view.stale).toEqual(without.stale);
    expect(view.failing).toEqual(without.failing);
  });

  it("stays among the shared rules when it reaches one shown repository", () => {
    const document = pinnedDocument();
    const columns = [at(document, "anvil"), at(document, "candle")];
    const view = complianceView(document, { show: "every" }, columns);
    const layout = matrixLayout(view, { columns, rows: "shared", hidden: [] });
    const written = layout.sections.find((each) => each.key === "written");
    expect(written?.rows.map((row) => row.name)).toContain(WIRE);
  });
});

describe("the panel of a named row's cell", () => {
  /** Returns the panel of `name`. */
  const panelOf = (name: string, document = pinnedDocument()) =>
    namedPanel(document, wireRow(document).named, at(document, name));

  it("lists the rules worst first, each with why it reads so and the pinned version", () => {
    const panel = panelOf("inkwell");
    expect(panel.state).toBe("stale");
    expect(panel.deciding).toBe(2);
    expect(panel.members.map(({ id, word, detail }) => [id, word, detail])).toEqual([
      [
        "/rules/typescript-standards/BASE-21",
        "not reported",
        "no check bound · pins typescript-standards 59d74aa, 7 behind",
      ],
      [
        "/rules/rust-standards/SVC-3",
        "stale",
        "no result yet · pins rust-standards d721385, 1 behind",
      ],
      ["/rules/crumbkit/KIT-4", "current", "today · pins crumbkit 0.6.18, 3 behind"],
    ]);
  });

  it("leaves out a rule that does not reach the repository", () => {
    expect(panelOf("jar").members.map((member) => member.detail)).toEqual([
      "today · pins crumbkit 0.7.1, newest",
    ]);
  });

  it("names both versions when a repository pins two, and an unknown newest version", () => {
    const [kit] = panelOf("garnet", withUnknownNewest(["crumbkit"])).members;
    expect(kit?.detail).toBe(
      "today · pins crumbkit 0.6.17, newest unknown · pins crumbkit 0.7.1, newest unknown",
    );
    // The panel names the pin as the matrix does: by commit, because another
    // repository pins the same version at another commit.
    const rust = panelOf("inkwell", withUnknownNewest(["rust-standards"])).members[1];
    expect(rust?.detail).toBe("no result yet · pins rust-standards d721385, newest unknown");
  });
});

describe("the count of a concern that measures a named row", () => {
  const ALL = pinnedDocument().repositories.map((_, index) => index);

  /** Returns what the count of `state` keeps. */
  function kept(state: "stale" | "failing" | "compliant", document = pinnedDocument()) {
    const rows = matrixRows(document);
    const found = rollUpRows(document, rows, ALL, { by: "concern", line: WIRE, state });
    return { text: found?.text, rows: rows.filter((row) => found?.keeps(row)).map((r) => r.name) };
  }

  it("leads to the row even where its only stale rule has no check", () => {
    expect(kept("stale")).toEqual({
      rows: [WIRE],
      text: "the 1 Wire types and schemas row where hammer or inkwell is stale, with those 2 repositories.",
    });
    expect(kept("compliant").rows).toEqual([WIRE]);
    expect(kept("failing")).toEqual({
      rows: [WIRE],
      text: "the 1 Wire types and schemas row where mortar is without a report, with that repository.",
    });
  });

  it("stands beside the Standard pins line, above what nothing measures", () => {
    const card = summaryView(pinnedDocument(), ALL)?.cards.find((each) => each.by === "concern");
    expect(card?.lines.map((line) => [line.name, line.lead ?? null])).toEqual([
      ["standards.toml adoption", null],
      ["CI and tests", null],
      ["Toolchain pins", null],
      [WIRE, null],
      ["Standard pins", "1 of 8"],
      ["Branch protection", null],
    ]);
  });
});
