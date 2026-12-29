import { describe, expect, it } from "vitest";
import type { ComplianceDocument, RepositoryColumn } from "./document.ts";
import { pinChip, pinLines, pinRows, pinSummary, unknownPins } from "./pins.ts";
import { pinnedDocument, withUnknownNewest } from "./testPins.ts";

/** Every repository of the sample. */
const ALL = pinnedDocument().repositories.map((_, index) => index);

type Pin = NonNullable<RepositoryColumn["standards"]>[number];

/** Returns the repository `name` of `document`. */
function columnOf(document: ComplianceDocument, name: string): RepositoryColumn {
  const column = document.repositories.find((each) => each.name === `acme/${name}`);
  if (column === undefined) throw new Error(`no repository ${name}`);
  return column;
}

/** Returns the row of `standard`. */
function rowOf(document: ComplianceDocument, standard: string, columns = ALL) {
  const row = pinRows(document, columns).find((each) => each.name === standard);
  if (row === undefined) throw new Error(`no row ${standard}`);
  return row;
}

/** Returns what `name`'s cell of `standard` shows, one text for each chip. */
function cellOf(document: ComplianceDocument, standard: string, name: string) {
  const cell = rowOf(document, standard).cells.find((each) => each.repository === `acme/${name}`);
  return cell?.pins?.map((pin) => `${pin.newest ? "green" : "grey"} ${pin.word} ${pin.caption}`);
}

/** Returns a document whose repositories pin only what `pins` lists, one entry for each repository. */
function pinning(pins: readonly (readonly Pin[] | null)[], document = pinnedDocument()) {
  return {
    ...document,
    repositories: document.repositories.slice(0, pins.length).map((column, index) => {
      const own = pins[index] ?? null;
      return { ...column, standards: own === null ? null : [...own] };
    }),
  };
}

/** A pin of crumbkit. */
function kit(version: string | null, behind: number | null): Pin {
  return { standard: "crumbkit", source: "crumbkit/crumbkit", version, commit: null, behind };
}

describe("the rows of the pinned standards", () => {
  it("has one row for each standard that a shown repository pins", () => {
    const names = (columns: readonly number[]) =>
      pinRows(pinnedDocument(), columns).map((row) => row.name);
    expect(names(ALL)).toEqual([
      "crumbkit",
      "python-standards",
      "repo-standards",
      "rust-standards",
      "typescript-standards",
    ]);
    expect(names([0])).toEqual(["crumbkit", "repo-standards", "rust-standards"]);
    expect(names([4, 13])).toEqual([]);
  });

  it("names the newest version under the standard, and what a count of behind counts", () => {
    const line = (standard: string, document = pinnedDocument()) => {
      const row = rowOf(document, standard);
      return `${row.before}${row.newest}${row.after} | ${row.checker}`;
    };
    expect(line("crumbkit")).toBe("newest 0.7.1 · counts releases | pinned version");
    expect(line("rust-standards")).toBe(
      "no releases · newest f301c25 · counts rule changes | pinned commit",
    );
    expect(line("crumbkit", withUnknownNewest())).toBe("newest unknown | pinned version");
  });

  it("shows a chip for each pin with its age", () => {
    const document = pinnedDocument();
    expect(cellOf(document, "crumbkit", "anvil")).toEqual(["grey 0.6.16 5 behind"]);
    expect(cellOf(document, "crumbkit", "jar")).toEqual(["green 0.7.1 newest"]);
    expect(cellOf(document, "python-standards", "lantern")).toEqual(["green 0c8ed8a newest"]);
    expect(cellOf(document, "python-standards", "kettle")).toEqual(["green 654eb6e same rules"]);
    expect(cellOf(document, "crumbkit", "garnet")).toEqual([
      "grey 0.6.17 4 behind",
      "green 0.7.1 newest",
    ]);
  });

  it("tells a repository that adopts no such standard from one whose report does not say", () => {
    const row = rowOf(pinnedDocument(), "crumbkit");
    const pins = (name: string) =>
      row.cells.find((each) => each.repository === `acme/${name}`)?.pins;
    expect(pins("needle")).toEqual([]);
    expect(pins("candle")).toEqual([]);
    expect(pins("easel")).toBeNull();
  });

  it("shows a pin of an unknown newest version in grey", () => {
    const document = withUnknownNewest(["crumbkit"]);
    expect(cellOf(document, "crumbkit", "jar")).toEqual(["grey 0.7.1 newest unknown"]);
    expect(cellOf(document, "rust-standards", "anvil")).toEqual(["grey d721385 1 behind"]);
  });

  it("shows commits for an unknown newest version when two pins of one version differ", () => {
    const document = withUnknownNewest();
    // Two repositories pin rust-standards 0.1.0 at different commits.
    expect(cellOf(document, "rust-standards", "anvil")).toEqual(["grey d721385 newest unknown"]);
    expect(cellOf(document, "rust-standards", "barrel")).toEqual(["grey 7c9a757 newest unknown"]);
    expect(rowOf(document, "rust-standards").checker).toBe("pinned commit");
    // Every pin of repo-standards 0.1.0 names one commit.
    expect(cellOf(document, "repo-standards", "anvil")).toEqual(["grey 0.1.0 newest unknown"]);
    expect(rowOf(document, "repo-standards").checker).toBe("pinned version");
    // Two versions at two commits are told apart by their versions.
    expect(cellOf(document, "crumbkit", "garnet")).toEqual([
      "grey 0.6.17 newest unknown",
      "grey 0.7.1 newest unknown",
    ]);
  });

  it("decides on commits over the whole document, and keeps the version of a pin without one", () => {
    const at = (version: string | null, commit: string | null) => ({
      ...kit(version, null),
      commit,
    });
    const document = pinning(
      [[at("0.6.1", "a".repeat(40))], [at("0.6.1", "b".repeat(40))], [at("0.6.1", null)]],
      withUnknownNewest(["crumbkit"]),
    );
    // The other commit is in a repository that is not shown.
    const row = rowOf(document, "crumbkit", [0]);
    expect(row.cells.map((cell) => cell.pins?.[0]?.word)).toEqual(["aaaaaaa", "bbbbbbb", "0.6.1"]);
    expect(row.checker).toBe("pinned commit");
    expect(pinLines(document, columnOf(document, "anvil"))[0]?.pinned).toBe("aaaaaaa");
    const nameless = pinning([[at(null, "a".repeat(40))]], withUnknownNewest(["crumbkit"]));
    expect(rowOf(nameless, "crumbkit", [0]).checker).toBe("pinned commit");
  });

  it("reads sensibly when a pin names no version, no commit or no source", () => {
    const document = pinnedDocument();
    const chip = (pin: Partial<Pin>) => pinChip(document, { ...kit(null, null), ...pin });
    expect(chip({ commit: "abcdef1234" })).toEqual({
      word: "abcdef1",
      newest: false,
      caption: "age unknown",
    });
    expect(chip({}).word).toBe("no version");
    expect(chip({ version: "0.6.1", source: null })).toEqual({
      word: "0.6.1",
      newest: false,
      caption: "age unknown",
    });
    const rust = { standard: "rust-standards", source: "crumbkit/rust-standards", behind: 3 };
    expect(chip({ ...rust, version: "0.1.0" })).toEqual({
      word: "0.1.0",
      newest: false,
      caption: "3 behind",
    });
  });

  it("puts a pin without a source on the row of the standard's one source", () => {
    const base = pinnedDocument();
    const nameless = { ...kit("0.6.1", null), source: null };
    const document = pinning([[kit("0.7.1", 0)], [nameless]], {
      ...base,
      standards: [{ standard: "crumbkit", source: null, newest: null }, ...base.standards],
    });
    const rows = pinRows(document, [0, 1]);
    expect(rows.map((row) => `${row.before}${row.newest}`)).toEqual(["newest 0.7.1"]);
    expect(rows[0]?.cells.map((cell) => cell.pins?.map((pin) => pin.word))).toEqual([
      ["0.7.1"],
      ["0.6.1"],
    ]);
    // Every part reads the newest version through that source.
    expect(cellOf(document, "crumbkit", "barrel")).toEqual(["grey 0.6.1 age unknown"]);
    expect(unknownPins(document, [0, 1])).toBeNull();
    expect(unknownPins(document, [1])).toBeNull();
    expect(pinSummary(document, [0, 1])).toEqual({
      lead: "1 of 2",
      text: "repositories that use crumbkit pins its newest release.",
    });
    expect(pinLines(document, columnOf(document, "barrel"))).toMatchObject([
      { pinned: "0.6.1", newest: "0.7.1", age: { word: "age unknown", newest: false } },
    ]);
  });

  it("does not guess the source of a pin when two repositories publish its standard", () => {
    const base = pinnedDocument();
    const nameless = { ...kit("0.6.1", null), source: null };
    const fork = { ...kit("2.0.0", 0), source: "acme/crumbkit" };
    const document = pinning([[kit("0.7.1", 0)], [fork], [nameless]], {
      ...base,
      standards: [
        { standard: "crumbkit", source: null, newest: null },
        { standard: "crumbkit", source: "acme/crumbkit", newest: { by: "release", name: "2.0.0" } },
        ...base.standards,
      ],
    });
    expect(pinRows(document, [0, 1, 2]).map((row) => `${row.before}${row.newest}`)).toEqual([
      "no source · newest unknown",
      "acme/crumbkit · newest 2.0.0",
      "crumbkit/crumbkit · newest 0.7.1",
    ]);
    // A row says "newest unknown" for each standard that the sentence names.
    for (const columns of [[0, 1, 2], [0, 2], [2]]) {
      expect(unknownPins(document, columns)).toBe(
        "The newest version of 1 pinned standard is not known: crumbkit.",
      );
      expect(pinRows(document, columns).map((row) => row.newest)).toContain("newest unknown");
    }
  });

  it("keeps a row for each source when two repositories publish one name", () => {
    const base = pinnedDocument();
    const fork = { ...kit("2.0.0", 0), source: "acme/crumbkit" };
    const document = pinning([[kit("0.7.1", 0)], [fork]], {
      ...base,
      standards: [
        { standard: "crumbkit", source: "acme/crumbkit", newest: { by: "release", name: "2.0.0" } },
        ...base.standards,
      ],
    });
    expect(pinRows(document, [0, 1]).map((row) => `${row.before}${row.newest}`)).toEqual([
      "acme/crumbkit · newest 2.0.0",
      "crumbkit/crumbkit · newest 0.7.1",
    ]);
  });
});

describe("the sentence of the unknown newest versions", () => {
  it("names each standard, and is null when every newest version is known", () => {
    expect(unknownPins(pinnedDocument(), ALL)).toBeNull();
    expect(unknownPins(withUnknownNewest(["python-standards"]), ALL)).toBe(
      "The newest version of 1 pinned standard is not known: python-standards.",
    );
    expect(unknownPins(withUnknownNewest(), [0])).toBe(
      "The newest version of 3 pinned standards is not known: crumbkit, repo-standards and rust-standards.",
    );
  });

  it("leaves out a standard that no shown repository pins", () => {
    expect(unknownPins(withUnknownNewest(["python-standards"]), [0])).toBeNull();
  });
});

describe("the Standard pins line", () => {
  it("counts the repositories that pin the newest release of the standard with releases", () => {
    // garnet pins an old version beside the newest one, so it does not count.
    expect(pinSummary(pinnedDocument(), ALL)).toEqual({
      lead: "1 of 8",
      text: "repositories that use crumbkit pins its newest release. None pins the newest of every standard it uses.",
    });
  });

  it("says when none pins the newest of every standard, and follows the shown repositories", () => {
    expect(pinSummary(pinnedDocument(), [0, 1])).toEqual({
      lead: "0 of 2",
      text: "repositories that use crumbkit pin its newest release. None pins the newest of every standard it uses.",
    });
    expect(pinSummary(pinnedDocument(), [4, 12, 13])).toBeNull();
  });

  it("counts the repositories whose every pin is the newest", () => {
    const text = (pins: readonly (readonly Pin[])[]) =>
      pinSummary(pinning(pins), [0, 1, 2])?.text.replace(/^.*?\. /, "");
    expect(text([[kit("0.7.1", 0)], [kit("0.6.9", 9)]])).toBe(
      "1 of 2 repositories pins the newest of every standard it uses.",
    );
    expect(text([[kit("0.7.1", 0)], [kit("0.7.1", 0)], [kit("0.6.9", 9)]])).toBe(
      "2 of 3 repositories pin the newest of every standard they use.",
    );
  });

  it("counts the rules of a standard without releases when none has releases", () => {
    expect(pinSummary(pinnedDocument(), [10])).toEqual({
      lead: "0 of 1",
      text: "repository that uses repo-standards pin its newest rules. None pins the newest of every standard it uses.",
    });
  });

  it("says nothing of every standard while an unknown age could change it", () => {
    const document = pinning([[kit("0.7.1", 0), { ...kit("1.0.0", null), standard: "other" }]]);
    expect(pinSummary(document, [0])).toEqual({
      lead: "1 of 1",
      text: "repository that uses crumbkit pins its newest release.",
    });
  });

  it("says that the newest versions are not known when none is", () => {
    expect(pinSummary(withUnknownNewest(), [0])).toEqual({
      lead: "",
      text: "The newest version of 3 pinned standards is not known: crumbkit, repo-standards and rust-standards.",
    });
  });
});

describe("the pins of one repository", () => {
  it("has a line for each pin with the newest version and the age", () => {
    const document = withUnknownNewest(["repo-standards"]);
    expect(
      pinLines(document, columnOf(document, "jar")).map((line) => [
        line.standard,
        line.pinned,
        line.newest,
        line.age,
      ]),
    ).toEqual([
      ["crumbkit", "0.7.1", "0.7.1", { word: "newest", newest: true }],
      ["repo-standards", "0.1.0", "unknown", { word: "unknown", newest: false }],
    ]);
  });

  it("has none when the report does not say", () => {
    const document = pinnedDocument();
    expect(pinLines(document, columnOf(document, "easel"))).toEqual([]);
  });
});
