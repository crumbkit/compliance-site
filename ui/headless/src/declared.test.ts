// The three states that trew's own report adds (mockup of the opted-out
// change): opted out and n/a with their reason, not reported in the stale
// colour and counted like stale, the dash that now means only that the
// repository does not use the standard, and the rules no matrix row draws.
import { describe, expect, it } from "vitest";
import { declaredTip } from "./cells.ts";
import { complianceAddress, complianceView } from "./compliance.ts";
import type { ComplianceDocument } from "./document.ts";
import { groupsAddress, groupsView } from "./groups.ts";
import { columnHeads, matrixRows } from "./matrix.ts";
import { repositoryAddress, repositoryView } from "./repository.ts";
import { rulesAddress, rulesView } from "./rules.ts";
import {
  type Declared,
  fixtureDocument,
  withColumn,
  withDeclaredRule,
  withEveryUndeclaredCheckCurrent,
  withoutRepository,
  withTrewReports,
} from "./testDocuments.ts";
import { cellWord, phraseText, spokenState } from "./words.ts";

const every = complianceAddress.parse("");
const DUR_1 = "/rules/rust-standards/DUR-1";
const SVC_1 = "/rules/rust-standards/SVC-1";
const BASE_21 = "/rules/rust-standards/BASE-21";
const HISTORY =
  "The job history is an append-only JSON Lines file, and a temporary file with a rename cannot append. Each line is one write.";

/** A document whose three trew reports declare DUR-1, SVC-1 and BASE-21 as the mockup draws them. */
function declared(): ComplianceDocument {
  const optedOut = withDeclaredRule(DUR_1, {
    "owner/app": { result: "opted_out", reason: HISTORY, by: "standards.toml" },
    "owner/api": {
      result: "not_applicable",
      reason: "The map adopts no durable-state profile.",
      by: "profile",
    },
    "owner/ci": { result: "not_reported" },
  });
  const service = withDeclaredRule(
    SVC_1,
    {
      "owner/app": {
        result: "not_applicable",
        reason: "No service runs here.",
        link: "https://github.com/owner/app/issues/7",
        by: "standards.toml",
      },
      "owner/api": { result: "within" },
    },
    optedOut,
  );
  return withDeclaredRule(BASE_21, { "owner/ci": { result: "not_reported" } }, service);
}

/** Returns the matrix row of the rule `id`. */
function matrixRow(document: ComplianceDocument, id: string) {
  const row = matrixRows(document).find((each) => each.id === id);
  if (row === undefined) throw new Error(`no row ${id}`);
  return row;
}

/** Returns the matrix cell of `id` in `repository`. */
function matrixCell(document: ComplianceDocument, id: string, repository: string) {
  const cell = matrixRow(document, id).cells.find((each) => each.repository === repository);
  if (cell === undefined) throw new Error(`no cell ${id} ${repository}`);
  return cell;
}

describe("the words of trew's three states", () => {
  it("names each on its chip and speaks n/a in full", () => {
    expect(cellWord("not_reported", null)).toBe("not reported");
    expect(cellWord("opted_out", null)).toBe("opted out");
    expect(cellWord("not_applicable", null)).toBe("n/a");
    expect(spokenState("not_applicable", null)).toBe("n/a, not applicable");
    expect(spokenState("opted_out", null)).toBe("opted out");
    expect(spokenState("not_reported", null)).toBe("not reported");
  });
});

describe("the tooltip of a declared or not reported cell", () => {
  it("gives an opted-out cell its reason, cut at 110 characters, and its source", () => {
    const cell = matrixCell(declared(), DUR_1, "owner/app");
    expect(cell.word).toBe("opted out");
    expect(cell.tip).toEqual({
      title: "Opted out",
      text: `${HISTORY.slice(0, 109)}…`,
      source: "declared in standards.toml · no decision or issue linked",
    });
    expect(cell.spoken).toContain("opted out");
  });

  it("gives a cell that the map's profiles rule out trew's reason and source", () => {
    expect(matrixCell(declared(), DUR_1, "owner/api").tip).toEqual({
      title: "Not applicable",
      text: "The map adopts no durable-state profile.",
      source: "trew, from the map's profiles",
    });
  });

  it("says a declaration links its decision or issue", () => {
    expect(matrixCell(declared(), SVC_1, "owner/app").tip).toEqual({
      title: "Not applicable",
      text: "No service runs here.",
      source: "declared in standards.toml · links a decision or issue",
    });
  });

  it("says what a not reported cell lacks and that it counts like stale", () => {
    expect(matrixCell(declared(), DUR_1, "owner/ci").tip).toEqual({
      title: "Not reported",
      text: "ci adopts this rule's standard and profile, and its report neither measures nor declares DUR-1. Counts like stale.",
      source: null,
    });
  });

  it("gives any other cell no tooltip", () => {
    const document = declared();
    const row = document.rows.find((each) => each.id === "/rules/rust/file-size");
    const cell = row?.cells[0];
    const column = document.repositories[0];
    if (row === undefined || cell === undefined || column === undefined) throw new Error("row");
    expect(declaredTip(row, cell, column)).toBeNull();
    expect(matrixCell(document, SVC_1, "owner/api").tip).toBeNull();
  });
});

describe("the dash", () => {
  it("says a repository of trew's report does not use the standard, and says nothing for an older report", () => {
    const document = withDeclaredRule(DUR_1, {}, withTrewReports(["owner/app"]));
    expect(matrixCell(document, DUR_1, "owner/app").title).toBe(
      "This repository does not use this standard.",
    );
    expect(matrixCell(document, DUR_1, "owner/api").title).toBeNull();
  });

  it("captions an older report's column beside trew's reports", () => {
    const document = withTrewReports(["owner/app"]);
    const heads = columnHeads(document);
    expect(heads[0]?.note).toBeNull();
    expect(heads[1]?.note).toBe("older report: a dash may also be a rule it does not state");
    expect(heads[3]?.note).toBeNull();
  });

  it("captions no column when no report is trew's", () => {
    expect(columnHeads(fixtureDocument()).map((head) => head.note)).toEqual([
      null,
      null,
      null,
      null,
    ]);
  });
});

describe("the Compliance page with trew's reports", () => {
  it("counts not reported in its own tile and opted out and n/a in one tile that counts as green", () => {
    const view = complianceView(declared(), every);
    expect(view.tiles.map((tile) => [tile.key, tile.label, tile.count, tile.word])).toEqual([
      ["failing", "Failing", 12, "failing"],
      ["stale", "Stale", 0, "stale"],
      ["not_reported", "Not reported", 2, "not reported"],
      ["current", "Current", 12, "current"],
      ["declared", "Opted out · n/a", 3, ""],
    ]);
    expect(view.tiles.at(-1)?.figure).toBe("1 · 2");
    expect(view.tiles.at(-1)?.caption).toBe("Counts as green");
  });

  it("draws the bar and the green sentence under the headline", () => {
    const view = complianceView(declared(), every);
    expect(view.green?.state).toBe("failing");
    expect(view.green?.sentence).toBe(
      "15 of 32 checks count as green: 12 current, and 1 opted out and 2 n/a with a reason.",
    );
    expect(complianceView(fixtureDocument(), every).green).toBeNull();
  });

  it("says nothing fails or is stale when only declared checks are not current", () => {
    const document = withEveryUndeclaredCheckCurrent(withoutRepository("owner/gone", declared()));
    const view = complianceView(document, every);
    expect(view.headline).toBe("Nothing fails or is stale");
    expect(view.green?.state).toBe("green");
  });

  it("keeps a page of older reports' tiles as they were", () => {
    expect(complianceView(fixtureDocument(), every).tiles.map((tile) => tile.key)).toEqual([
      "failing",
      "stale",
      "current",
      "no_report",
    ]);
  });

  it("names the not reported rules in the headline after the stale checks", () => {
    expect(complianceView(declared(), every).headline).toBe(
      "12 checks fail in 3 repositories, 2 rules are not reported, 3 are not readable, and 1 repository sent no report",
    );
  });

  it("keeps a row with a not reported cell under Not current", () => {
    const view = complianceView(declared(), complianceAddress.parse("?show=not_current"));
    const ids = view.written.rows.map((row) => row.id);
    expect(ids).toContain(BASE_21);
    expect(ids).not.toContain(SVC_1);
  });

  it("gives the key of every state in three groups, with a dash that means the standard is not used", () => {
    expect(complianceView(declared(), every).legend).toEqual([
      {
        heading: "Counts as green",
        keys: [
          { word: "current", meaning: "The rule is met." },
          {
            word: "opted out",
            meaning:
              "The repository chose not to follow this rule and wrote down why. Hover for the reason.",
          },
          {
            word: "n/a",
            meaning:
              "The rule does not apply to this repository, with a reason. Hover for the reason.",
          },
        ],
      },
      {
        heading: "Keeps the page from green",
        keys: [
          {
            word: "not reported",
            meaning:
              "The repository adopted this rule and its report neither checks nor declares it. Counts like stale.",
          },
          { word: "stale", meaning: "No current result or review." },
          { word: "failing", meaning: "The check found a breach." },
        ],
      },
      {
        heading: "Not a check",
        keys: [{ word: "–", meaning: "The repository does not use this standard at all." }],
      },
    ]);
    expect(complianceView(fixtureDocument(), every).legend).toBeNull();
  });

  it("says how many rules no report names, and that each repository's page lists its own", () => {
    const document = withColumn(
      "owner/api",
      { not_reported: [BASE_21, "/rules/rust-standards/BASE-5"] },
      withColumn("owner/app", { not_reported: [BASE_21] }, declared()),
    );
    expect(complianceView(document, every).unreported).toBe(
      "2 more rules of adopted standards are named in no report; each repository's page lists its own.",
    );
    expect(complianceView(declared(), every).unreported).toBeNull();
  });
});

describe("a repository's page with trew's report", () => {
  it("counts its not reported rules in the headline", () => {
    const view = repositoryView(declared(), "owner/ci", repositoryAddress.parse(""));
    expect(view?.headline).toBe(
      "owner/ci fails 3 rules, 2 of its checks are not reported, and 1 is not readable",
    );
  });

  it("counts its current and declared checks under the headline", () => {
    const view = repositoryView(declared(), "owner/app", repositoryAddress.parse(""));
    expect(view?.green?.sentence).toMatch(
      /^\d+ checks? (is|are) current, and 1 is opted out and 1 n\/a, each with a reason\.$/,
    );
    const api = repositoryView(declared(), "owner/api", repositoryAddress.parse(""));
    expect(api?.green?.bar.map((segment) => segment.kind)).toContain("declared");
  });

  it("says a repository is green when nothing fails or is stale and a check is declared", () => {
    const document = withEveryUndeclaredCheckCurrent(declared());
    const view = repositoryView(document, "owner/app", repositoryAddress.parse(""));
    expect(view?.headline).toBe("owner/app is green: nothing fails or is stale");
    expect(view?.green?.state).toBe("green");
  });

  it("draws no green line for a repository without trew's report", () => {
    const view = repositoryView(fixtureDocument(), "owner/app", repositoryAddress.parse(""));
    expect(view?.green).toBeNull();
  });

  it("says an n/a rule counts as green", () => {
    const address = repositoryAddress.parse(`?rule=${encodeURIComponent(DUR_1)}`);
    const view = repositoryView(declared(), "owner/api", address);
    const counts = view?.selected?.fields.find((field) => field.term === "Counts");
    expect(counts?.value).toBe("Counts as green.");
  });

  it("shows an opted-out rule's reason, link, declaration, counts, report and other columns", () => {
    const address = repositoryAddress.parse(`?rule=${encodeURIComponent(DUR_1)}`);
    const view = repositoryView(declared(), "owner/app", address);
    const fields = view?.selected?.fields.map((field) => [field.term, field.value]);
    expect(view?.selected?.label).toBe("Opted out · rust-standards DUR-1");
    expect(fields).toEqual(
      expect.arrayContaining([
        ["Reason", HISTORY],
        ["Decision or issue", "None linked."],
        ["Declared in", "standards.toml, [[opt_out]] rust-standards/DUR-1"],
        ["Counts", "Counts as green. The Rules page lists every opt-out with its reason."],
        ["Report", "trew 0.5.0, trew/compliance-report/v1"],
        ["Other columns", "api: n/a · ci: not reported · gone: –"],
      ]),
    );
  });

  it("links a declaration's decision or issue", () => {
    const address = repositoryAddress.parse(`?rule=${encodeURIComponent(SVC_1)}`);
    const view = repositoryView(declared(), "owner/app", address);
    const link = view?.selected?.fields.find((field) => field.term === "Decision or issue");
    expect(link?.phrase).toEqual([{ link: "https://github.com/owner/app/issues/7" }]);
    const by = view?.selected?.fields.find((field) => field.term === "Declared in");
    expect(by?.value).toBe("standards.toml, [[not_applicable]] rust-standards/SVC-1");
  });

  it("says where trew ruled a rule out by the map's profiles", () => {
    const address = repositoryAddress.parse(`?rule=${encodeURIComponent(DUR_1)}`);
    const view = repositoryView(declared(), "owner/api", address);
    const by = view?.selected?.fields.find((field) => field.term === "Declared in");
    expect(by?.value).toBe("trew, from the map's profiles");
  });

  it("adds the three states to the legend of a repository of trew's report alone", () => {
    const words = (name: string) =>
      repositoryView(declared(), name, repositoryAddress.parse(""))?.legend.map((e) => e.word);
    expect(words("owner/app")).toEqual([
      "current",
      "stale",
      "failing",
      "no report",
      "not reported",
      "opted out",
      "n/a",
    ]);
    expect(
      repositoryView(fixtureDocument(), "owner/app", repositoryAddress.parse(""))?.legend.map(
        (e) => e.word,
      ),
    ).toEqual(["current", "stale", "failing", "no report"]);
  });

  it("lists the rules that no row draws, uncounted", () => {
    const document = withColumn(
      "owner/ci",
      { not_reported: ["/rules/rust-standards/BASE-5", "/rules/typescript-standards/EMB-5"] },
      declared(),
    );
    const view = repositoryView(document, "owner/ci", repositoryAddress.parse(""));
    expect(view?.unreported).toEqual({
      heading: "Not reported, not in the matrix · 2",
      note: "Rules of standards this repository adopts that its report neither measures nor declares, and that no other report checks or declares. No count holds them.",
      rules: ["rust-standards BASE-5", "typescript-standards EMB-5"],
    });
    expect(view?.headline).toBe(
      "owner/ci fails 3 rules, 2 of its checks are not reported, and 1 is not readable",
    );
    expect(repositoryView(declared(), "owner/app", repositoryAddress.parse(""))?.unreported).toBe(
      null,
    );
  });
});

describe("the Rules page with trew's reports", () => {
  it("lists every opt-out with its repository, reason and link", () => {
    const view = rulesView(declared(), rulesAddress.parse(""));
    expect(view.optedOut).toEqual({
      heading: "Opted out · 1",
      caption: "Each rule a repository chose not to follow, with its reason. No count holds them.",
      items: [
        {
          key: `${DUR_1} owner/app`,
          repository: "owner/app",
          id: DUR_1,
          name: "rust-standards DUR-1",
          reason: HISTORY,
          link: null,
        },
      ],
    });
    expect(rulesView(fixtureDocument(), rulesAddress.parse("")).optedOut.items).toEqual([]);
  });

  it("rolls a rule that a repository does not report up to stale", () => {
    const entry = rulesView(declared(), rulesAddress.parse("")).rules.find(
      (rule) => rule.id === BASE_21,
    );
    expect(entry?.state).toBe("stale");
    expect(entry?.caption).toBe("owner/ci does not report it");
  });

  it("keeps phraseText of a link as its address", () => {
    expect(phraseText([{ link: "https://example.com/a" }])).toBe("https://example.com/a");
  });
});

describe("the groups page with trew's reports", () => {
  it("rolls not reported up as stale on a control and leaves opted out and n/a out of its roll-up", () => {
    const declared = withDeclaredRule(DUR_1, {
      "owner/app": { result: "opted_out", reason: "Appends.", by: "standards.toml" },
      "owner/ci": { result: "not_reported" },
      "owner/api": { result: "not_applicable", reason: "No state.", by: "profile" },
    });
    const document = {
      ...declared,
      groups: declared.groups.map((group) =>
        group.title === "Rust" ? { ...group, members: [...group.members, DUR_1] } : group,
      ),
    };
    const rust = groupsView(document, groupsAddress.parse("")).groups.find(
      (group) => group.title === "Rust",
    );
    const member = rust?.members.find((each) => each.id === DUR_1);
    expect([member?.rollUp, member?.word]).toEqual(["1 stale", "stale"]);
  });

  it("keeps a group whose other controls are current current beside a rule a repository does not report", () => {
    const everywhere = (result: "within" | "not_reported") =>
      Object.fromEntries(
        withTrewReports().repositories.map((column) => [column.name, { result }] as const),
      );
    const current = withDeclaredRule(SVC_1, everywhere("within"));
    const declared = withDeclaredRule(
      DUR_1,
      { ...everywhere("within"), "owner/ci": { result: "not_reported" } },
      current,
    );
    const document = {
      ...declared,
      groups: declared.groups.map((group) =>
        group.title === "Rust" ? { ...group, members: [SVC_1, DUR_1] } : group,
      ),
    };
    const rust = groupsView(document, groupsAddress.parse("")).groups.find(
      (group) => group.title === "Rust",
    );
    const member = rust?.members.find((each) => each.id === DUR_1);
    expect([member?.word, rust?.state, rust?.word]).toEqual(["stale", "current", "current"]);
    expect(rust?.rollUp).not.toContain("stale");
  });
});

describe("a group whose counted members reach a repository but none is measured there", () => {
  /** The three repositories trew's reports read, each saying `result` of a rule. */
  const inEach = (result: Declared["result"]) =>
    Object.fromEntries(
      ["owner/app", "owner/api", "owner/ci"].map((name) => [name, { result }] as const),
    );

  /** Returns the Rust group of `document`, with its members set to `members`. */
  function rustGroup(document: ComplianceDocument, members: readonly string[]) {
    const changed = {
      ...document,
      groups: document.groups.map((group) =>
        group.title === "Rust" ? { ...group, members: [...members] } : group,
      ),
    };
    const rust = groupsView(changed, groupsAddress.parse("")).groups.find(
      (group) => group.title === "Rust",
    );
    return [rust?.state, rust?.word, rust?.rollUp, rust?.spoken];
  }

  const notReached = [
    "not_reached",
    "not reached",
    "3 not reached",
    "Rust, 1 control: not reached, 3 not reached",
  ];

  it.each([
    ["not reported", "not_reported"],
    ["opted out", "opted_out"],
    ["n/a", "not_applicable"],
  ] as const)("reads not reached when its only member is %s in each repository", (_, result) => {
    expect(rustGroup(withDeclaredRule(DUR_1, inEach(result)), [DUR_1])).toEqual(notReached);
  });

  it("reads not reached when its members are a mix of not reported, opted out and n/a", () => {
    const one = withDeclaredRule(DUR_1, inEach("not_reported"));
    const two = withDeclaredRule(SVC_1, inEach("opted_out"), one);
    const three = withDeclaredRule(BASE_21, inEach("not_applicable"), two);
    expect(rustGroup(three, [DUR_1, SVC_1, BASE_21])).toEqual([
      "not_reached",
      "not reached",
      "3 not reached",
      "Rust, 3 controls: not reached, 3 not reached",
    ]);
  });

  it("reads not reached where the document's cell says so, for rules no report measures", () => {
    // A rule that every report calls not reported draws no row, so the
    // group has no member the page can read; the build's cell says the
    // repositories use it.
    const document = withTrewReports();
    const hidden: ComplianceDocument = {
      ...document,
      groups: document.groups.map((group) =>
        group.title !== "Rust"
          ? group
          : {
              ...group,
              cells: group.cells.map((cell) =>
                cell.repository === "owner/gone"
                  ? { ...cell, state: "absent" as const }
                  : { ...cell, state: "not_reached" as const },
              ),
            },
      ),
    };
    expect(rustGroup(hidden, [])).toEqual([
      "not_reached",
      "not reached",
      "3 not reached",
      "Rust, 0 controls: not reached, 3 not reached",
    ]);
  });

  it("keeps a group current where one repository measures a member and the others reach it unmeasured", () => {
    const declared = withDeclaredRule(DUR_1, {
      ...inEach("opted_out"),
      "owner/app": { result: "within" },
    });
    expect(rustGroup(declared, [DUR_1])).toEqual([
      "current",
      "current",
      "1 current · 2 not reached",
      "Rust, 1 control: current, 1 current · 2 not reached",
    ]);
  });
});
