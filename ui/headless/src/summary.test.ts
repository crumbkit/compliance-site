import { describe, expect, it } from "vitest";
import rollups from "../../../tests/fixtures/rollups/compliance.json" with { type: "json" };
import { type ComplianceDocument, parseDocument } from "./document.ts";
import { type MatrixRow, matrixRows } from "./matrix.ts";
import { type RollUpChoice, rollUpRows, type SummaryView, summaryView } from "./summary.ts";
import { fixtureDocument, withColumn } from "./testDocuments.ts";
import { phraseText } from "./words.ts";

/** Every repository of the sample: cabin, charts, ferry, lantern, notes, rules. */
const ALL = [0, 1, 2, 3, 4, 5];

/** Returns the sample, with `change` applied to its document. */
function sample(change: (data: ComplianceDocument) => void = () => {}): ComplianceDocument {
  const document = structuredClone(parseDocument(rollups));
  change(document);
  return document;
}

/** Returns the summary of `document` over `indexes`. */
function viewOf(document = sample(), indexes: readonly number[] = ALL): SummaryView {
  const view = summaryView(document, indexes);
  if (view === null) throw new Error("the document has no roll-ups");
  return view;
}

/** Returns the line `key` of the card `by`. */
function lineOf(view: SummaryView, by: RollUpChoice["by"], key: string) {
  const line = view.cards.find((card) => card.by === by)?.lines.find((each) => each.key === key);
  if (line === undefined) throw new Error(`no line ${key}`);
  return line;
}

/** Returns a line's counts: compliant, failing, stale, opted out. */
function figures(view: SummaryView, by: RollUpChoice["by"], key: string) {
  return lineOf(view, by, key).counts?.map((count) => count.word);
}

/** Returns what `choice` keeps of the sample, and its rows' names. */
function keptBy(choice: RollUpChoice, document = sample(), indexes: readonly number[] = ALL) {
  const rows = matrixRows(document);
  const found = rollUpRows(document, rows, indexes, choice);
  if (found === null) return null;
  return { ...found, rows: rows.filter(found.keeps).map((row: MatrixRow) => row.id) };
}

describe("the summary of a compliance-site/config/v2 page", () => {
  it("is null for a document built from a v1 config", () => {
    expect(summaryView(fixtureDocument(), [0, 1, 2, 3])).toBeNull();
  });

  it("names when and from what the page was built", () => {
    const view = viewOf();
    expect(view.heading).toBe("example compliance");
    expect(phraseText(view.built)).toBe(
      "Built 2026-12-01 07:00 UTC from each repository's newest ci.yml run on main · rules from example/rules at a1b2c3d · a check older than 7 days reads stale",
    );
  });

  it("names no one workflow when the repositories' workflows differ, and no run when their branches do", () => {
    const workflow = sample((data) => {
      const source = data.repositories[1]?.source;
      if (source != null) source.workflow = "self-test.yml";
    });
    expect(phraseText(viewOf(workflow).built)).toContain("newest CI run on main");
    const branch = sample((data) => {
      const source = data.repositories[1]?.source;
      if (source != null) source.branch = "trunk";
    });
    expect(phraseText(viewOf(branch).built)).toContain("each repository's newest report ·");
  });

  it("says what the page covers, how many reports are missing and what it leaves out", () => {
    const view = viewOf();
    expect(view.covers).toBe(
      "This page covers 6 example repositories. 1 of them sent no report that this page can read. It leaves out 4 repositories; each is listed below with the reason. It measures what each repository's trew report states. GitHub settings, such as rulesets and Dependabot security updates, are not in any report, so the page does not measure them.",
    );
    expect(view.leftOutLabel).toBe("4 repositories left out");
    expect(view.leftOut.map((item) => item.repositories.length)).toEqual([1, 3]);
    expect(view.leftOutPrivate).toBeNull();
  });

  it.each([
    [1, "5 repositories", "This page leaves out 1 private repository."],
    [5, "9 repositories", "This page leaves out 5 private repositories."],
  ])("counts %i private repositories among those left out and names none", (count, out, said) => {
    const view = viewOf(
      sample((data) => {
        data.left_out_private = count;
      }),
    );
    expect(view.leftOutLabel).toBe(`${out} left out`);
    expect(view.leftOutPrivate).toBe(said);
    expect(view.leftOut).toEqual(viewOf().leftOut);
    expect(view.covers).toContain(`It leaves out ${out}. It measures`);
  });

  it.each([
    [1, "1 repository", "This page leaves out 1 private repository."],
    [5, "5 repositories", "This page leaves out 5 private repositories."],
  ])("says so when the page leaves out only %i private", (count, out, said) => {
    const view = viewOf(
      sample((data) => {
        delete data.left_out;
        data.left_out_private = count;
      }),
    );
    expect(view.leftOutLabel).toBe(`${out} left out`);
    expect(view.leftOutPrivate).toBe(said);
    expect(view.leftOut).toEqual([]);
    expect(view.covers).toContain(`It leaves out ${out}. It measures`);
  });

  it("says every covered repository uploads a trew report only when each report was read", () => {
    const whole = sample((data) => {
      data.repositories = data.repositories.filter((column) => column.report !== "no_report");
      data.left_out = [];
    });
    const view = viewOf(whole, [0, 1, 2, 3, 4]);
    expect(view.covers).toMatch(
      /^This page covers 5 example repositories: every repository whose CI uploads a trew report\. It measures/,
    );
    expect(view.leftOutLabel).toBeNull();
  });

  it("counts each repository once on a line, in its state", () => {
    const view = viewOf();
    expect(figures(view, "language", "Rust")).toEqual(["0", "0", "2", "1"]);
    expect(lineOf(view, "language", "Rust").detail).toBe("rust-standards, 3 repositories");
    expect(figures(view, "kind", "library")).toEqual(["0", "1", "1", "0"]);
    expect(lineOf(view, "kind", "library")).toMatchObject({
      name: "Libraries",
      detail: "lantern, notes",
    });
    expect(figures(view, "concern", "CI and tests")).toEqual(["4", "1", "1", "0"]);
    expect(lineOf(view, "language", "Rust").counts?.[2]?.spoken).toBe(
      "Rust, stale: 2 repositories",
    );
  });

  it("gives the reason of a line that nothing measures, and no count", () => {
    expect(lineOf(viewOf(), "language", "Shell")).toMatchObject({
      counts: null,
      reason: "No shell standard exists.",
    });
  });

  it("counts a repository's checks, and draws no report in place of a count", () => {
    const view = viewOf();
    expect(figures(view, "repository", "example/ferry")).toEqual(["4", "0", "2", "0"]);
    expect(figures(view, "repository", "example/notes")).toEqual(["0", "0", "0", "no report"]);
    expect(lineOf(view, "repository", "example/notes").detail).toBe(
      "No report: the newest ci.yml run on main uploaded no compliance artifact.",
    );
  });

  it("counts opted-out and n/a checks in one column of the By repository card, before Stale and Failing", () => {
    const view = viewOf();
    const card = view.cards.find((each) => each.by === "repository");
    expect(card?.countHeadings).toEqual(["Current", "Opted out · n/a", "Stale", "Failing"]);
    expect(figures(view, "repository", "example/cabin")).toEqual(["5", "1", "0", "0"]);
    expect(figures(view, "repository", "example/lantern")).toEqual(["4", "1", "1", "0"]);
    expect(lineOf(view, "repository", "example/lantern").counts?.[1]?.spoken).toBe(
      "example/lantern, opted out or n/a: 1 check",
    );
    const language = view.cards.find((each) => each.by === "language");
    expect(language?.countHeadings).toEqual(["Compliant", "Failing", "Stale", "Opted out"]);
  });

  it("gives each repository a chip: green when nothing fails or is stale", () => {
    const view = viewOf();
    const chip = (name: string) => lineOf(view, "repository", name).chip;
    expect(chip("example/cabin")).toEqual({ state: "compliant", word: "green" });
    expect(chip("example/ferry")).toEqual({ state: "stale", word: "stale" });
    expect(chip("example/lantern")).toEqual({ state: "stale", word: "stale" });
    expect(chip("example/charts")).toEqual({ state: "failing", word: "failing" });
    expect(chip("example/notes")).toEqual({ state: "failing", word: "failing" });
    expect(lineOf(view, "language", "Rust").chip).toBeNull();
  });

  it("says no report was found when no fetch record names a run", () => {
    const document = sample((data) => {
      for (const column of data.repositories) column.newest_run = null;
    });
    expect(lineOf(viewOf(document), "repository", "example/notes").detail).toBe(
      "The page found no report for this repository.",
    );
  });

  it("says when the newest report could not be read", () => {
    const document = withColumn("example/notes", { report: "invalid_report" }, sample());
    expect(lineOf(viewOf(document), "repository", "example/notes").detail).toBe(
      "The page could not read this repository's newest report.",
    );
  });

  it("names the repositories a line leaves out and why a report fails the adoption line", () => {
    const captions = viewOf().cards.map((card) => card.captions);
    expect(captions).toEqual([
      [
        "notes sent no report that this page can read, so its languages are not known and no line here counts it.",
      ],
      [],
      [
        "The report of ferry differs from its standards, so standards.toml adoption counts it as failing.",
        "Toolchain pins counts 5 repositories. rules reports no check in it, so it is not in that line.",
      ],
      ["The numbers here count checks. A repository is green when nothing fails or is stale."],
    ]);
  });

  it("says how many rules have no result in any report, each once, whichever repositories are shown", () => {
    const one = withColumn("example/cabin", { not_reported: ["/rules/rust/spawn"] }, sample());
    expect(viewOf(one).unreported).toBe(
      "1 more rule has no check and no opt-out in any report that this page can read, so no count here includes it. A repository's page lists it when its own report names it as not reported. A report in an older format can leave such rules out, so the real number can be higher.",
    );
    const two = withColumn(
      "example/ferry",
      { not_reported: ["/rules/rust/fuzz", "/rules/rust/spawn"] },
      one,
    );
    const sentence =
      "2 more rules have no check and no opt-out in any report that this page can read, so no count here includes them. Each repository's page lists the ones that its own report names as not reported. A report in an older format can leave such rules out, so the real number can be higher.";
    expect(viewOf(two).unreported).toBe(sentence);
    expect(viewOf(two, [5]).unreported).toBe(sentence);
    expect(viewOf(two).cards).toEqual(viewOf().cards);
  });

  it("keeps the number and the counts when another report leaves its rules without a result out", () => {
    const rules = ["/rules/rust/fuzz", "/rules/rust/spawn"];
    const named = withColumn("example/cabin", { not_reported: rules }, sample());
    // lantern's report is in the older format, which lists no such rule.
    expect(named.repositories[3]?.not_reported).toEqual([]);
    expect(viewOf(named).unreported).toMatch(/^2 more rules have no check and no opt-out/);
    expect(viewOf(named).cards).toEqual(viewOf().cards);
  });

  it.each(["no_report", "invalid_report"] as const)(
    "counts the rules that the other reports name when one repository reads %s",
    (report) => {
      const named = withColumn("example/cabin", { not_reported: ["/rules/rust/spawn"] }, sample());
      const document = withColumn("example/notes", { report, not_reported: [] }, named);
      expect(viewOf(document).unreported).toMatch(/^1 more rule has no check and no opt-out/);
    },
  );

  it("says nothing of such rules when every rule a report names has a row", () => {
    expect(viewOf().unreported).toBeNull();
  });

  it("counts only the shown repositories, and draws no kind that none of them has", () => {
    const view = viewOf(sample(), [0, 2]);
    expect(figures(view, "language", "Rust")).toEqual(["0", "0", "1", "1"]);
    expect(view.cards[1]?.lines.map((line) => line.key)).toEqual(["command-line-tool", "service"]);
    expect(view.covers).toContain("covers 6 example repositories");
  });
});

describe("the rows that a count of the summary stands for", () => {
  it("keeps the line's rows and repositories in the state", () => {
    const kept = keptBy({ by: "language", line: "Rust", state: "stale" });
    expect(kept?.columns).toEqual([2, 3]);
    expect(kept?.rows).toEqual(["/rules/rust/clock", "/rules/rust/owned-threads"]);
    expect(kept?.title).toBe("Rust · Stale");
    expect(kept?.text).toBe(
      "the 2 Rust rows where ferry or lantern is stale or not reported, with those 2 repositories.",
    );
  });

  it("leaves out a row of another group and a repository's own rule, though they are stale too", () => {
    const document = sample((data) => {
      for (const row of data.rows) {
        const ferry = row.cells[2];
        if (row.id === "/rules/docs/readme" && ferry) ferry.state = "stale";
        if (row.id === "/rules/rust/owned-threads") row.source = "repository";
      }
    });
    const kept = keptBy({ by: "language", line: "Rust", state: "stale" }, document);
    expect(kept?.rows).toEqual(["/rules/rust/clock"]);
    const ferry = keptBy({ by: "repository", line: "example/ferry", state: "stale" }, document);
    expect(ferry?.rows).toEqual([
      "/rules/docs/readme",
      "/rules/rust/clock",
      "/rules/rust/owned-threads",
    ]);
  });

  it("counts a suite on a concern's line", () => {
    const kept = keptBy({ by: "concern", line: "CI and tests", state: "stale" });
    expect(kept?.columns).toEqual([5]);
    expect(kept?.text).toBe("the 1 CI and tests row where rules is stale, with that repository.");
  });

  it("keeps the rules of the named row that a concern counts, and no other row of the matrix", () => {
    const document = sample((data) => {
      data.named_rows = [
        {
          title: "Clocks",
          rules: [{ id: "/rules/rust/clock", sentence: "One clock.", states: [] }],
          states: [],
        },
      ];
      const line = data.rollups?.concerns.find((each) => each.name === "CI and tests");
      if (line === undefined) throw new Error("the sample has no such concern");
      line.measure = "row";
      line.row = "Clocks";
      line.groups = [];
    });
    const kept = keptBy({ by: "concern", line: "CI and tests", state: "stale" }, document);
    expect(kept?.columns).toEqual([5]);
    expect(kept?.rows).toEqual([]);
    const cell = document.rollups?.concerns.find((each) => each.name === "CI and tests")?.cells[2];
    if (cell === undefined) throw new Error("the concern has no cell for ferry");
    cell.state = "stale";
    const ferry = keptBy({ by: "concern", line: "CI and tests", state: "stale" }, document);
    expect(ferry?.rows).toEqual(["/rules/rust/clock"]);
  });

  it("keeps each row of a repository without a report on the line of its kind", () => {
    const kept = keptBy({ by: "kind", line: "library", state: "failing" });
    expect(kept?.columns).toEqual([4]);
    expect(kept?.text).toMatch(
      /^the \d+ rows where notes is without a report, with that repository\.$/,
    );
  });

  it("keeps every row that reaches a repository the adoption line counts", () => {
    const kept = keptBy({ by: "concern", line: "standards.toml adoption", state: "failing" });
    expect(kept?.columns).toEqual([2, 4]);
    expect(kept?.text).toMatch(
      /^the \d+ rows that reach ferry or notes, with those 2 repositories\.$/,
    );
    expect(kept?.rows).toContain("/rules/docs/readme");
  });

  it("keeps one repository's checks in the state", () => {
    const opted = keptBy({ by: "repository", line: "example/cabin", state: "opted_out" });
    expect(opted?.rows).toEqual(["/rules/rust/owned-threads"]);
    expect(opted?.text).toBe("the 1 row where cabin has opted out, with that repository.");
    expect(opted?.title).toBe("example/cabin · Opted out · n/a");
    const na = keptBy({ by: "repository", line: "example/lantern", state: "opted_out" });
    expect(na?.rows).toEqual(["/rules/rust/atomic-writes"]);
    expect(na?.text).toBe("the 1 row where lantern is n/a, with that repository.");
    const current = keptBy({ by: "repository", line: "example/cabin", state: "compliant" });
    expect(current?.title).toBe("example/cabin · Current");
    expect(current?.rows).toHaveLength(5);
  });

  it("says when no row holds a check of a repository in the state", () => {
    const document = sample();
    const found = rollUpRows(document, [], ALL, { by: "kind", line: "library", state: "failing" });
    expect(found?.text).toBe("no report states a rule here for notes, so there is no row to show.");
  });

  it("leaves a rule in trial out", () => {
    const document = sample((data) => {
      for (const row of data.rows) if (row.id === "/rules/rust/clock") row.trial = true;
    });
    const kept = keptBy({ by: "language", line: "Rust", state: "stale" }, document);
    expect(kept?.rows).toEqual(["/rules/rust/owned-threads"]);
  });

  it("is null for an unknown line, an unmeasured one and a state no shown repository is in", () => {
    expect(keptBy({ by: "language", line: "Cobol", state: "stale" })).toBeNull();
    expect(keptBy({ by: "language", line: "Shell", state: "stale" })).toBeNull();
    expect(keptBy({ by: "kind", line: "robot", state: "stale" })).toBeNull();
    expect(keptBy({ by: "repository", line: "example/none", state: "stale" })).toBeNull();
    expect(keptBy({ by: "language", line: "Rust", state: "stale" }, sample(), [0, 1])).toBeNull();
  });
});
