import { describe, expect, it } from "vitest";
import { complianceAddress, complianceView } from "./compliance.ts";
import type { ComplianceDocument } from "./document.ts";
import { matrixHeading, suiteName } from "./matrix.ts";
import {
  branchRun,
  fixtureDocument,
  withColumn,
  withEveryCheckCurrent,
  withInvalidReport,
  withJoined,
  withoutRepository,
  withStaleReport,
  withState,
  withSuiteWithoutRun,
  withSupersededReport,
  withTrial,
} from "./testDocuments.ts";

const every = complianceAddress.parse("");

describe("complianceView of the fixture (artboards 46, 54 and 56)", () => {
  const view = complianceView(fixtureDocument(), every);

  it("says what fails, in how many repositories, and which sent no report", () => {
    expect(view.headline).toBe(
      "12 checks fail in 3 repositories, 3 are not readable, and 1 repository sent no report",
    );
  });

  it("counts the repositories in the matrix's heading", () => {
    expect(view.matrixHeading).toBe("Rules and checks by repository · 4 repositories");
    expect(matrixHeading(1)).toBe("Rules and checks by repository · 1 repository");
  });

  it("says every check is current when none fails, is stale or lacks a report", () => {
    expect(complianceView(withEveryCheckCurrent(), every).headline).toBe("Every check is current");
  });

  it("gives each tile its count and the list it links to", () => {
    expect(view.tiles).toEqual([
      { key: "failing", label: "Failing", count: 12, word: "failing", target: "failing" },
      { key: "stale", label: "Stale", count: 0, word: "stale", target: "stale" },
      { key: "current", label: "Current", count: 11, word: "current", target: null },
      { key: "no_report", label: "No report", count: 1, word: "no report", target: "missing" },
    ]);
  });

  it("heads each column with its report's age, or says it has none", () => {
    expect(view.columns.map((column) => column.caption)).toEqual([
      "report 1 h",
      "report 1 h",
      "report 1 h",
      "no report",
    ]);
    expect(view.columns[3]?.spoken).toBe("owner/gone, no report");
  });

  it("puts measured rules, zero rules and suites in sections, and holds written rules apart", () => {
    expect(
      view.sections.map((section) => [section.key, section.rows.map((row) => row.id)]),
    ).toEqual([
      [
        "measured",
        [
          "/rules/docs/reference",
          "/rules/docs/tree",
          "/rules/privacy/owner-name",
          "/rules/rust/file-size",
          "/rules/rust/no-serve-all",
          "/rules/toolchains/rust",
        ],
      ],
      ["zero", ["/rules/payments/v1-signer"]],
      ["suite", ["/suites/<repo>-rust-standard"]],
    ]);
    expect(view.written.rows).toHaveLength(8);
    expect(view.written.toggle).toBe("Show 8 written rules");
  });

  it("joins each repository's own suite into one row, as the matrix shows it", () => {
    const suite = view.sections[2]?.rows[0];
    expect(suite?.name).toBe("Rust standard suite");
    expect(suite?.checker).toBe("<repo>-rust-standard");
    expect(suite?.cells.map((cell) => [cell.word, cell.caption])).toEqual([
      ["current", "3 d · +1"],
      ["failing", "1 d · +1"],
      ["–", null],
      ["no report", null],
    ]);
  });

  it("captions a failing budget, pin and zero rule with what they measured", () => {
    const measured = view.sections[0]?.rows ?? [];
    const size = measured.find((row) => row.id === "/rules/rust/file-size");
    const rust = measured.find((row) => row.id === "/rules/toolchains/rust");
    expect(size?.cells[1]).toMatchObject({ word: "failing", caption: "1 over" });
    expect(rust?.cells[1]).toMatchObject({ word: "failing", caption: "1.90.0" });
    expect(view.sections[1]?.rows[0]?.cells.map((cell) => cell.caption)).toEqual([
      "2 left",
      "2 left",
      "2 left",
      null,
    ]);
  });

  it("gives every cell a spoken name", () => {
    const rows = [...view.sections.flatMap((section) => section.rows), ...view.written.rows];
    for (const row of rows) {
      for (const cell of row.cells) expect(cell.spoken).toMatch(/^owner\/\w+, .+: .+/);
    }
    const size = view.sections[0]?.rows.find((row) => row.id === "/rules/rust/file-size");
    expect(size?.cells[1]?.spoken).toBe(
      "owner/api, Keep each Rust file under 60 bytes: failing, 1 over",
    );
    expect(view.sections[2]?.rows[0]?.cells[2]?.spoken).toBe(
      "owner/ci, Rust standard suite: does not apply",
    );
  });

  it("lists failures rules first, then suites, joining repositories that fail alike", () => {
    expect(view.failing.count).toBe(12);
    expect(view.failing.items.map((item) => [item.repositories, item.detail])).toEqual([
      [["owner/api", "owner/ci"], "No file at any path the rule looks for."],
      [["owner/api"], "docs/big.md is a level 2 doc, over the 20 words level 2 allows."],
      [["owner/ci"], "docs/orphan.md is not linked from the tree."],
      [
        ["owner/api"],
        "src/main.rs line 1, and 1 more match. The rule quotes match-only, which hides only its expression, and this page shows matched text only for a rule that quotes pattern.",
      ],
      [["owner/api"], "src/main.rs is 67 bytes, and the limit is 60."],
      [["owner/api"], "src/main.rs line 1: serve_every_route."],
      [["owner/api"], "rust-toolchain.toml line 1 pins 1.90.0."],
      [["owner/app", "owner/api", "owner/ci"], "The newest run reports remaining 2."],
      [["owner/api"], "The run at 64c216a, 1 day ago, failed 1 case: RUST-7."],
    ]);
    expect(view.failing.items[7]?.run).toBeNull();
  });

  it("sets a failure's paths, commits and measures in the mono face", () => {
    expect(view.failing.items.map((item) => item.phrase).slice(4)).toEqual([
      [{ mono: "src/main.rs" }, " is 67 bytes, and the limit is 60."],
      [{ mono: "src/main.rs" }, " line 1: ", { code: "serve_every_route" }, "."],
      [{ mono: "rust-toolchain.toml" }, " line 1 pins 1.90.0."],
      ["The newest run reports ", { mono: "remaining 2" }, "."],
      ["The run at ", { mono: "64c216a" }, ", 1 day ago, failed 1 case: RUST-7."],
    ]);
  });

  it("names the repositories without a current report", () => {
    expect(view.missing.items).toEqual([
      {
        key: "owner/gone",
        repository: "owner/gone",
        word: "no report",
        detail: "No report was found for it, so its rules and suites have no state.",
        run: null,
        url: null,
      },
    ]);
  });

  it("says when the snapshot was built and when the next build runs", () => {
    expect(view.snapshot.sentence).toBe(
      "This page is a snapshot built at 21:03 UTC on 7 December 2026. It shows each repository's newest report at that time, and the next build is at 21:03 UTC tomorrow.",
    );
    expect(view.snapshot.buildRun).toEqual({ label: "Build run #412", url: null });
  });

  it("sums each repository for the phone's list", () => {
    expect(
      view.repositories.map((summary) => [summary.name, summary.summary, summary.word]),
    ).toEqual([
      ["owner/app", "1 failing · report 1 h", "failing"],
      ["owner/api", "8 failing · report 1 h", "failing"],
      ["owner/ci", "3 failing · report 1 h", "failing"],
      ["owner/gone", "no report", "no report"],
    ]);
  });

  it("names the not-reported rules in a phone's summary without making the repository stale", () => {
    const document = fixtureDocument();
    const quiet: ComplianceDocument = {
      ...document,
      repositories: document.repositories.map((column, at) =>
        at === 0
          ? { ...column, counts: { ...column.counts, failing: 0, stale: 0, not_reported: 2 } }
          : column,
      ),
    };
    const summary = complianceView(quiet, every).repositories[0];
    expect([summary?.summary, summary?.word]).toEqual(["2 not reported · report 1 h", "current"]);
  });
});

describe("complianceView's filter", () => {
  it("shows only rows with a cell that is not current when Not current is pressed", () => {
    const document = withoutRepository("owner/gone");
    const all = complianceView(document, every);
    const view = complianceView(document, complianceAddress.parse("?show=not_current"));
    expect(view.show).toBe("not_current");
    expect(all.written.rows.map((row) => row.key)).toContain("/rules/rust/server imposed");
    // Board 0.1.7 measures a repository's own rule as an imposed one, so
    // owner/app's own written rules read written, and only the rule whose
    // rubric is missing is not current.
    expect(view.written.rows.map((row) => row.key)).toEqual(["/rules/writing/plain imposed"]);
    expect(view.sections.flatMap((section) => section.rows)).toHaveLength(8);
  });

  it("reads an address it does not know as every state", () => {
    expect(complianceAddress.parse("?show=nonsense").show).toBe("every");
    expect(complianceAddress.format({ show: "every" })).toBe("");
    expect(complianceAddress.format({ show: "not_current" })).toBe("?show=not_current");
  });
});

describe("the Stale list's name for a stale report's rules", () => {
  /** Returns the name of owner/ci's stale report item when the rows `stale` hold its only stale cells. */
  function nameOf(stale: readonly string[], section: "measured" | "written"): string | undefined {
    const document = withStaleReport("owner/ci", 9);
    const rows = document.rows.map((row) => ({
      ...row,
      section: stale.includes(row.id) ? section : row.section,
      cells: row.cells.map((cell, at) =>
        at === 2 && cell.state === "stale" && !stale.includes(row.id)
          ? { ...cell, state: "current" as const }
          : cell,
      ),
    }));
    return complianceView({ ...document, rows }, every).stale.items[0]?.name;
  }

  it("names them written rules when every one is written", () => {
    expect(nameOf(["/rules/rust/file-size", "/rules/toolchains/rust"], "written")).toBe(
      "2 written rules",
    );
  });

  it("names them measured rules when every one is measured", () => {
    expect(nameOf(["/rules/rust/file-size", "/rules/toolchains/rust"], "measured")).toBe(
      "2 measured rules",
    );
  });

  it("names them rules when they hold both kinds", () => {
    const document = withStaleReport("owner/ci", 9);
    const rows = document.rows.map((row) =>
      row.id === "/rules/toolchains/rust" ? { ...row, section: "written" as const } : row,
    );
    expect(complianceView({ ...document, rows }, every).stale.items[0]?.name).toBe("4 rules");
  });
});

describe("complianceView with stale and missing reports", () => {
  it("names two stale rules that share a last segment by their paths, so neither name repeats", () => {
    const stale = withStaleReport("owner/ci", 9);
    const rows = stale.rows.map((row) =>
      row.id === "/rules/toolchains/rust" ? { ...row, id: "/rules/python/file-size" } : row,
    );
    const view = complianceView({ ...stale, rows }, every);
    expect(view.stale.items.map((item) => item.detail)).toEqual([
      "Its report is 9 days old, so the owner name, Rust file size, no serve all and Python file size rules are stale.",
    ]);
  });

  it("lists a stale report's rules once for its repository, and the report among the missing after those with none", () => {
    const view = complianceView(withStaleReport("owner/ci", 9), every);
    expect(view.headline).toBe(
      "12 checks fail in 3 repositories, 4 are stale, 3 are not readable, and 1 repository sent no report",
    );
    expect(view.stale.count).toBe(4);
    expect(view.stale.items.map((item) => [item.repositories, item.name, item.detail])).toEqual([
      [
        ["owner/ci"],
        "4 measured rules",
        "Its report is 9 days old, so the owner name, file size, no serve all and Rust rules are stale.",
      ],
    ]);
    expect(view.missing.items.map((item) => [item.repository, item.word, item.detail])).toEqual([
      [
        "owner/gone",
        "no report",
        "No report was found for it, so its rules and suites have no state.",
      ],
      ["owner/ci", "report 9 d old", "Its newest report was made 9 days before the snapshot."],
    ]);
    expect(view.columns[2]).toMatchObject({ caption: "report 9 d", stale: true });
  });

  it("puts a suite that never ran first among the stale, as the oldest", () => {
    const stale = withSuiteWithoutRun("/suites/app-rust-standard", "owner/app");
    const view = complianceView(stale, every);
    expect(view.stale.items[0]).toMatchObject({
      repositories: ["owner/app"],
      name: "Rust standard suite",
      detail: "The suite /suites/app-rust-standard has no clean full run yet.",
    });
  });

  it("says why a report is invalid", () => {
    const view = complianceView(withInvalidReport("owner/ci", "rules[0].result"), every);
    expect(view.missing.items.map((item) => item.repository)).toEqual(["owner/gone", "owner/ci"]);
    expect(view.missing.items[1]).toMatchObject({
      repository: "owner/ci",
      word: "invalid report",
      detail: "Its report is not one this build reads, at rules[0].result: unknown variant.",
    });
    expect(view.columns[2]?.caption).toBe("invalid report");
  });
});

describe("complianceView's failing zero rules", () => {
  /**
   * Returns the fixture with the zero rule's cell in `repository` reading
   * `measures` from `run`, by default the run every fixture report read.
   */
  function withZeroRead(repository: string, measures: Record<string, number>, run?: string) {
    const document = fixtureDocument();
    const rows = document.rows.map((row) =>
      row.section !== "zero"
        ? row
        : {
            ...row,
            cells: row.cells.map((cell) => {
              const zero = cell.facts?.zero;
              if (cell.repository !== repository || cell.facts == null || zero == null) return cell;
              const read = run ?? zero.run;
              return { ...cell, facts: { ...cell.facts, zero: { ...zero, run: read, measures } } };
            }),
          },
    );
    return { ...document, rows };
  }

  const signer = (item: { readonly name: string }) => item.name.includes("v1 webhook signer");

  it("gives a repository that read another run an item of its own", () => {
    const older = "/suites/signer-callers/runs/20261120T1000Z";
    const view = complianceView(withZeroRead("owner/ci", { remaining: 2 }, older), every);
    expect(view.failing.items.filter(signer).map((item) => item.repositories)).toEqual([
      ["owner/app", "owner/api"],
      ["owner/ci"],
    ]);
  });
});

describe("suite names", () => {
  it("writes a language's name with its capitals", () => {
    expect(suiteName("typescript-standard")).toBe("TypeScript standard suite");
    expect(suiteName("javascript-review")).toBe("JavaScript review suite");
    expect(suiteName("rust-standard")).toBe("Rust standard suite");
  });
});

describe("complianceView of a document with the fetch's runs (artboard 54)", () => {
  const DAY = 86_400;

  it("names the run of a repository whose newest run uploaded none, and how many of its rules have no state", () => {
    const view = complianceView(withSupersededReport("owner/app"), every);
    expect(view.missing.items[0]).toEqual({
      key: "owner/app",
      repository: "owner/app",
      word: "no report",
      detail:
        "Main run #12 finished without uploading a controls report, so its 15 rules have no state.",
      run: "Run #12",
      url: "https://github.com/owner/app/actions/runs/9012",
    });
    expect(view.repositories[0]?.summary).toBe("no report · run #12 sent none");
  });

  it("says that the rules and suites of a repository whose runs never uploaded have no state", () => {
    const document = withColumn("owner/gone", {
      newest_run: branchRun("owner/gone", 3, 5 * DAY, false),
    });
    expect(complianceView(document, every).missing.items[0]?.detail).toBe(
      "Main run #3 finished without uploading a controls report, so its rules and suites have no state.",
    );
  });

  it("says how often a stale report's job runs and the day of its newest run", () => {
    const stale = withStaleReport("owner/ci", 9);
    const document = withColumn(
      "owner/ci",
      { every_hours: 24, newest_run: branchRun("owner/ci", 7, 9 * DAY + 60, true, stale) },
      stale,
    );
    const ci = complianceView(document, every).missing.items.find(
      (item) => item.repository === "owner/ci",
    );
    expect(ci).toMatchObject({
      word: "report 9 d old",
      detail: "Its controls job runs daily and has not run on main since 28 November.",
      run: "Run #7",
    });
  });

  it("names the imposed set's repository and branch when the build was told the branch", () => {
    const document = fixtureDocument();
    expect(complianceView(document, every).snapshot.rules).toBe("owner/controls");
    const branched = { ...document, imposed: { ...document.imposed, branch: "main" } };
    expect(complianceView(branched, every).snapshot.rules).toBe("controls · main");
  });
});

describe("the headline's count of the checks that are not readable", () => {
  /** owner/app, owner/api and owner/ci with every check current. */
  const current = () => withEveryCheckCurrent(withoutRepository("owner/gone"));
  /** `document` with each of `cells`, a repository and a rule, reading `state`. */
  const reading = (
    state: "failing" | "stale" | "not_readable",
    cells: readonly (readonly [string, string])[],
    document = current(),
  ) =>
    cells.reduce((each, [repository, rule]) => withState(repository, rule, state, each), document);
  const headline = (document: ReturnType<typeof current>, columns?: readonly number[]) =>
    complianceView(document, every, columns).headline;
  const app = (rule: string) => ["owner/app", rule] as const;
  const api = (rule: string) => ["owner/api", rule] as const;
  const ci = (rule: string) => ["owner/ci", rule] as const;

  it("says every check is current only when none is unreadable", () => {
    expect(headline(current())).toBe("Every check is current");
    expect(headline(reading("not_readable", [app("/rules/rust/file-size")]))).toBe(
      "1 check is not readable",
    );
    expect(
      headline(
        reading("not_readable", [
          app("/rules/rust/file-size"),
          api("/rules/rust/file-size"),
          ci("/rules/docs/tree"),
        ]),
      ),
    ).toBe("3 checks are not readable");
  });

  it("counts them after the stale checks", () => {
    const stale = reading("stale", [app("/rules/docs/tree"), api("/rules/docs/tree")]);
    expect(headline(stale)).toBe("2 are stale");
    expect(headline(reading("not_readable", [ci("/rules/docs/tree")], stale))).toBe(
      "2 are stale, and 1 is not readable",
    );
  });

  it("counts them after the failing and stale checks", () => {
    const failing = reading("failing", [app("/rules/docs/tree")]);
    expect(headline(failing)).toBe("1 check fails in 1 repository");
    expect(headline(reading("not_readable", [ci("/rules/docs/tree")], failing))).toBe(
      "1 check fails in 1 repository, and 1 is not readable",
    );
    const both = reading(
      "stale",
      [ci("/rules/docs/tree")],
      reading("failing", [app("/rules/docs/reference"), api("/rules/docs/reference")]),
    );
    expect(headline(both)).toBe("2 checks fail in 2 repositories, and 1 is stale");
    expect(headline(reading("not_readable", [ci("/rules/rust/file-size")], both))).toBe(
      "2 checks fail in 2 repositories, 1 is stale, and 1 is not readable",
    );
  });

  it("counts them after the stale checks of a page that joins a group into one row", () => {
    const rust = [{ group: "/rules/groups/rust", title: "Rust", by: "one_row" }] as const;
    const both = reading(
      "stale",
      [ci("/rules/docs/tree")],
      reading("failing", [app("/rules/docs/reference"), api("/rules/docs/reference")]),
    );
    expect(headline(withJoined(rust, both))).toBe(
      "2 checks fail in 2 repositories, and 1 more is stale",
    );
    const unreadable = reading("not_readable", [ci("/rules/rust/file-size")], both);
    expect(headline(withJoined(rust, unreadable))).toBe(
      "2 checks fail in 2 repositories, 1 more is stale, and 1 is not readable",
    );
  });

  it("counts them before the repositories that sent no report, whose checks it leaves out", () => {
    const gone = withSupersededReport("owner/gone", withEveryCheckCurrent());
    expect(headline(gone)).toBe("1 repository sent no report");
    expect(headline(withInvalidReport("owner/gone", "data.rules", withEveryCheckCurrent()))).toBe(
      "1 repository sent no report",
    );
    expect(headline(reading("not_readable", [app("/rules/rust/file-size")], gone))).toBe(
      "1 check is not readable, and 1 repository sent no report",
    );
  });

  it("leaves out the checks of a repository the reader removed", () => {
    const unreadable = reading("not_readable", [app("/rules/rust/file-size")]);
    expect(headline(unreadable, [1, 2])).toBe("Every check is current");
    expect(headline(unreadable, [0, 1])).toBe("1 check is not readable");
  });

  it("counts them on a page with rules in trial, and leaves out the trial checks", () => {
    const trial = withTrial(["/rules/rust/file-size"], current());
    expect(headline(trial)).toBe("No counted check fails in 3 repositories, and none is stale");
    expect(headline(reading("not_readable", [app("/rules/rust/file-size")], trial))).toBe(
      "No counted check fails in 3 repositories, and none is stale",
    );
    expect(headline(reading("not_readable", [app("/rules/docs/tree")], trial))).toBe(
      "No counted check fails in 3 repositories, and 1 is not readable",
    );
  });
});
