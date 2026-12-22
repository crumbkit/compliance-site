// One repository's compliance page (artboards 47, 55 and 56): its measured
// rules, zero rules, suites and written rules, the rule the page address
// selects with its detail, the phone's single list and the legend of states.
import { counted } from "@crumbkit/ui/a11y";
import { defineAddress, id } from "@crumbkit/ui/address";
import { declaredSource, measuredPhrase, measuredText, STALE_WORDS, staleReason } from "./cells.ts";
import { runLabel } from "./compliance.ts";
import {
  CELL_STATES_WORST_FIRST,
  type Cell,
  type CellState,
  type ComplianceDocument,
  type RepositoryColumn,
  type Row,
} from "./document.ts";
import { type GreenView, greenView } from "./green.ts";
import { suiteName } from "./matrix.ts";
import { type Recheck, recheck } from "./recheck.ts";
import { commitsSinceWords, namedRun, noUploadSentence } from "./runs.ts";
import { type Snapshot, snapshotOf } from "./snapshot.ts";
import { inTrial } from "./trial.ts";
import {
  ageWord,
  cellWord,
  checkerField,
  checkerNumber,
  checkerWord,
  checkKind,
  concernTitle,
  declares,
  link,
  mono,
  numberWord,
  type Phrase,
  phrase,
  phraseText,
  rowName,
  shortCommit,
  shortName,
  spokenState,
} from "./words.ts";

/** A repository's page address: `?rule=<path>` selects the rule whose detail the page shows. */
export const repositoryAddress = defineAddress({ rule: id() });

/** The values a repository's page address holds. */
export type RepositoryAddress = ReturnType<typeof repositoryAddress.parse>;

/** One line of a table on the page. */
interface Line {
  /** Unique on the page: the row's path and source. */
  readonly key: string;
  readonly id: string;
  readonly name: string;
  readonly state: CellState;
  readonly word: string;
  readonly spoken: string;
  /** Whether the row is a rule in trial, which the page tags and the headline does not count. */
  readonly trial: boolean;
}

/** A measured rule's line: its checker and what it measured. */
export interface RuleLine extends Line {
  readonly checker: string;
  readonly measured: string;
  /** What it measured, with its paths marked for the mono face. */
  readonly measuredPhrase: Phrase;
}

/** A zero rule's line: the suite it reads and that suite's newest run. */
export interface ZeroLine extends Line {
  readonly suite: string;
  readonly measured: string;
  /** What it measured, with its measures marked for the mono face. */
  readonly measuredPhrase: Phrase;
}

/** A suite's line: its newest clean full run and what it found. */
export interface SuiteLine extends Line {
  readonly run: string;
  readonly commitsSince: number | null;
  readonly result: string;
}

/** A written rule's line: its words in full, and why it is stale. */
export interface WrittenLine extends Line {
  /** Its requirement as a sentence, or its name when it has no requirement. */
  readonly text: string;
  /** Under a rule named by its standard and id: its concern's title, such as "Secrets and safety"; null otherwise. */
  readonly concern: string | null;
  /** Its state's word, with the reason after a stale one's, such as "stale · no result". */
  readonly status: string;
}

/** One line of the phone's single list. */
export interface CheckLine extends Line {
  readonly caption: string;
}

/** The detail of the selected rule or suite. */
export interface Detail {
  readonly key: string;
  readonly id: string;
  /** The panel's heading, such as "Failing · A Rust file stays under 48 KB". */
  readonly label: string;
  readonly word: string;
  /** Each field's term and value, with the value's paths and commits marked for the mono face in `phrase`. */
  readonly fields: readonly {
    readonly term: string;
    readonly value: string;
    readonly phrase: Phrase;
  }[];
  readonly over: readonly { readonly file: string; readonly used: number }[];
  /** The heading of the column of what each file over the limit holds: the budget's unit, such as "Bytes". */
  readonly overHeader: string;
  readonly behind: readonly {
    readonly file: string;
    readonly line: number;
    readonly found: string;
  }[];
  /** The command that makes a new report, if there is one, and where to run it. */
  readonly recheck: Recheck;
}

/** What one state means, for the page's legend. */
export interface LegendEntry {
  readonly word: string;
  readonly meaning: string;
}

/** Everything a repository's page shows. */
export interface RepositoryView {
  readonly name: string;
  readonly headline: string;
  readonly subtitle: string;
  /** Beside the subtitle, such as "3 commits on main since that run"; null when the build was not told the count. */
  readonly commitsSince: string | null;
  readonly snapshot: Snapshot;
  readonly measured: { readonly count: number; readonly rows: readonly RuleLine[] };
  readonly zero: { readonly count: number; readonly rows: readonly ZeroLine[] };
  readonly suites: { readonly count: number; readonly rows: readonly SuiteLine[] };
  readonly written: {
    readonly count: number;
    readonly rows: readonly WrittenLine[];
    /** What judges them. */
    readonly caption: string;
  };
  readonly checks: readonly CheckLine[];
  readonly selected: Detail | null;
  readonly legend: readonly LegendEntry[];
  /** The bar and the sentence under the headline, for a read report of trew's; null otherwise. */
  readonly green: GreenView | null;
  readonly readFrom: string;
  /** The rules of the standards it adopts that its report neither measures nor declares and that no matrix row draws, uncounted; null when there are none. */
  readonly unreported: {
    readonly heading: string;
    readonly note: string;
    /** Each rule by its standard and id, such as "rust-standards BASE-5". */
    readonly rules: readonly string[];
  } | null;
}

/** Returns a rule's standard and id, such as "rust-standards BASE-5" for /rules/rust-standards/BASE-5. */
function standardAndId(id: string): string {
  return id.replace(/^\/rules\//, "").replaceAll("/", " ");
}

/** The rows that reach a repository, each with its cell there. */
interface Reached {
  readonly row: Row;
  readonly cell: Cell;
}

/** Returns the line fields every table shares. */
function line(
  document: ComplianceDocument,
  column: RepositoryColumn,
  { row, cell }: Reached,
): Line {
  const name =
    row.section === "suite" ? suiteTitle(row.id, column.name) : rowName(row, document.repositories);
  return {
    key: `${row.id} ${row.source ?? "suite"}`,
    id: row.id,
    name,
    state: cell.state,
    word: cellWord(cell.state, cell.code),
    spoken: `${name}: ${spokenState(cell.state, cell.code)}`,
    trial: inTrial(row),
  };
}

/** Returns a written rule's line. */
function writtenLine(
  document: ComplianceDocument,
  column: RepositoryColumn,
  reached: Reached,
): WrittenLine {
  const base = line(document, column, reached);
  const { row, cell } = reached;
  const reason = staleReason(row, cell);
  return {
    ...base,
    text: row.requirement === null ? base.name : `${base.name}.`,
    concern: concernTitle(document, row),
    status: reason === null ? base.word : `${base.word} · ${STALE_WORDS[reason]}`,
  };
}

/** Returns a repository's suite's name, such as "Rust standard suite" for /suites/api-rust-standard. */
export function suiteTitle(path: string, repository: string): string {
  const name = shortName(path);
  const prefix = `${shortName(repository)}-`;
  return suiteName(name.startsWith(prefix) ? name.slice(prefix.length) : name);
}

/** Returns what a suite's run found, such as "1 of 44 cases failed: PY-07". */
function suiteResult(row: Row, cell: Cell): string {
  const run = cell.run;
  if (run === null) return "no clean full run";
  const failed = run.failed.length;
  const cases = run.failed.map((each) => each.case).join(", ");
  const which = failed === 0 ? "" : `: ${cases}`;
  if (row.cases !== null) return `${failed} of ${counted(row.cases, "case")} failed${which}`;
  return failed === 0 ? "no case failed" : `${counted(failed, "case")} failed${which}`;
}

/** Returns a suite's run as the page names it, such as "11 d ago at 8e41d02". */
function runText(cell: Cell): string {
  const run = cell.run;
  if (run === null) return "no clean full run";
  const ago = cell.age_s === null ? "" : `${ageWord(cell.age_s)} ago`;
  const at = run.commit === null ? "" : ` at ${shortCommit(run.commit)}`;
  return `${ago}${at}`.trim();
}

/**
 * Returns the page's headline, such as "owner/app fails 1 rule, and 2 of its
 * checks are stale", with the checks that are not readable after the stale
 * ones: "owner/app fails nothing, 1 of its checks is stale, and 1 is not readable".
 */
function headline(column: RepositoryColumn, reached: readonly Reached[]): string {
  if (column.report === "no_report") {
    return `${column.name} sent no report`;
  }
  if (column.report === "invalid_report")
    return `${column.name} sent a report this build cannot read`;
  const count = (state: CellState) => reached.filter(({ cell }) => cell.state === state).length;
  const failing = reached.filter(({ cell }) => cell.state === "failing");
  const rules = failing.filter(({ row }) => row.section !== "suite").length;
  const suites = failing.length - rules;
  const fails = [
    ...(rules > 0 ? [counted(rules, "rule")] : []),
    ...(suites > 0 ? [counted(suites, "suite")] : []),
  ];
  const notes: string[] = [];
  for (const [state, words] of [
    ["stale", "stale"],
    ["not_reported", "not reported"],
    ["not_readable", "not readable"],
  ] as const) {
    const n = count(state);
    const of = notes.length === 0 ? " of its checks" : "";
    if (n > 0) notes.push(`${n}${of} ${n === 1 ? "is" : "are"} ${words}`);
  }
  if (fails.length === 0 && notes.length === 0) {
    // An opted-out or n/a check counts as green but does not pass.
    const declared = count("opted_out") + count("not_applicable");
    return declared > 0
      ? `${column.name} is green: nothing fails or is stale`
      : `${column.name} passes every check`;
  }
  const first = `${column.name} fails ${fails.length === 0 ? "nothing" : fails.join(" and ")}`;
  const last = notes.at(-1);
  return last === undefined ? first : `${[first, ...notes.slice(0, -1)].join(", ")}, and ${last}`;
}

/**
 * Returns a measured rule's checker as this page names it. A budget names
 * the limit the report judged the repository by, its cell's `facts.max`: a
 * shared rule's beside the shared limit when the two differ, and a
 * repository's own rule's alone.
 */
function checkerHere({ row, cell }: Reached): string {
  const kind = checkKind(row.checker);
  // Artboard 55 names a version rule's checker alone and a budget's with
  // its limit, beside a measure that names the pinned version.
  const long = checkerWord(row.checker, kind !== "version");
  const here = cell.facts?.max ?? null;
  const shared = checkerNumber(row.checker, "max");
  if (kind !== "budget" || here === null || here === shared) return long;
  const limit = `${checkerWord(row.checker, false)} · max ${numberWord(here)}`;
  return row.source === "repository" || shared === null
    ? limit
    : `${limit} here, shared limit ${numberWord(shared)}`;
}

/** Returns the line under the headline, such as "Report from run #301 at 7f20c4d, 6 h before the snapshot". */
function subtitle(column: RepositoryColumn): string {
  const unsent = noUploadSentence(column);
  if (column.generated === null) {
    return unsent ?? "No report was read for this repository.";
  }
  const named = namedRun(column);
  const branch = named?.branch === null || named?.branch === undefined ? "" : `${named.branch} `;
  const run = named === null ? "" : ` from ${branch}run #${named.number}`;
  const at = column.commit === null ? "" : ` at ${shortCommit(column.commit)}`;
  const age = column.age_s === null ? "" : `, ${ageWord(column.age_s)} before the snapshot`;
  return `Report${run}${at}${age}`;
}

/** Returns the selected rule's or suite's detail. */
function detail(document: ComplianceDocument, column: RepositoryColumn, reached: Reached): Detail {
  const { row, cell } = reached;
  const name = line(document, column, reached).name;
  const word = cellWord(cell.state, cell.code);
  // A rule that does not apply is "Not applicable" in words, where its chip says "n/a".
  const said = spokenState(cell.state, cell.code);
  const label = `${said.charAt(0).toUpperCase()}${said.slice(1)} · ${name}`;
  const fields: { term: string; value: string; phrase: Phrase }[] = [];
  const add = (term: string, value: Phrase | null) => {
    const text = value === null ? "" : phraseText(value);
    if (value !== null && text !== "") fields.push({ term, value: text, phrase: value });
  };
  const plain = (value: string | null) => (value === null ? null : [value]);
  const code = (value: string | null) => (value === null ? null : [mono(value)]);
  if (row.section === "suite") {
    add("Suite", [row.id]);
    add("Run", cell.run === null ? ["no clean full run"] : [mono(cell.run.id)]);
    add("Result", [suiteResult(row, cell)]);
  } else {
    add("Rule", [row.id]);
    add("Requirement", plain(row.requirement));
    add("Purpose", plain(row.purpose));
    add(
      "Applies to",
      phrase(...(row.paths ?? []).flatMap((glob, at) => [at === 0 ? "" : ", ", mono(glob)])),
    );
    add("Capture", code(checkerField(row.checker, "capture")));
  }
  if (cell.state === "opted_out" || cell.state === "not_applicable") {
    add("Reason", plain(cell.reason));
    add("Decision or issue", cell.link === null ? ["None linked."] : [link(cell.link)]);
    const table = cell.state === "opted_out" ? "[[opt_out]]" : "[[not_applicable]]";
    add(
      "Declared in",
      cell.declared_by === "profile"
        ? [declaredSource(cell)]
        : [mono(`standards.toml, ${table} ${row.id.replace(/^\/rules\//, "")}`)],
    );
    add(
      "Counts",
      cell.state === "opted_out"
        ? ["Counts as green. The Rules page lists every opt-out with its reason."]
        : ["Counts as green."],
    );
  }
  if (cell.state === "not_reported") add("Counts", ["Counts like stale."]);
  if (declares(column) && row.section !== "suite") {
    add("Report", plain(`${column.board_version ?? "trew"}, ${column.report_type ?? ""}`));
    add("Other columns", plain(otherColumns(document, row, column)));
  }
  const commit = column.commit === null ? null : shortCommit(column.commit);
  const run = column.source_run === null ? "" : `, in run #${column.source_run.run_number}`;
  add("Measured at", commit === null ? null : phrase(mono(commit), run));
  const unit = checkerField(row.checker, "unit");
  return {
    key: line(document, column, reached).key,
    id: row.id,
    label,
    word,
    fields,
    over: cell.facts?.over ?? [],
    overHeader: unit === null ? "Used" : `${unit.charAt(0).toUpperCase()}${unit.slice(1)}`,
    behind: cell.facts?.behind ?? [],
    recheck: recheck(column, "snapshot"),
  };
}

/**
 * Returns what a rule reads in the other columns, those of one word
 * together by short name, such as "api: n/a · ci: not reported", or null
 * when no other column holds the rule.
 */
function otherColumns(
  document: ComplianceDocument,
  row: Row,
  column: RepositoryColumn,
): string | null {
  const byWord = new Map<string, string[]>();
  document.repositories.forEach((other, index) => {
    const cell = row.cells[index];
    if (other.name === column.name || cell === undefined) return;
    const word = cellWord(cell.state, cell.code);
    byWord.set(word, [...(byWord.get(word) ?? []), shortName(other.name)]);
  });
  if (byWord.size === 0) return null;
  return [...byWord].map(([word, names]) => `${names.join(", ")}: ${word}`).join(" · ");
}

/** Returns `reached` with its worst states first and in the document's order otherwise, as artboard 55's measured table lists them. */
function worstFirst(reached: readonly Reached[]): Reached[] {
  const rank = (each: Reached) => CELL_STATES_WORST_FIRST.indexOf(each.cell.state);
  return [...reached].sort((a, b) => rank(a) - rank(b));
}

/** Returns the legend of the states the snapshot pages show, with the document's window. */
function legend(document: ComplianceDocument, column: RepositoryColumn): LegendEntry[] {
  const days = counted(document.stale_after_days, "day");
  const branch = (column.newest_run ?? column.report_run)?.branch ?? null;
  return [
    {
      word: "current",
      meaning: `The rule is met in the newest report, or the suite's newest clean run passed within ${days}.`,
    },
    {
      word: "stale",
      meaning: `The newest report or clean run is older than ${days}, no clean run exists, or a written rule has no recorded result or an out-of-date review.`,
    },
    {
      word: "failing",
      meaning:
        "A budget is over, a pin is behind, a pattern matched, a doc is over its level, too deep or unlinked, an exists or contains rule found no file, a contains rule's files lack an expression, a measure is not 0, or the newest run failed a case.",
    },
    {
      word: "no report",
      meaning:
        branch === null
          ? "No report was found for the repository, so its rules have no state."
          : `The repository's newest ${branch} run uploaded no report, so its rules have no state.`,
    },
    ...(declares(column) ? DECLARED_LEGEND : []),
  ];
}

/** The legend of the three states that only trew's report gives, as the opted-out mockup words them. */
const DECLARED_LEGEND: readonly LegendEntry[] = [
  {
    word: "not reported",
    meaning:
      "The repository adopted this rule and its report neither checks nor declares it. Counts like stale.",
  },
  {
    word: "opted out",
    meaning: "The repository chose not to follow this rule and wrote down why. Counts as green.",
  },
  {
    word: "n/a",
    meaning: "The rule does not apply to this repository, with a reason. Counts as green.",
  },
];

/** Returns the bar and the sentence of a repository's counted checks: those of the rules not in trial. */
function repositoryGreen(reached: readonly Reached[]): GreenView {
  const kept = reached.filter(({ row }) => !inTrial(row));
  const count = (state: CellState) => kept.filter(({ cell }) => cell.state === state).length;
  return greenView(
    {
      current: count("current"),
      opted_out: count("opted_out"),
      not_applicable: count("not_applicable"),
      stale: count("stale"),
      not_reported: count("not_reported"),
      failing: count("failing"),
      not_readable: count("not_readable"),
      no_report: 0,
    },
    "repository",
  );
}

/** Returns the page of the repository `name` in `document`, or null when the document has no such repository. */
export function repositoryView(
  document: ComplianceDocument,
  name: string,
  address: RepositoryAddress,
): RepositoryView | null {
  const index = document.repositories.findIndex((column) => column.name === name);
  const column = document.repositories[index];
  if (column === undefined) return null;
  const reached: Reached[] = document.rows.flatMap((row) => {
    const cell = row.cells[index];
    return cell === undefined || cell.state === "absent" ? [] : [{ row, cell }];
  });
  const readable = column.report === "current" || column.report === "stale";
  const of = (section: Row["section"]) =>
    readable ? reached.filter(({ row }) => row.section === section) : [];
  const measured = worstFirst(of("measured")).map(
    (each): RuleLine => ({
      ...line(document, column, each),
      checker: checkerHere(each),
      measured: measuredText(each.row, each.cell),
      measuredPhrase: measuredPhrase(each.row, each.cell),
    }),
  );
  const zero = of("zero").map(
    (each): ZeroLine => ({
      ...line(document, column, each),
      suite: each.cell.facts?.zero?.suite ?? checkerField(each.row.checker, "suite") ?? "–",
      measured: measuredText(each.row, each.cell),
      measuredPhrase: measuredPhrase(each.row, each.cell),
    }),
  );
  const suites = of("suite").map(
    (each): SuiteLine => ({
      ...line(document, column, each),
      run: runText(each.cell),
      commitsSince: each.cell.run?.commits_since ?? null,
      result: suiteResult(each.row, each.cell),
    }),
  );
  const written = of("written").map((each) => writtenLine(document, column, each));
  const checked = [...of("measured"), ...of("zero"), ...of("suite")];
  const checks = checked
    .map((each, at): CheckLine & { at: number } => {
      const base = line(document, column, each);
      const caption =
        each.row.section === "suite"
          ? `${runText(each.cell)} · ${suiteResult(each.row, each.cell)}`
          : `${checkerWord(each.row.checker, false)} · ${measuredText(each.row, each.cell)}`;
      return { ...base, caption, at };
    })
    .sort(
      (a, b) =>
        CELL_STATES_WORST_FIRST.indexOf(a.state) - CELL_STATES_WORST_FIRST.indexOf(b.state) ||
        a.at - b.at,
    )
    .map(({ at: _, ...check }) => check);
  const chosen =
    checked.find(({ row }) => row.id === address.rule) ??
    reached.find(({ row }) => readable && row.id === address.rule) ??
    checked.find(({ row, cell }) => cell.state === "failing" && !inTrial(row)) ??
    checked.find(({ cell }) => cell.state === "failing") ??
    null;
  const run = runLabel(column);
  return {
    name: column.name,
    headline: headline(column, readable ? reached.filter(({ row }) => !inTrial(row)) : []),
    subtitle: subtitle(column),
    commitsSince: readable ? commitsSinceWords(column) : null,
    snapshot: snapshotOf(document),
    measured: { count: measured.length, rows: measured },
    zero: { count: zero.length, rows: zero },
    suites: { count: suites.length, rows: suites },
    written: { count: written.length, rows: written, caption: "Judged by a review or a CI job" },
    checks,
    selected: chosen === null ? null : detail(document, column, chosen),
    legend: legend(document, column),
    green: readable && declares(column) ? repositoryGreen(reached) : null,
    readFrom: `Read from ${column.name}'s report${run === null ? "" : ` of ${run.toLowerCase()}`}, as it stood at the snapshot.`,
    unreported:
      readable && column.not_reported.length > 0
        ? {
            heading: `Not reported, not in the matrix · ${column.not_reported.length}`,
            note: "Rules of standards this repository adopts that its report neither measures nor declares, and that no other report checks or declares. No count holds them.",
            rules: column.not_reported.map(standardAndId),
          }
        : null,
  };
}
