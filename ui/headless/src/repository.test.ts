import { describe, expect, it } from "vitest";
import { repositoryAddress, repositoryView } from "./repository.ts";
import {
  branchRun,
  fixtureDocument,
  withColumn,
  withEveryCheckCurrent,
  withFacts,
  withPassing,
  withRow,
  withStaleReport,
  withState,
  withSupersededReport,
  withTrial,
} from "./testDocuments.ts";

const none = repositoryAddress.parse("");
const size = repositoryAddress.parse("?rule=%2Frules%2Frust%2Ffile-size");

describe("repositoryView of one repository (artboards 47, 55 and 56)", () => {
  const view = repositoryView(fixtureDocument(), "owner/api", none);
  const sizeView = repositoryView(fixtureDocument(), "owner/api", size);

  it("says what the repository fails and where its report came from", () => {
    expect(view?.headline).toBe(
      "owner/api fails 7 rules and 1 suite, and 1 of its checks is not readable",
    );
    expect(view?.subtitle).toBe("Report at e36c021, 1 h before the snapshot");
    expect(repositoryView(fixtureDocument(), "owner/ci", none)?.subtitle).toBe(
      "Report from run #7 at a490ff2, 1 h before the snapshot",
    );
  });

  it("lists the measured rules with a budget's long checker, a version rule's short one, and what they measured", () => {
    expect(
      view?.measured.rows.map((row) => [row.name, row.checker, row.measured, row.word]),
    ).toEqual([
      ["Each repository has a command reference", "exists", "missing", "failing"],
      [
        "The docs are a tree within their level budgets",
        "doc tree",
        "1 over level, 1 too deep, 2 unlinked",
        "failing",
      ],
      [
        "No Rust file names the owner",
        "pattern · match-only",
        "2 matches: src/main.rs line 1",
        "failing",
      ],
      [
        "Keep each Rust file under 60 bytes",
        "budget · bytes per file · max 60",
        "1 file over: src/main.rs 67",
        "failing",
      ],
      [
        "No handler serves every route",
        "pattern · pattern",
        "1 match: src/main.rs line 1",
        "failing",
      ],
      ["Pin Rust 1.99 or later", "version", "rust-toolchain.toml pins 1.90.0", "failing"],
    ]);
  });

  it("lists a failing measured rule before those that pass, keeping the document's order otherwise", () => {
    const passing = withPassing("owner/api", "/rules/rust/file-size");
    const api = repositoryView(passing, "owner/api", none);
    expect(api?.measured.rows.map((row) => [row.name, row.word]).slice(3)).toEqual([
      ["No handler serves every route", "failing"],
      ["Pin Rust 1.99 or later", "failing"],
      ["Keep each Rust file under 60 bytes", "current"],
    ]);
  });

  it("sets the paths it measured in the mono face", () => {
    expect(view?.measured.rows.map((row) => row.measuredPhrase)).toEqual([
      ["missing"],
      ["1 over level, 1 too deep, 2 unlinked"],
      ["2 matches: ", { mono: "src/main.rs" }, " line 1"],
      ["1 file over: ", { mono: "src/main.rs" }, " 67"],
      ["1 match: ", { mono: "src/main.rs" }, " line 1"],
      [{ mono: "rust-toolchain.toml" }, " pins 1.90.0"],
    ]);
  });

  it("says that a review or a CI job judges its written rules", () => {
    expect(view?.written.caption).toBe("Judged by a review or a CI job");
  });

  it("heads the failing panel's table with the budget's unit and gives it no Checker or Reads row", () => {
    expect(sizeView?.selected?.overHeader).toBe("Bytes");
    const terms = sizeView?.selected?.fields.map((field) => field.term);
    expect(terms).not.toContain("Reads");
    expect(terms).not.toContain("Checker");
    const measuredAt = sizeView?.selected?.fields.find((field) => field.term === "Measured at");
    expect(measuredAt?.phrase).toEqual([{ mono: "e36c021" }]);
  });

  it("lists the zero rules with their suite and newest run", () => {
    expect(view?.zero.rows.map((row) => [row.suite, row.measured, row.word])).toEqual([
      ["/suites/signer-callers", "remaining 2 · 4 d old, and the rule allows 7 d", "failing"],
    ]);
  });

  it("lists only the suites that name the repository, with their run and result", () => {
    expect(view?.suites.rows.map((row) => [row.id, row.run, row.commitsSince, row.result])).toEqual(
      [["/suites/api-rust-standard", "1 d ago at 64c216a", 1, "1 case failed: RUST-7"]],
    );
  });

  it("lists the written rules that reach it", () => {
    expect(view?.written.rows.map((row) => [row.name, row.word])).toEqual([
      ["No pull request body names a customer", "written"],
      ["Document each public item", "written"],
      ["Name each server handler after its route", "written"],
      ["Write the README plainly", "not readable"],
      ["Write each pull request body plainly", "written"],
    ]);
  });

  it("opens the first failing rule when the address names none", () => {
    expect(view?.selected?.id).toBe("/rules/docs/reference");
    expect(view?.selected?.label).toBe("Failing · Each repository has a command reference");
    expect(sizeView?.selected?.over).toEqual([{ file: "/src/main.rs", used: 67 }]);
  });

  it("opens the rule the address names, and ignores one that does not reach the repository", () => {
    const named = repositoryView(
      fixtureDocument(),
      "owner/api",
      repositoryAddress.parse("?rule=%2Frules%2Ftoolchains%2Frust"),
    );
    expect(named?.selected?.id).toBe("/rules/toolchains/rust");
    expect(named?.selected?.behind).toEqual([
      { file: "/rust-toolchain.toml", line: 1, found: "1.90.0" },
    ]);
    const elsewhere = repositoryView(
      fixtureDocument(),
      "owner/api",
      repositoryAddress.parse("?rule=%2Frules%2Fapp%2Fhandlers"),
    );
    expect(elsewhere?.selected?.id).toBe("/rules/docs/reference");
  });

  it("puts failing checks first in the phone's one list", () => {
    expect(view?.checks.map((check) => [check.name, check.word])).toEqual([
      ["Each repository has a command reference", "failing"],
      ["The docs are a tree within their level budgets", "failing"],
      ["No Rust file names the owner", "failing"],
      ["Keep each Rust file under 60 bytes", "failing"],
      ["No handler serves every route", "failing"],
      ["Pin Rust 1.99 or later", "failing"],
      ["No service still calls the v1 webhook signer", "failing"],
      ["Rust standard suite", "failing"],
    ]);
  });

  it("explains each state it shows, with the document's window", () => {
    expect(view?.legend.map((entry) => entry.word)).toEqual([
      "current",
      "stale",
      "failing",
      "no report",
    ]);
    expect(view?.legend[2]?.meaning).toBe(
      "A budget is over, a pin is behind, a pattern matched, a doc is over its level, too deep or unlinked, an exists or contains rule found no file, a contains rule's files lack an expression, a measure is not 0, or the newest run failed a case.",
    );
    expect(view?.legend[1]?.meaning).toBe(
      "The newest report or clean run is older than 7 days, no clean run exists, or a written rule has no recorded result or an out-of-date review.",
    );
  });

  it("names every line's state for a screen reader", () => {
    for (const row of view?.measured.rows ?? []) expect(row.spoken).toMatch(/: failing|: current/);
  });

  it("returns null for a repository the document does not hold", () => {
    expect(repositoryView(fixtureDocument(), "owner/nowhere", none)).toBeNull();
  });

  it("says a repository sent no report, and opens nothing", () => {
    const gone = repositoryView(fixtureDocument(), "owner/gone", none);
    expect(gone?.headline).toBe("owner/gone sent no report");
    expect(gone?.selected).toBeNull();
  });

  it("counts a stale report's checks", () => {
    const ci = repositoryView(withStaleReport("owner/ci", 9), "owner/ci", none);
    expect(ci?.headline).toBe(
      "owner/ci fails 3 rules, 4 of its checks are stale, and 1 is not readable",
    );
  });
});

describe("repositoryView of a document with the fetch's runs (artboard 55)", () => {
  it("says how many commits the branch has had since the report's run", () => {
    const count = (commits: number | null) =>
      repositoryView(
        withColumn("owner/ci", {
          commits_since: commits,
          report_run: branchRun("owner/ci", 7, 3600, true),
        }),
        "owner/ci",
        none,
      )?.commitsSince;
    expect([count(3), count(1), count(0), count(null)]).toEqual([
      "3 commits on main since that run",
      "1 commit on main since that run",
      "no commit on main since that run",
      null,
    ]);
  });

  it("lists the globs a rule applies to after its purpose, in the mono face", () => {
    const document = fixtureDocument();
    const rows = document.rows.map((row) =>
      row.id === "/rules/rust/file-size" ? { ...row, paths: ["**/*.rs", "build.rs"] } : row,
    );
    const view = repositoryView({ ...document, rows }, "owner/api", size);
    const terms = view?.selected?.fields.map((field) => field.term) ?? [];
    expect(terms.indexOf("Applies to")).toBe(terms.indexOf("Purpose") + 1);
    expect(view?.selected?.fields.find((field) => field.term === "Applies to")?.phrase).toEqual([
      { mono: "**/*.rs" },
      ", ",
      { mono: "build.rs" },
    ]);
    const without = repositoryView(fixtureDocument(), "owner/api", size);
    expect(without?.selected?.fields.map((field) => field.term)).not.toContain("Applies to");
  });

  it("names the newest run of a repository whose newest run uploaded none, and says so in its legend", () => {
    const view = repositoryView(withSupersededReport("owner/app"), "owner/app", none);
    expect(view?.headline).toBe("owner/app sent no report");
    expect(view?.subtitle).toBe("Main run #12 finished without uploading a controls report.");
    expect(view?.legend[3]?.meaning).toBe(
      "The repository's newest main run uploaded no report, so its rules have no state.",
    );
  });
});

describe("a repository's headline counts the checks that are not readable", () => {
  /** `document`, every check current by default, with owner/app's cell of each of `rules` reading `state`. */
  const reading = (
    state: "failing" | "stale" | "not_readable",
    rules: readonly string[],
    document = withEveryCheckCurrent(),
  ) => rules.reduce((each, rule) => withState("owner/app", rule, state, each), document);
  const headline = (document: ReturnType<typeof withEveryCheckCurrent>) =>
    repositoryView(document, "owner/app", none)?.headline;

  it("says the repository passes every check only when none is unreadable", () => {
    expect(headline(withEveryCheckCurrent())).toBe("owner/app passes every check");
    expect(headline(reading("not_readable", ["/rules/rust/file-size"]))).toBe(
      "owner/app fails nothing, and 1 of its checks is not readable",
    );
    expect(headline(reading("not_readable", ["/rules/rust/file-size", "/rules/docs/tree"]))).toBe(
      "owner/app fails nothing, and 2 of its checks are not readable",
    );
  });

  it("counts them after the stale checks", () => {
    const stale = reading("stale", ["/rules/docs/reference"]);
    expect(headline(stale)).toBe("owner/app fails nothing, and 1 of its checks is stale");
    expect(headline(reading("not_readable", ["/rules/rust/file-size"], stale))).toBe(
      "owner/app fails nothing, 1 of its checks is stale, and 1 is not readable",
    );
    const two = reading("stale", ["/rules/privacy/owner-name"], stale);
    expect(
      headline(reading("not_readable", ["/rules/rust/file-size", "/rules/docs/tree"], two)),
    ).toBe("owner/app fails nothing, 2 of its checks are stale, and 2 are not readable");
  });

  it("counts them after the failing and stale checks", () => {
    const failing = reading("failing", ["/rules/toolchains/rust"]);
    expect(headline(failing)).toBe("owner/app fails 1 rule");
    expect(headline(reading("not_readable", ["/rules/rust/file-size"], failing))).toBe(
      "owner/app fails 1 rule, and 1 of its checks is not readable",
    );
    const both = reading("stale", ["/rules/docs/reference"], failing);
    expect(headline(both)).toBe("owner/app fails 1 rule, and 1 of its checks is stale");
    expect(headline(reading("not_readable", ["/rules/rust/file-size"], both))).toBe(
      "owner/app fails 1 rule, 1 of its checks is stale, and 1 is not readable",
    );
  });

  it("leaves out a trial rule's unreadable check", () => {
    const trial = withTrial(["/rules/rust/file-size"], withEveryCheckCurrent());
    expect(headline(reading("not_readable", ["/rules/rust/file-size"], trial))).toBe(
      "owner/app passes every check",
    );
  });

  it("says a repository whose report is unreadable sent no report, as before", () => {
    expect(repositoryView(fixtureDocument(), "owner/gone", none)?.headline).toBe(
      "owner/gone sent no report",
    );
  });
});

describe("the limit a repository's page gives a budget", () => {
  const SIZE = "/rules/rust/file-size";
  /** `document` with `repository`'s file-size cell judged against `max`. */
  const judged = (repository: string, max: number | null, document = fixtureDocument()) =>
    withFacts(repository, SIZE, (facts) => ({ ...facts, max }), document);
  const checker = (document: ReturnType<typeof fixtureDocument>, repository: string) =>
    repositoryView(document, repository, none)?.measured.rows.find((row) => row.id === SIZE)
      ?.checker;

  it("gives the limit that judged the repository beside the shared one when they differ", () => {
    const raised = "budget · bytes per file · max 120 here, shared limit 60";
    expect(checker(judged("owner/app", 120), "owner/app")).toBe(raised);
    expect(checker(judged("owner/api", 120), "owner/api")).toBe(raised);
    expect(checker(judged("owner/app", 120, withStaleReport("owner/app", 9)), "owner/app")).toBe(
      raised,
    );
    expect(checker(judged("owner/app", 30), "owner/app")).toBe(
      "budget · bytes per file · max 30 here, shared limit 60",
    );
  });

  it("gives the shared limit alone when the limits match or the report gives none", () => {
    expect(checker(judged("owner/app", 60), "owner/app")).toBe("budget · bytes per file · max 60");
    expect(checker(judged("owner/app", null), "owner/app")).toBe(
      "budget · bytes per file · max 60",
    );
  });

  it("gives a repository's own rule its own limit alone", () => {
    const own = withRow(SIZE, { source: "repository" }, judged("owner/app", 120));
    expect(checker(own, "owner/app")).toBe("budget · bytes per file · max 120");
  });
});
