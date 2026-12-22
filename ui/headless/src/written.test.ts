// The written rules that trew judges from a CI result or a recorded review:
// why each stale one is stale, and the name of a shared one whose reports
// give it different requirements.
import { describe, expect, it } from "vitest";
import { measuredText } from "./cells.ts";
import { complianceAddress, complianceView } from "./compliance.ts";
import { controlView } from "./control.ts";
import type { ComplianceDocument } from "./document.ts";
import { groupEntries, groupsAddress } from "./groups.ts";
import { memberDetail } from "./joined.ts";
import { matrixRows } from "./matrix.ts";
import { repositoryAddress, repositoryView } from "./repository.ts";
import { rulesAddress, rulesView } from "./rules.ts";
import {
  fixtureDocument,
  withColumn,
  withJoined,
  withStaleReport,
  withTrewColumns,
  withTrewRule,
} from "./testDocuments.ts";

const every = complianceAddress.parse("");
const BASE_24 = "/rules/rust-standards/BASE-24";
const PROC_1 = "/rules/rust-standards/PROC-1";

/** Returns each Stale item of `document` as its repositories, its name and its sentence. */
function staleItems(document: ComplianceDocument) {
  return complianceView(document, every).stale.items.map((item) => [
    item.repositories.join(", "),
    item.name,
    item.detail,
  ]);
}

/** Returns the matrix row of the rule `id`. */
function matrixRow(document: ComplianceDocument, id: string) {
  return matrixRows(document).find((row) => row.id === id);
}

describe("why a written rule is stale", () => {
  it("says that no CI result or review is recorded, in one item for the repository's rules", () => {
    const document = withTrewRule(
      PROC_1,
      { "owner/app": "no_run" },
      {},
      withTrewRule(BASE_24, { "owner/app": "no_run" }),
    );
    expect(staleItems(document)).toEqual([
      [
        "owner/app",
        "2 written rules",
        "No CI result or review is recorded for BASE-24 and PROC-1.",
      ],
    ]);
  });

  it("says that a recorded review is out of date", () => {
    expect(staleItems(withTrewRule(BASE_24, { "owner/app": "stale" }))).toEqual([
      ["owner/app", "1 written rule", "The recorded review of BASE-24 is out of date."],
    ]);
    const two = withTrewRule(
      PROC_1,
      { "owner/app": "stale" },
      {},
      withTrewRule(BASE_24, { "owner/app": "stale" }),
    );
    expect(staleItems(two)).toEqual([
      [
        "owner/app",
        "2 written rules",
        "The recorded reviews of BASE-24 and PROC-1 are out of date.",
      ],
    ]);
  });

  it("keeps the report's age as the reason of a rule whose result is recorded", () => {
    const passed = withTrewRule(BASE_24, { "owner/ci": "within" });
    const items = staleItems(withStaleReport("owner/ci", 9, passed));
    expect(items).toEqual([
      [
        "owner/ci",
        "5 rules",
        "Its report is 9 days old, so the owner name, file size, no serve all, Rust and BASE 24 rules are stale.",
      ],
    ]);
  });

  it("gives one repository an item for each reason, the rule with no result first, as the oldest", () => {
    const document = withTrewRule(
      PROC_1,
      { "owner/ci": "stale", "owner/app": "stale" },
      {},
      withTrewRule(BASE_24, { "owner/ci": "no_run" }),
    );
    expect(staleItems(withStaleReport("owner/ci", 9, document))).toEqual([
      ["owner/ci", "1 written rule", "No CI result or review is recorded for BASE-24."],
      [
        "owner/ci",
        "4 measured rules",
        "Its report is 9 days old, so the owner name, file size, no serve all and Rust rules are stale.",
      ],
      ["owner/ci", "1 written rule", "The recorded review of PROC-1 is out of date."],
      ["owner/app", "1 written rule", "The recorded review of PROC-1 is out of date."],
    ]);
    const keys = complianceView(document, every).stale.items.map((item) => item.key);
    expect(new Set(keys).size).toBe(keys.length);
  });

  it("puts the standard before an id that two standards share, so no name repeats", () => {
    const document = withTrewRule(
      "/rules/typescript-standards/BASE-24",
      { "owner/app": "no_run" },
      {},
      withTrewRule(
        PROC_1,
        { "owner/app": "no_run" },
        {},
        withTrewRule(BASE_24, { "owner/app": "no_run" }),
      ),
    );
    expect(staleItems(document)[0]?.[2]).toBe(
      "No CI result or review is recorded for rust-standards BASE-24, PROC-1 and typescript-standards BASE-24.",
    );
  });

  it("captions a stale cell with its reason, and a cell of an old report with the report's age", () => {
    const document = withTrewRule(BASE_24, {
      "owner/app": "no_run",
      "owner/api": "stale",
      "owner/ci": "within",
    });
    const row = matrixRow(withStaleReport("owner/ci", 9, document), BASE_24);
    expect(row?.cells.slice(0, 3).map((cell) => [cell.word, cell.caption])).toEqual([
      ["stale", "no result"],
      ["stale", "old review"],
      ["stale", "9 d"],
    ]);
    expect(row?.cells[0]?.spoken).toBe("owner/app, rust-standards BASE-24: stale, no result");
  });

  it("says the same in a joined row's cell, in its panel and on the control's page", () => {
    const document = withTrewRule(BASE_24, { "owner/app": "no_run", "owner/api": "stale" });
    const joined = withJoined(
      [{ group: "/rules/groups/rust-standards", title: "Rust standards", by: "one_row" }],
      document,
    );
    const row = matrixRow(joined, "/rules/groups/rust-standards");
    expect(row?.cells.slice(0, 2).map((cell) => cell.values)).toEqual([
      [{ text: "no result", bad: false }],
      [{ text: "old review", bad: false }],
    ]);
    expect(row?.cells[0]?.wide).toEqual([{ text: "BASE-24 no result", bad: false }]);
    const rule = document.rows.find((each) => each.id === BASE_24);
    const [first, second] = rule?.cells ?? [];
    if (rule === undefined || first === undefined || second === undefined)
      throw new Error("no rule");
    expect([memberDetail(rule, first), measuredText(rule, second)]).toEqual([
      "no result",
      "old review",
    ]);
    expect(controlView(document, BASE_24)?.repositories.map((line) => line.measured)).toEqual([
      "no result",
      "old review",
    ]);
  });

  it("names the repository and the reason under a stale rule on the Rules page", () => {
    const caption = (document: ComplianceDocument) =>
      rulesView(document, rulesAddress.parse("")).rules.find((rule) => rule.id === BASE_24)
        ?.caption;
    expect(caption(withTrewRule(BASE_24, { "owner/api": "no_run" }))).toBe("owner/api: no result");
    expect(caption(withTrewRule(BASE_24, { "owner/api": "stale" }))).toBe("owner/api: old review");
    const passed = withTrewRule(BASE_24, { "owner/ci": "within" });
    expect(caption(withStaleReport("owner/ci", 9, passed))).toBe("owner/ci report is 9 d old");
  });

  it("puts the reason beside the state in a repository's written rules", () => {
    const state = (document: ComplianceDocument) => {
      const line = repositoryView(
        document,
        "owner/ci",
        repositoryAddress.parse(""),
      )?.written.rows.find((each) => each.id === BASE_24);
      return [line?.word, line?.reason];
    };
    expect(state(withTrewRule(BASE_24, { "owner/ci": "no_run" }))).toEqual(["stale", "no result"]);
    expect(state(withTrewRule(BASE_24, { "owner/ci": "stale" }))).toEqual(["stale", "old review"]);
    const passed = withTrewRule(BASE_24, { "owner/ci": "within" });
    expect(state(passed)).toEqual(["current", null]);
    expect(state(withStaleReport("owner/ci", 9, passed))).toEqual(["stale", null]);
  });

  it("explains the two reasons in the notes and the legend", () => {
    const document = fixtureDocument();
    expect(complianceView(document, every).staleNote).toBe(
      "Stale means a repository's newest report, or a suite's newest clean full run, is older than 7 days, or a written rule has no recorded result or an out-of-date review. The window is written in the snapshot's document.",
    );
    expect(
      repositoryView(document, "owner/api", repositoryAddress.parse(""))?.legend.find(
        (entry) => entry.word === "stale",
      )?.meaning,
    ).toBe(
      "The newest report or clean run is older than 7 days, no clean run exists, or a written rule has no recorded result or an out-of-date review.",
    );
    const note = rulesView(document, rulesAddress.parse("")).note;
    expect(note).toContain(
      "has a stale report or none. A written rule is stale when a report records no result for it or its review is out of date. A rule a report could not read is in no tile.",
    );
    expect(note).toMatch(/are otherwise stated: a report lists them and measures nothing\.$/);
  });
});

describe("the name of a rule whose reports give it different requirements", () => {
  const document = withTrewRule(BASE_24, { "owner/app": "within", "owner/api": "no_run" });

  it("is its standard and its id in the matrix, with its concern's title under it", () => {
    const row = matrixRow(document, BASE_24);
    expect([row?.name, row?.concern]).toEqual(["rust-standards BASE-24", "Rust"]);
  });

  it("is the same on the Rules page, a repository's page, the groups page and the control's page", () => {
    const name = "rust-standards BASE-24";
    const rules = rulesView(document, rulesAddress.parse("")).rules;
    expect(rules.find((rule) => rule.id === BASE_24)?.name).toBe(name);
    const view = repositoryView(
      document,
      "owner/api",
      repositoryAddress.parse(`?rule=${encodeURIComponent(BASE_24)}`),
    );
    const line = view?.written.rows.find((each) => each.id === BASE_24);
    expect([line?.name, line?.text, line?.concern]).toEqual([name, name, "Rust"]);
    expect(view?.selected?.label).toBe(`Stale · ${name}`);
    expect(view?.selected?.fields.map((field) => field.term)).toEqual(["Rule", "Measured at"]);
    const groups = document.groups.map((group) =>
      group.id === "/rules/groups/rust"
        ? { ...group, members: [...group.members, BASE_24] }
        : group,
    );
    const members = groupEntries({ ...document, groups }, groupsAddress.parse("")).flatMap(
      (group) => group.members,
    );
    expect(members.find((member) => member.id === BASE_24)?.name).toBe(name);
    expect(controlView(document, BASE_24)?.name).toBe(name);
  });

  it("is the requirement, with no concern under it, when the reports agree", () => {
    const agreed = withTrewRule(
      BASE_24,
      { "owner/api": "no_run" },
      { requirement: "Print no secret." },
    );
    const row = matrixRow(agreed, BASE_24);
    expect([row?.name, row?.concern]).toEqual(["Print no secret", null]);
    const line = repositoryView(
      agreed,
      "owner/api",
      repositoryAddress.parse(""),
    )?.written.rows.find((each) => each.id === BASE_24);
    expect([line?.text, line?.concern]).toEqual(["Print no secret.", null]);
  });

  it("is its path when it is in no standard's group", () => {
    const outside = withTrewRule(
      BASE_24,
      { "owner/api": "no_run" },
      { groups: ["/rules/groups/rust"] },
    );
    const row = matrixRow(outside, BASE_24);
    expect([row?.name, row?.concern]).toEqual([BASE_24, null]);
    const local = matrixRow(
      withTrewRule("/rules/local/docs", { "owner/api": "no_run" }),
      "/rules/local/docs",
    );
    expect([local?.name, local?.concern]).toEqual(["/rules/local/docs", null]);
  });

  it("is its path when a report that Board wrote holds it", () => {
    const mixed = withColumn("owner/app", { board_version: "0.1.9" }, document);
    expect(matrixRow(mixed, BASE_24)?.name).toBe(BASE_24);
  });

  it("has no concern under it when its standard's group is its only group", () => {
    const alone = withTrewRule(
      BASE_24,
      { "owner/api": "no_run" },
      { groups: ["/rules/groups/rust-standards"] },
    );
    const row = matrixRow(alone, BASE_24);
    expect([row?.name, row?.concern]).toEqual(["rust-standards BASE-24", null]);
  });
});

describe("how a reader checks a report again", () => {
  const selected = (document: ComplianceDocument) =>
    repositoryView(document, "owner/api", repositoryAddress.parse(""))?.selected?.recheck;

  it("gives trew's command for a report that trew wrote, and says which file it reads", () => {
    expect(selected(withTrewColumns())).toEqual({
      argv: ["trew", "report", "--results", "results.json"],
      hint: "Run it in a checkout of api, where results.json is the results file that its CI wrote, or re-run its CI on main. The next snapshot shows the newest main run's report.",
    });
    expect(controlView(withTrewColumns(), "/rules/toolchains/rust")?.failing?.recheck.hint).toMatch(
      /The next read shows the newest main run's report\.$/,
    );
  });

  it("gives no command for a report that Board wrote", () => {
    expect(selected(fixtureDocument())).toEqual({
      argv: null,
      hint: "Re-run api's CI on main. The next snapshot shows the newest main run's report.",
    });
  });
});
