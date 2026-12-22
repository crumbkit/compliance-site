// The Compliance page's view model (artboards 46, 54 and 56): the headline,
// the tiles, the matrix of rules and checks by repository, the lists of
// failing and stale checks, the repositories without a current report and
// each repository's summary for a phone. The only state it reads besides the
// document is the page address's Show filter. A document with trial rows
// (artboards 60 and 62) also gets the trial note, the In trial tile, the In
// trial section of the matrix, the Trial list and the roll-up of the groups
// that hold a trial member; the counted figures leave the trial rows out.
import { counted } from "@crumbkit/ui/a11y";
import { defineAddress, oneOf } from "@crumbkit/ui/address";
import { failurePhrase, type StaleReason, staleAge, stalePhrase, staleReason } from "./cells.ts";
import type { Cell, ComplianceDocument, RepositoryColumn, Row, StateCounts } from "./document.ts";
import { FINDING_KINDS, findingMeaning, findingParts } from "./findings.ts";
import { type GreenTally, type GreenView, greenView } from "./green.ts";
import {
  type ColumnHead,
  columnHeads,
  type MatrixRow,
  matrixHeading,
  matrixRows,
} from "./matrix.ts";
import { NO_UPLOAD, namedRun, notRunSentence, noUpload, runName, superseded } from "./runs.ts";
import { type Snapshot, snapshotOf } from "./snapshot.ts";
import {
  hasTrial,
  olderReports,
  olderSentence,
  type TrialRollUp,
  trialFigures,
  trialHeading,
  trialHeadline,
  trialNote,
  trialRollUp,
} from "./trial.ts";
import {
  ageWord,
  andList,
  daysWord,
  declares,
  type Phrase,
  phraseText,
  properWords,
  shortName,
} from "./words.ts";

/** The Compliance page's address: `?show=not_current` keeps only rows with a cell that is not current. */
export const complianceAddress = defineAddress({
  show: oneOf(["every", "not_current"], "every"),
});

/** The values the Compliance page's address holds. */
export type ComplianceAddress = ReturnType<typeof complianceAddress.parse>;

/** The words of the Show filter's two chips. */
export const SHOW_WORDS: Readonly<Record<ComplianceAddress["show"], string>> = {
  every: "Every state",
  not_current: "Not current",
};

/** One tile above the matrix. */
export interface Tile {
  readonly key:
    | "failing"
    | "stale"
    | "not_reported"
    | "current"
    | "no_report"
    | "written"
    | "declared"
    | "trial";
  readonly label: string;
  readonly count: number;
  /** The state's word that the tile's chip shows. */
  readonly word: string;
  /** The list the tile links to, or null for one with no list. */
  readonly target: "failing" | "stale" | "missing" | "trial" | null;
  /** In place of a chip, such as the In trial tile's "11 failing · 2 stale". */
  readonly caption?: string;
  /** In place of the count, such as the Opted out · n/a tile's "2 · 46". */
  readonly figure?: string;
}

/** One state of the matrix's legend, which a page of trew's reports draws under the matrix (the opted-out mockup). */
export interface StateKey {
  /** The state's word, as its chip, its n/a mark or its dash shows it. */
  readonly word: string;
  readonly meaning: string;
}

/** A group of the key under the matrix: what its states mean for green (the own-colour mockup). */
export interface StateKeyGroup {
  readonly heading: string;
  readonly keys: readonly StateKey[];
}

/** The trial rows: the In trial section of the matrix and the Trial list. */
export interface TrialView {
  /** The section's heading, which names the reports older than the trial rules. */
  readonly heading: string;
  /** The measured and zero rules in trial. */
  readonly rows: readonly MatrixRow[];
  /** The written rules in trial, which the section shows only once the reader opens them. */
  readonly written: {
    readonly rows: readonly MatrixRow[];
    /** Such as "Show 5 written trial rules". */
    readonly toggle: string;
    /** Their short names, such as "docs-architecture, docs-lifecycle". */
    readonly names: string;
  };
  /** The Trial list's heading, such as "Trial · 11 failing, 2 stale". */
  readonly listHeading: string;
  readonly listCaption: string;
  /** The failing trial checks, then the stale ones. */
  readonly items: readonly CheckItem[];
  /** The sentence that names the reports older than the trial rules, or null. */
  readonly older: string | null;
}

/** One section of the matrix, with its heading. */
export interface MatrixSection {
  readonly key: "measured" | "zero" | "suite";
  readonly heading: string;
  readonly rows: readonly MatrixRow[];
}

/** One item of the Failing or Stale list. */
export interface CheckItem {
  readonly key: string;
  /** The repositories it holds for, which share one sentence. */
  readonly repositories: readonly string[];
  /** The rule's or suite's name, or for a stale report the number of its rules. */
  readonly name: string;
  readonly detail: string;
  /** The detail with its paths, commits and measures marked for the mono face. */
  readonly phrase: Phrase;
  /** The run that reported it, such as "Run #301", or null when the report came from no CI run. */
  readonly run: string | null;
  /** The rule's or suite's path the item opens on its repository's page, or null. */
  readonly rule: string | null;
}

/** One repository without a current report. */
export interface MissingItem {
  readonly key: string;
  readonly repository: string;
  /** "no report", "invalid report" or "report 9 d old". */
  readonly word: string;
  readonly detail: string;
  readonly run: string | null;
  /** The run's page on GitHub, or null. */
  readonly url: string | null;
}

/** One repository's line in the phone's list. */
export interface RepositorySummary {
  readonly name: string;
  /** Such as "1 failing · report 3 h", "all current · report 1 d" or "no report". */
  readonly summary: string;
  /** The word of its worst state. */
  readonly word: string;
  readonly spoken: string;
}

/** Everything the Compliance page shows. */
export interface ComplianceView {
  readonly title: string;
  readonly headline: string;
  readonly snapshot: Snapshot;
  readonly show: ComplianceAddress["show"];
  readonly tiles: readonly Tile[];
  readonly columns: readonly ColumnHead[];
  /** Such as "Rules and checks by repository · 3 repositories", over every column. */
  readonly matrixHeading: string;
  readonly sections: readonly MatrixSection[];
  /** The written rules, which the matrix shows only once the reader opens them. */
  readonly written: {
    readonly heading: string;
    readonly rows: readonly MatrixRow[];
    /** The words of the button that opens them, such as "Show 15 written rules". */
    readonly toggle: string;
    readonly note: string;
  };
  readonly staleNote: string;
  /** Under the headline when rows are in trial, such as "11 trial checks fail and 2 are stale. …"; null otherwise. */
  readonly trialNote: string | null;
  /** The link from the trial note to the Trial list. */
  readonly trialLink: string;
  /** The trial rows, or null when no row is in trial. */
  readonly trial: TrialView | null;
  /** The roll-up of the groups that hold a trial member, or null when none does. */
  readonly rollUp: TrialRollUp | null;
  readonly failing: {
    readonly count: number;
    readonly items: readonly CheckItem[];
    /** What the list says when it is empty and rows are in trial, such as "No counted check fails."; null otherwise. */
    readonly empty: string | null;
  };
  readonly stale: { readonly count: number; readonly items: readonly CheckItem[] };
  readonly missing: { readonly count: number; readonly items: readonly MissingItem[] };
  readonly repositories: readonly RepositorySummary[];
  /** The key of every state in its groups, for a page with a report of trew's; null otherwise. */
  readonly legend: readonly StateKeyGroup[] | null;
  /** The bar and the sentence under the headline, for a page with a report of trew's; null otherwise. */
  readonly green: GreenView | null;
  /** Over the matrix: how many rules no report measures, binds or declares, which each repository's page lists; null when there are none. */
  readonly unreported: string | null;
}

/** The key of every state under the matrix of a page with trew's reports, grouped by what each means for green (the own-colour mockup). */
const STATE_KEYS: readonly StateKeyGroup[] = [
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
        meaning: "The rule does not apply to this repository, with a reason. Hover for the reason.",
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
];

/** Returns how many rules some report names as not reported and no row draws, each counted once. */
export function unreportedCount(document: ComplianceDocument): number {
  return new Set(document.repositories.flatMap((column) => column.not_reported)).size;
}

/** Returns the sentence over the matrix that counts the rules no report measures, binds or declares, or null when there are none. */
function unreportedSentence(document: ComplianceDocument): string | null {
  const count = unreportedCount(document);
  if (count === 0) return null;
  const are = count === 1 ? "rule of adopted standards is" : "rules of adopted standards are";
  return `${count} more ${are} named in no report; each repository's page lists its own.`;
}

const HEADINGS: Readonly<Record<MatrixSection["key"], string>> = {
  measured: "Rules measured in each repository's report",
  zero: "Zero rules, read from a suite's newest run",
  suite: "Suites, from each newest clean full run",
};

/** One entry of the key under the matrix: a caption as the matrix draws it, and what it means. */
export interface KeyEntry {
  readonly caption: string;
  readonly meaning: string;
}

/**
 * Returns the key under the matrix (artboard 72): one entry for each kind of
 * failing v3 caption the matrix draws, counted rows and trial rows alike, in
 * the artboard's order, each labelled as the first cell of its kind draws it.
 */
export function captionKey(view: ComplianceView): KeyEntry[] {
  const rows = [...view.sections.flatMap((section) => section.rows), ...(view.trial?.rows ?? [])];
  const first = new Map<string, { caption: string; rule: Row | undefined }>();
  for (const row of rows) {
    for (const [index, cell] of row.cells.entries()) {
      for (const part of cell.findings) {
        if (first.has(part.kind)) continue;
        // A joined row's meaning comes from the member whose caption it is.
        const rule =
          row.joined === null
            ? row.rows[0]
            : (row.rows.find((member) => {
                const own = member.cells[index];
                return (
                  own !== undefined &&
                  findingParts(member, own).some((each) => each.kind === part.kind)
                );
              }) ?? row.rows[0]);
        first.set(part.kind, { caption: part.caption, rule });
      }
    }
  }
  return FINDING_KINDS.flatMap((kind) => {
    const seen = first.get(kind);
    if (seen === undefined) return [];
    return [{ caption: seen.caption, meaning: findingMeaning(kind, seen.rule) }];
  });
}

/** Returns the run that made a column's report, such as "Run #301", or null. */
export function runLabel(column: RepositoryColumn | undefined): string | null {
  const run = column === undefined ? null : namedRun(column);
  return run === null ? null : `Run #${run.number}`;
}

/** Returns the page on GitHub of the run a column names, or null. */
function runUrl(column: RepositoryColumn): string | null {
  return namedRun(column)?.url ?? null;
}

/** Whether a row holds a cell that is not current, so the Not current filter keeps it. */
function notCurrent(row: MatrixRow): boolean {
  return row.cells.some(
    (cell) =>
      cell.state === "failing" ||
      cell.state === "stale" ||
      cell.state === "not_reported" ||
      cell.state === "not_readable",
  );
}

/** The cells of `document` that `columns` show, counted by state: the counted rows' and the trial rows'. */
export function shownCounts(
  document: ComplianceDocument,
  columns: readonly number[],
): { readonly counted: StateCounts; readonly trial: StateCounts; readonly failingIn: number } {
  const zero = (): StateCounts => ({
    failing: 0,
    stale: 0,
    not_reported: 0,
    not_readable: 0,
    current: 0,
    written: 0,
    opted_out: 0,
    not_applicable: 0,
    absent: 0,
  });
  const counted = zero();
  const trial = zero();
  const failingColumns = new Set<number>();
  for (const row of document.rows) {
    for (const index of columns) {
      const cell = row.cells[index];
      if (cell === undefined) continue;
      if (row.trial === true) {
        trial[cell.state] += 1;
        continue;
      }
      counted[cell.state] += 1;
      if (cell.state === "failing") failingColumns.add(index);
    }
  }
  return { counted, trial, failingIn: failingColumns.size };
}

/**
 * Returns the checks of the repositories at `columns` by what they mean for
 * green, as the headline counts them: a repository with no report, or an
 * invalid one, counts once as a repository, and its cells not at all.
 */
function greenTally(document: ComplianceDocument, columns: readonly number[]): GreenTally {
  const read = columns.filter((index) => {
    const report = document.repositories[index]?.report;
    return report === "current" || report === "stale";
  });
  const counts = shownCounts(document, read).counted;
  return {
    current: counts.current,
    opted_out: counts.opted_out,
    not_applicable: counts.not_applicable,
    stale: counts.stale,
    not_reported: counts.not_reported,
    failing: counts.failing,
    not_readable: counts.not_readable,
    no_report: columns.length - read.length,
  };
}

/**
 * Returns the page's headline over the repositories at `columns`, such as "6
 * checks fail in 5 repositories, 5 are stale, and 1 repository sent no
 * report" (artboard 54), or on a grouped page "10 checks fail in 7
 * repositories, and 3 more are stale" (artboard 66). The checks that are
 * not readable come after the stale ones, as in "2 are stale, and 1 is not
 * readable".
 */
function headline(document: ComplianceDocument, columns: readonly number[]): string {
  if (columns.length === 0) return "No repository is shown";
  const { counted: counts, failingIn } = shownCounts(document, columns);
  const failing = counts.failing;
  const stale = counts.stale;
  // Only a report that was read adds its unreadable checks; a repository
  // with no report, or an invalid one, is counted once, as a repository.
  const read = columns.filter((index) => {
    const report = document.repositories[index]?.report;
    return report === "current" || report === "stale";
  });
  const unreadable = shownCounts(document, read).counted.not_readable;
  if (failing === 0 && hasTrial(document)) {
    return trialHeadline(document, columns, stale, unreadable);
  }
  const noReport = columns.filter((index) => {
    const report = document.repositories[index]?.report;
    return report === "no_report" || report === "invalid_report";
  }).length;
  const where = counted(failingIn, "repository", "repositories");
  const parts: string[] = [];
  if (failing > 0) {
    parts.push(`${counted(failing, "check")} ${failing === 1 ? "fails" : "fail"} in ${where}`);
  }
  // A grouped page counts its stale checks after its failing ones (artboards 66 and 69).
  const grouped = failing > 0 && (document.joined ?? []).length > 0;
  if (grouped)
    parts.push(stale === 0 ? "none is stale" : `${stale} more ${stale === 1 ? "is" : "are"} stale`);
  else if (stale > 0) parts.push(`${stale} ${stale === 1 ? "is" : "are"} stale`);
  // trew's not reported rules count like stale, after the stale checks.
  const unreported = counts.not_reported;
  if (unreported > 0) {
    parts.push(`${counted(unreported, "rule")} ${unreported === 1 ? "is" : "are"} not reported`);
  }
  if (unreadable > 0) {
    const count = parts.length === 0 ? counted(unreadable, "check") : String(unreadable);
    parts.push(`${count} ${unreadable === 1 ? "is" : "are"} not readable`);
  }
  if (noReport > 0) {
    parts.push(`${counted(noReport, "repository", "repositories")} sent no report`);
  }
  const last = parts.at(-1);
  if (last === undefined) {
    // An opted-out or n/a check counts as green but is not current.
    return counts.opted_out + counts.not_applicable > 0
      ? "Nothing fails or is stale"
      : "Every check is current";
  }
  const said = parts.length === 1 ? last : `${parts.slice(0, -1).join(", ")}, and ${last}`;
  return `${said.charAt(0).toUpperCase()}${said.slice(1)}`;
}

/**
 * Returns what groups a failing cell with others of its row in one Failing
 * item: a zero rule's cells that read one suite run share an item, as
 * artboard 54's v1 webhook signer item does, and any other cells share one
 * when they share a sentence. The build copies a run's measures into each
 * repository that reads it, so the item says the first cell's measures.
 */
function failingGroup(cell: Cell, said: Phrase): string {
  const run = cell.result === "not_zero" ? (cell.facts?.zero?.run ?? null) : null;
  return run === null ? `sentence ${phraseText(said)}` : `run ${run}`;
}

/**
 * Returns the Failing list: one item per row and group, measured rules
 * first, then zero rules, then suites. The measured rules' items list the
 * newest report first, as artboard 54 lists data-pipeline's 6 h report before
 * web-portal's 1 d one, and keep the matrix's order between equal ages.
 */
function failingItems(document: ComplianceDocument, rows: readonly MatrixRow[]): CheckItem[] {
  const ranked: { item: CheckItem; section: number; age: number }[] = [];
  const sections = ["measured", "zero", "suite"];
  for (const row of rows) {
    const groups = new Map<
      string,
      { repositories: string[]; said: Phrase; rule: string; run: string | null }
    >();
    document.repositories.forEach((column, index) => {
      const source = sourceRow(row, column);
      const cell = source?.cells[index];
      if (source === undefined || cell === undefined) return;
      // The rule's name beside the sentence says a pin's minimum (artboard 54).
      const said = failurePhrase(source, cell, false);
      if (said === null) return;
      const key = failingGroup(cell, said);
      const entry = groups.get(key);
      if (entry === undefined) {
        groups.set(key, {
          repositories: [column.name],
          said,
          rule: source.id,
          run: runLabel(column),
        });
      } else {
        entry.repositories.push(column.name);
      }
    });
    for (const entry of groups.values()) {
      const first = document.repositories.find((column) => column.name === entry.repositories[0]);
      const section = sections.indexOf(row.section);
      ranked.push({
        section: section === -1 ? sections.length : section,
        age: row.section === "measured" ? (first?.age_s ?? Number.POSITIVE_INFINITY) : 0,
        item: {
          key: `${row.key} ${entry.repositories.join(",")}`,
          repositories: entry.repositories,
          name: row.name,
          detail: phraseText(entry.said),
          phrase: entry.said,
          run: entry.run,
          rule: entry.rule,
        },
      });
    }
  }
  return ranked.sort((a, b) => a.section - b.section || a.age - b.age).map((entry) => entry.item);
}

/** Returns the document row a matrix row's cell in `column` comes from. */
function sourceRow(row: MatrixRow, column: RepositoryColumn): Row | undefined {
  if (row.rows.length === 1) return row.rows[0];
  const own = row.rows.find((each) => each.id === row.id.replace("<repo>", shortOf(column.name)));
  return own ?? row.rows[0];
}

/** Returns a repository's short name, as a suite's path names it. */
function shortOf(name: string): string {
  return name.split("/").at(-1) ?? name;
}

/**
 * Returns the short names a stale report's item gives its rules, such as
 * "file size" for /rules/rust/file-size. Two rules that share a last segment
 * are named by their whole path after /rules/ instead, such as "Rust file size"
 * and "Python file size", so the item never names one rule twice. A word that
 * names a language or a tool takes its capitals, as artboard 54's "Python".
 */
function staleNames(rules: readonly Row[]): string[] {
  const words = (path: string) => path.replace(/^\/rules\//, "").replaceAll(/[-/]/g, " ");
  const shorts = rules.map((rule) => shortName(rule.id));
  return rules.map((rule, at) => {
    const short = shorts[at] ?? rule.id;
    return properWords(
      shorts.filter((each) => each === short).length > 1
        ? words(rule.id)
        : short.replaceAll("-", " "),
    );
  });
}

/**
 * Returns what a stale report's item calls its rules: "measured rule" when
 * every one is measured, "written rule" when every one is written, and
 * "rule" when it holds both kinds.
 */
function ruleKind(rules: readonly Row[]): string {
  const written = rules.filter((rule) => rule.section === "written").length;
  if (written === 0) return "measured rule";
  return written === rules.length ? "written rule" : "rule";
}

/**
 * Returns the ids that a written rules' item names, such as "BASE-24", as a
 * reader finds them in their standard. Two rules that share an id are named
 * with their folder, such as "rust-standards BASE-24".
 */
function writtenNames(rules: readonly Row[]): string[] {
  const shorts = rules.map((rule) => shortName(rule.id));
  return rules.map((rule, at) => {
    const short = shorts[at] ?? rule.id;
    return shorts.filter((each) => each === short).length > 1
      ? rule.id.replace(/^\/rules\//, "").replaceAll("/", " ")
      : short;
  });
}

/** Why one repository's rules are stale together: a reason its report records for written rules, or the report's own age. */
type SharedReason = StaleReason | "report";

/** The reasons, in the order a repository's items of one age take. */
const SHARED_REASONS: readonly SharedReason[] = ["no_run", "report", "stale"];

/** Returns the sentence of `rules`, which are stale in `column` for `reason`. */
function sharedDetail(
  column: RepositoryColumn,
  reason: SharedReason,
  rules: readonly Row[],
): string {
  const one = rules.length === 1;
  switch (reason) {
    case "no_run":
      return `No CI result or review is recorded for ${andList(writtenNames(rules))}.`;
    case "stale":
      return `The recorded ${one ? "review" : "reviews"} of ${andList(writtenNames(rules))} ${one ? "is" : "are"} out of date.`;
    case "report": {
      const days = column.age_s === null ? "old" : `${daysWord(column.age_s)} old`;
      return `Its report is ${days}, so the ${andList(staleNames(rules))} ${one ? "rule is" : "rules are"} stale.`;
    }
  }
}

/**
 * Returns the Stale list, oldest first, with one item for each suite and
 * zero rule, and one for each repository and reason that its other rules
 * share. A rule with no result and a suite with no run sort as the oldest.
 */
function staleItems(document: ComplianceDocument, rows: readonly MatrixRow[]): CheckItem[] {
  const items: { item: CheckItem; age: number }[] = [];
  const shared = document.repositories.map(
    (): Record<SharedReason, Row[]> => ({ no_run: [], report: [], stale: [] }),
  );
  for (const row of rows) {
    document.repositories.forEach((column, index) => {
      const source = sourceRow(row, column);
      const cell = source?.cells[index];
      if (source === undefined || cell === undefined || cell.state !== "stale") return;
      const said = stalePhrase(source, cell);
      if (said === null) {
        shared[index]?.[staleReason(source, cell) ?? "report"].push(source);
        return;
      }
      items.push({
        age: staleAge(source, cell, column),
        item: {
          key: `${row.key} ${column.name}`,
          repositories: [column.name],
          name: row.name,
          detail: phraseText(said),
          phrase: said,
          run: runLabel(column),
          rule: source.id,
        },
      });
    });
  }
  document.repositories.forEach((column, index) => {
    for (const reason of SHARED_REASONS) {
      const rules = shared[index]?.[reason] ?? [];
      if (rules.length === 0) continue;
      const detail = sharedDetail(column, reason, rules);
      items.push({
        age: (reason === "no_run" ? null : column.age_s) ?? Number.POSITIVE_INFINITY,
        item: {
          key: `${reason} ${column.name}`,
          repositories: [column.name],
          name: counted(rules.length, ruleKind(rules)),
          detail,
          phrase: [detail],
          run: runLabel(column),
          rule: null,
        },
      });
    }
  });
  // Two ages that are both infinite differ by NaN, which the sort reads as
  // equal, so they keep their order.
  return items.sort((a, b) => b.age - a.age).map((entry) => entry.item);
}

/** The order of the repositories without a current report: those with none first, as artboard 54 lists them. */
const MISSING_ORDER: readonly RepositoryColumn["report"][] = [
  "no_report",
  "invalid_report",
  "stale",
];

/** Returns the repositories whose report is missing, invalid or stale, in that order and otherwise in the document's. */
function missingItems(document: ComplianceDocument): MissingItem[] {
  return MISSING_ORDER.flatMap((report) =>
    document.repositories.flatMap((column, index) =>
      column.report === report ? missingItem(document, column, index) : [],
    ),
  );
}

/** Returns why a repository with no report has none, such as "Main run #2310 finished without uploading a controls report, so its 14 rules have no state.". */
function noReportDetail(
  document: ComplianceDocument,
  column: RepositoryColumn,
  index: number,
): string {
  const run = namedRun(column);
  if (run === null || !noUpload(column)) {
    return "No report was found for it, so its rules and suites have no state.";
  }
  const without = `${runName(run)} ${NO_UPLOAD}`;
  if (!superseded(column)) return `${without}, so its rules and suites have no state.`;
  const rules = document.rows.filter(
    (row) => row.source !== null && (row.cells[index]?.state ?? "absent") !== "absent",
  ).length;
  return `${without}, so its ${counted(rules, "rule")} ${rules === 1 ? "has" : "have"} no state.`;
}

/** Returns the item of a repository whose report is stale, missing or invalid, in a list of at most one. */
function missingItem(
  document: ComplianceDocument,
  column: RepositoryColumn,
  index: number,
): MissingItem[] {
  switch (column.report) {
    case "current":
      return [];
    case "stale": {
      const age = column.age_s ?? 0;
      return [
        {
          key: column.name,
          repository: column.name,
          word: `report ${ageWord(age)} old`,
          detail:
            notRunSentence(column) ??
            `Its newest report was made ${daysWord(age)} before the snapshot.`,
          run: runLabel(column),
          url: runUrl(column),
        },
      ];
    }
    case "no_report":
      return [
        {
          key: column.name,
          repository: column.name,
          word: "no report",
          detail: noReportDetail(document, column, index),
          run: noUpload(column) ? runLabel(column) : null,
          url: noUpload(column) ? runUrl(column) : null,
        },
      ];
    case "invalid_report": {
      const at = column.field === null ? "" : `, at ${column.field}`;
      const why = column.message === null ? "" : `: ${column.message}`;
      return [
        {
          key: column.name,
          repository: column.name,
          word: "invalid report",
          detail: `Its report is not one this build reads${at}${why}.`,
          run: null,
          url: null,
        },
      ];
    }
  }
}

/** Returns each repository's summary for a phone. */
function summaries(
  document: ComplianceDocument,
  heads: readonly ColumnHead[],
): RepositorySummary[] {
  return document.repositories.map((column, index) => {
    const { failing, stale, not_reported: unreported } = column.counts;
    const head = heads[index];
    let summary: string;
    let word: string;
    if (column.report === "no_report" || column.report === "invalid_report") {
      word = head?.caption ?? "no report";
      const run = namedRun(column);
      summary = run !== null && noUpload(column) ? `${word} · run #${run.number} sent none` : word;
    } else {
      const parts = [
        ...(failing > 0 ? [`${failing} failing`] : []),
        ...(stale > 0 ? [`${stale} stale`] : []),
        // trew's not reported rules are named after the stale ones, and
        // leave the repository's word as it is.
        ...(unreported > 0 ? [`${unreported} not reported`] : []),
      ];
      summary = `${parts.length === 0 ? "all current" : parts.join(", ")} · ${head?.caption ?? ""}`;
      if (failing > 0) word = "failing";
      else if (stale > 0 || column.report === "stale") word = "stale";
      else word = "current";
    }
    return { name: column.name, summary, word, spoken: `${column.name}: ${word}, ${summary}` };
  });
}

/**
 * Returns the Compliance page of `document` with the filter `address` holds,
 * counting the repositories at `columns`, every one by default. The matrix
 * draws each joined row in place of its members, and the lists name each
 * rule.
 */
export function complianceView(
  document: ComplianceDocument,
  address: ComplianceAddress,
  columns: readonly number[] = document.repositories.map((_, index) => index),
): ComplianceView {
  const every = matrixRows(document);
  const all = every.filter((row) => !row.trial);
  const trialAll = every.filter((row) => row.trial);
  const each = matrixRows(document, { joined: false });
  const eachRule = each.filter((row) => !row.trial);
  const eachTrial = each.filter((row) => row.trial);
  const shown = shownCounts(document, columns);
  const counts = shown.counted;
  const keep = (rows: readonly MatrixRow[]) =>
    address.show === "not_current" ? rows.filter(notCurrent) : [...rows];
  const kept = keep(all);
  const sections = (["measured", "zero", "suite"] as const)
    .map((key) => ({
      key,
      heading: HEADINGS[key],
      rows: kept.filter((row) => row.section === key),
    }))
    .filter((section) => section.rows.length > 0);
  const written = kept.filter((row) => row.section === "written");
  const heads = columnHeads(document);
  const missing = missingItems(document);
  const days = counted(document.stale_after_days, "day");
  const trialCounts = document.trial_counts === undefined ? null : shown.trial;
  const trialShown = keep(trialAll);
  const trialWritten = trialShown.filter((row) => row.section === "written");
  const older = olderReports(document);
  const trial: TrialView | null =
    trialCounts === null || trialAll.length === 0
      ? null
      : {
          heading: trialHeading(older),
          rows: trialShown.filter((row) => row.section !== "written"),
          written: {
            rows: trialWritten,
            toggle: `Show ${counted(trialWritten.length, "written trial rule")}`,
            names: trialWritten.map((row) => shortName(row.id)).join(", "),
          },
          listHeading: `Trial · ${trialFigures(trialCounts, ", ")}`,
          listCaption: "Warns only",
          items: [...failingItems(document, eachTrial), ...staleItems(document, eachTrial)],
          older: olderSentence(older),
        };
  // Under `written = "per-group"`, artboards 66 to 71 give the fourth tile
  // to the written rules' cells in the shown repositories; a repository with
  // no report keeps its caption under the matrix and its list item.
  const perGroup = (document.joined ?? []).some((each) => each.by === "written");
  const fourth: Tile = perGroup
    ? {
        key: "written",
        label: "Written rules, no checker",
        count: document.rows
          .filter(
            (row) => row.source === "imposed" && row.trial !== true && row.section === "written",
          )
          .reduce(
            (sum, row) =>
              sum + columns.filter((index) => row.cells[index]?.state === "written").length,
            0,
          ),
        word: "written",
        target: null,
        caption: "",
      }
    : {
        key: "no_report",
        label: "No report",
        count: columns.filter((index) => {
          const report = document.repositories[index]?.report;
          return report === "no_report" || report === "invalid_report";
        }).length,
        word: "no report",
        target: "missing",
      };
  const trialTile: Tile[] =
    trial === null || trialCounts === null
      ? []
      : [
          {
            key: "trial",
            label: "In trial, not counted",
            count: trialCounts.failing + trialCounts.stale,
            word: "trial",
            target: "trial",
            caption: trialFigures(trialCounts, " · "),
          },
        ];
  // A page with a report of trew's draws the mockups' tiles: not reported
  // after stale, and opted out and n/a in one tile that counts as green.
  const declaring = document.repositories.some(declares);
  const failingTile: Tile = {
    key: "failing",
    label: "Failing",
    count: counts.failing,
    word: "failing",
    target: "failing",
  };
  const staleTile: Tile = {
    key: "stale",
    label: "Stale",
    count: counts.stale,
    word: "stale",
    target: "stale",
  };
  const currentTile: Tile = {
    key: "current",
    label: "Current",
    count: counts.current,
    word: "current",
    target: null,
  };
  const tiles: Tile[] = declaring
    ? [
        failingTile,
        staleTile,
        {
          key: "not_reported",
          label: "Not reported",
          count: counts.not_reported,
          word: "not reported",
          target: null,
        },
        currentTile,
        {
          key: "declared",
          label: "Opted out · n/a",
          count: counts.opted_out + counts.not_applicable,
          word: "",
          target: null,
          caption: "Counts as green",
          figure: `${counts.opted_out} · ${counts.not_applicable}`,
        },
        ...trialTile,
      ]
    : [failingTile, staleTile, currentTile, fourth, ...trialTile];
  return {
    title: document.title,
    headline: headline(document, columns),
    snapshot: snapshotOf(document),
    show: address.show,
    tiles,
    columns: heads,
    matrixHeading: matrixHeading(document.repositories.length),
    sections,
    written: {
      heading: "Written rules, judged by a review or a CI job",
      rows: written,
      toggle: `Show ${counted(written.length, "written rule")}`,
      note: "These rules have no checker, so no cell gets a state of its own.",
    },
    staleNote: `Stale means a repository's newest report, or a suite's newest clean full run, is older than ${days}, or a written rule has no recorded result or an out-of-date review. The window is written in the snapshot's document.`,
    trialNote: trial === null || trialCounts === null ? null : trialNote(trialCounts),
    trialLink: "See the trial list",
    trial,
    rollUp: trial === null ? null : trialRollUp(document),
    failing: {
      count: counts.failing,
      items: failingItems(document, eachRule),
      empty: trial !== null && counts.failing === 0 ? "No counted check fails." : null,
    },
    stale: { count: counts.stale, items: staleItems(document, eachRule) },
    missing: { count: missing.length, items: missing },
    repositories: summaries(document, heads),
    legend: declaring ? STATE_KEYS : null,
    green: declaring ? greenView(greenTally(document, columns), "page") : null,
    unreported: unreportedSentence(document),
  };
}
