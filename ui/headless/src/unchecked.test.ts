// A contains rule whose report came from a Board without the contains
// checker: the build writes its lacking list and counts as null, and the
// pages say the expressions were not checked (the signed mockup of the
// unchecked contains rule).
import { describe, expect, it } from "vitest";
import { measuredText } from "./cells.ts";
import { complianceView } from "./compliance.ts";
import type { ComplianceDocument, RuleFacts } from "./document.ts";
import { rulesAddress, rulesView } from "./rules.ts";
import { fixtureDocument, withFacts, withPassing } from "./testDocuments.ts";

const SECTIONS = "/rules/docs/sections";

/** Returns `facts` as a report from a Board without the contains checker gives them. */
function unchecked(facts: RuleFacts): RuleFacts {
  return { ...facts, lacking: null, omitted: { ...facts.omitted, lacking: null } };
}

/** Returns `facts` as a report from a Board with the contains checker gives them, lacking nothing. */
function checked(facts: RuleFacts): RuleFacts {
  return { ...facts, lacking: [], omitted: { ...facts.omitted, lacking: 0 } };
}

/**
 * The fixture with a contains rule, made from its exists rule, that is
 * current in every repository with a report, and whose cell in each of
 * `uncheckedIn` was not checked.
 */
function withContains(uncheckedIn: readonly string[]): ComplianceDocument {
  const document = fixtureDocument();
  const exists = document.rows.find((row) => row.id === "/rules/docs/reference");
  if (exists === undefined) throw new Error("the fixture has no exists rule");
  const contains = {
    ...exists,
    id: SECTIONS,
    requirement: "Each README has the sections the pattern file names",
    checker: { check: "contains", file: "/patterns/sections.txt", each: true },
  };
  let result: ComplianceDocument = { ...document, rows: [...document.rows, contains] };
  for (const repository of ["owner/app", "owner/api", "owner/ci"]) {
    result = withPassing(repository, SECTIONS, result);
    const change = uncheckedIn.includes(repository) ? unchecked : checked;
    result = withFacts(repository, SECTIONS, change, result);
  }
  return result;
}

/** Returns the contains rule's cell in `repository` as the matrix shows it. */
function matrixCell(document: ComplianceDocument, repository: string) {
  const view = complianceView(document, { show: "every" });
  const row = view.sections.flatMap((section) => section.rows).find((each) => each.id === SECTIONS);
  return row?.cells.find((cell) => cell.repository === repository);
}

/** Returns the contains rule's cell in `repository`, with its row. */
function documentCell(document: ComplianceDocument, repository: string) {
  const row = document.rows.find((each) => each.id === SECTIONS);
  const cell = row?.cells.find((each) => each.repository === repository);
  if (row === undefined || cell === undefined) throw new Error("the rule has no such cell");
  return { row, cell };
}

describe("a current contains cell whose expressions were not checked", () => {
  it("shows not checked under its chip and says the expressions were not checked", () => {
    const cell = matrixCell(withContains(["owner/app"]), "owner/app");
    expect(cell?.values).toEqual([{ text: "not checked", bad: false }]);
    expect(cell?.spoken).toBe(
      "owner/app, Each README has the sections the pattern file names: current, expressions not checked",
    );
  });

  it("shows only its chip when the expressions were checked", () => {
    const cell = matrixCell(withContains([]), "owner/app");
    expect(cell?.values).toEqual([]);
    expect(cell?.spoken).toBe(
      "owner/app, Each README has the sections the pattern file names: current",
    );
  });

  it("says not checked on a repository's page and in a group cell's panel", () => {
    const { row, cell } = documentCell(withContains(["owner/app"]), "owner/app");
    expect(measuredText(row, cell)).toBe("not checked");
  });

  it("says every expression found when the expressions were checked", () => {
    const { row, cell } = documentCell(withContains([]), "owner/app");
    expect(measuredText(row, cell)).toBe("every expression found");
  });
});

describe("a current contains rule on the Rules page", () => {
  const all = rulesAddress.parse("");
  const captionOf = (document: ComplianceDocument) =>
    rulesView(document, all).rules.find((rule) => rule.id === SECTIONS)?.caption;

  it("names the one repository whose report did not check it", () => {
    expect(captionOf(withContains(["owner/api"]))).toBe("owner/api: not checked");
  });

  it("names the first of several such repositories and counts the rest", () => {
    expect(captionOf(withContains(["owner/app", "owner/ci"]))).toBe(
      "owner/app and 1 more: not checked",
    );
  });

  it("has no caption when every report checked it", () => {
    expect(captionOf(withContains([]))).toBeNull();
  });
});
