// The versions of the standards that repositories pin: the section of the
// matrix with one row per standard, the line above the table for a standard
// whose newest version is not known, the line of the By configuration card
// and the card of a repository's own page. A pin has no state, so none of
// this changes a count or a colour of a rule.
import type { ComplianceDocument, RepositoryColumn } from "./document.ts";
import { andList, shortCommit } from "./words.ts";

/** One pinned standard with its newest version. */
type Standard = ComplianceDocument["standards"][number];

/** One entry of a repository's pins. */
type Pin = NonNullable<RepositoryColumn["standards"]>[number];

/** What names a standard: a pin, or an entry of the document's standards. */
type Named = Pick<Pin, "standard" | "source">;

/** One pin as the pages draw it. */
export interface PinChip {
  /** The pinned version, or the start of the pinned commit. */
  readonly word: string;
  /** Whether the pin holds the newest rules, which draws the chip green. */
  readonly newest: boolean;
  /** The chip's age, such as "newest", "same rules", "3 behind" or "newest unknown". */
  readonly caption: string;
}

/** What one repository pins of a standard. */
export interface PinCell {
  readonly repository: string;
  /** Every version it pins: none when it does not adopt the standard, and null when its report does not say. */
  readonly pins: readonly PinChip[] | null;
}

/** One standard's row of the matrix. */
export interface PinRow {
  readonly key: string;
  readonly name: string;
  /** Under the name, before the newest version: "no releases · ", with the source when two sources share the name. */
  readonly before: string;
  /** Under the name: "newest 0.7.1", "newest f301c25" or "newest unknown". */
  readonly newest: string;
  /** After the newest version: what a count of "behind" counts. */
  readonly after: string;
  /** What the row compares, "pinned version" or "pinned commit". */
  readonly checker: string;
  /** One cell for each repository of the document. */
  readonly cells: readonly PinCell[];
}

/** One line of the card on a repository's page. */
export interface PinLine {
  readonly key: string;
  readonly standard: string;
  readonly pinned: string;
  readonly newest: string;
  readonly age: { readonly word: string; readonly newest: boolean };
}

/**
 * Returns the source of `named` in lower case, because GitHub reads a source
 * in any case. One without a source has the one source that the document
 * knows for its standard, and null when it knows none or several.
 */
function sourceOf(document: ComplianceDocument, named: Named): string | null {
  if (named.source !== null) return named.source.toLowerCase();
  const known = new Set(
    document.standards.flatMap((each) =>
      each.standard === named.standard && each.source !== null ? [each.source.toLowerCase()] : [],
    ),
  );
  const [only = null] = known;
  return known.size === 1 ? only : null;
}

/** Whether `a` and `b` name one standard of one source. */
function same(document: ComplianceDocument, a: Named, b: Named): boolean {
  return a.standard === b.standard && sourceOf(document, a) === sourceOf(document, b);
}

/** Returns the newest version of the standard of `named`, or null when it is not known. */
function newestOf(document: ComplianceDocument, named: Named): Standard["newest"] {
  return (
    document.standards.find((each) => each.newest !== null && same(document, each, named))
      ?.newest ?? null
  );
}

/**
 * Whether the chips of the standard of `named` show commits. When its newest
 * version is not known, they show versions, unless two pins anywhere in the
 * document have one version at two commits or no pin has a version.
 */
function byCommit(document: ComplianceDocument, named: Named): boolean {
  const newest = newestOf(document, named);
  if (newest !== null) return newest.by === "commit";
  const versions = document.repositories
    .flatMap((column) => column.standards ?? [])
    .filter((pin) => pin.version !== null && same(document, pin, named));
  const pairs = versions.filter((pin) => pin.commit !== null);
  return (
    versions.length === 0 ||
    pairs.some((a) => pairs.some((b) => a.version === b.version && a.commit !== b.commit))
  );
}

/** Returns a newest version as the pages name it: a release's version, or the start of a commit. */
function newestWord(newest: NonNullable<Standard["newest"]>): string {
  return newest.by === "release" ? newest.name : shortCommit(newest.name);
}

/** Returns `pin` as the pages draw it. */
export function pinChip(document: ComplianceDocument, pin: Pin): PinChip {
  const newest = newestOf(document, pin);
  const commit = pin.commit === null ? null : shortCommit(pin.commit);
  const word =
    (byCommit(document, pin) ? (commit ?? pin.version) : (pin.version ?? commit)) ?? "no version";
  const chip = (caption: string) => ({
    word,
    newest: newest !== null && pin.behind === 0,
    caption,
  });
  if (newest === null) return chip("newest unknown");
  if (pin.behind === null) return chip("age unknown");
  if (pin.behind > 0) return chip(`${pin.behind} behind`);
  // Two commits can hold the same rules, so a pin of an older commit can be
  // as new as the newest one.
  return chip(newest.by === "commit" && pin.commit !== newest.name ? "same rules" : "newest");
}

/** The standards that a repository among `indexes` pins, one entry for each name and source. */
function pinnedAt(document: ComplianceDocument, indexes: readonly number[]): Standard[] {
  const pins = indexes.flatMap((index) => document.repositories[index]?.standards ?? []);
  return document.standards.filter(
    (standard, at, all) =>
      all.findIndex((each) => same(document, each, standard)) === at &&
      pins.some((pin) => same(document, pin, standard)),
  );
}

/**
 * Returns one row for each standard that a repository among `indexes` pins,
 * in the document's order. Two sources of one name keep a row each, which
 * names its source.
 */
export function pinRows(document: ComplianceDocument, indexes: readonly number[]): PinRow[] {
  const pinned = pinnedAt(document, indexes);
  return pinned.map((standard): PinRow => {
    const newest = newestOf(document, standard);
    const cells = document.repositories.map((column) => ({
      repository: column.name,
      pins:
        column.standards
          ?.filter((pin) => same(document, pin, standard))
          .map((pin) => pinChip(document, pin)) ?? null,
    }));
    const alone = pinned.filter((each) => each.standard === standard.standard).length === 1;
    const source = alone ? "" : `${standard.source ?? "no source"} · `;
    return {
      key: `${standard.standard} ${standard.source ?? ""}`,
      name: standard.standard,
      before: newest?.by === "commit" ? `${source}no releases · ` : source,
      newest: `newest ${newest === null ? "unknown" : newestWord(newest)}`,
      after:
        newest === null ? "" : ` · counts ${newest.by === "commit" ? "rule changes" : "releases"}`,
      checker: byCommit(document, standard) ? "pinned commit" : "pinned version",
      cells,
    };
  });
}

/** Returns the sentence that names the standards pinned at `indexes` whose newest version is not known, or null for none. */
export function unknownPins(
  document: ComplianceDocument,
  indexes: readonly number[],
): string | null {
  const names = [
    ...new Set(
      pinnedAt(document, indexes)
        .filter((each) => newestOf(document, each) === null)
        .map((each) => each.standard),
    ),
  ];
  if (names.length === 0) return null;
  const count = `${names.length} pinned ${names.length === 1 ? "standard" : "standards"}`;
  return `The newest version of ${count} is not known: ${andList(names)}.`;
}

/** The words of the Standard pins line: its bold start and the rest. */
export interface PinSummary {
  readonly lead: string;
  readonly text: string;
}

/**
 * Returns what the Standard pins line says of the repositories at `indexes`,
 * or null when none of them pins a standard. It counts the repositories that
 * pin the newest version of one standard: the most used one that publishes
 * releases, or else the most used one whose newest version is known. The
 * second sentence counts the repositories whose every pin is the newest, and
 * is left out while a pin of unknown age could change that count.
 */
export function pinSummary(
  document: ComplianceDocument,
  indexes: readonly number[],
): PinSummary | null {
  const users = indexes.flatMap((index) => {
    const pins = document.repositories[index]?.standards ?? [];
    return pins.length === 0 ? [] : [pins.map((pin) => ({ pin, newest: newestOf(document, pin) }))];
  });
  if (users.length === 0) return null;
  // Each standard with a known newest version: a release first, then by use.
  const uses = new Map<string, { release: boolean; count: number }>();
  for (const pins of users) {
    for (const [name, release] of new Map(
      pins.flatMap(({ pin, newest }) =>
        newest === null ? [] : [[pin.standard, newest.by === "release"] as const],
      ),
    )) {
      uses.set(name, { release, count: (uses.get(name)?.count ?? 0) + 1 });
    }
  }
  const [first] = [...uses].sort(
    ([, a], [, b]) => Number(b.release) - Number(a.release) || b.count - a.count,
  );
  if (first === undefined) return { lead: "", text: unknownPins(document, indexes) ?? "" };
  const [lead, { release }] = first;
  const own = users
    .map((pins) => pins.filter(({ pin }) => pin.standard === lead))
    .filter((pins) => pins.length > 0);
  const current = own.filter((pins) => pins.every(({ pin }) => pin.behind === 0)).length;
  const who = `${own.length === 1 ? "repository that uses" : "repositories that use"} ${lead}`;
  const counted = `${who} ${current === 1 ? "pins" : "pin"} its newest ${release ? "release" : "rules"}.`;
  const all = users.filter((pins) => pins.every(({ pin }) => pin.behind === 0)).length;
  const undecided = users.some(
    (pins) =>
      pins.some(({ pin }) => pin.behind === null) &&
      pins.every(({ pin }) => pin.behind === null || pin.behind === 0),
  );
  let second = "";
  if (!undecided) {
    second =
      all === 0
        ? " None pins the newest of every standard it uses."
        : ` ${all} of ${users.length} ${users.length === 1 ? "repository" : "repositories"} ${
            all === 1
              ? "pins the newest of every standard it uses."
              : "pin the newest of every standard they use."
          }`;
  }
  return { lead: `${current} of ${own.length}`, text: `${counted}${second}` };
}

/** Returns the lines of the card that lists what `column` pins, none when its report does not say. */
export function pinLines(document: ComplianceDocument, column: RepositoryColumn): PinLine[] {
  return (column.standards ?? []).map((pin) => {
    const newest = newestOf(document, pin);
    const chip = pinChip(document, pin);
    return {
      key: [pin.standard, pin.source, pin.version, pin.commit].join(" "),
      standard: pin.standard,
      pinned: chip.word,
      newest: newest === null ? "unknown" : newestWord(newest),
      age: { word: newest === null ? "unknown" : chip.caption, newest: chip.newest },
    };
  });
}
