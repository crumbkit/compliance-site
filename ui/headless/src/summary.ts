// The summary above the matrix of a `compliance-site/config/v2` page: what
// the page covers and leaves out, the roll-ups by language, by tool or
// service, by configuration and by repository, and the rows and
// repositories that one of their counts stands for. The build decides each
// repository's state on a line (src/compliance/rollup.rs); this module
// counts them over the shown repositories and words them. A document built
// from a v1 config has no roll-ups, and its page draws none of this.
import { counted } from "@crumbkit/ui/a11y";
import { unreportedCount } from "./compliance.ts";
import type { CellState, ComplianceDocument, RepositoryColumn, Row } from "./document.ts";
import type { MatrixRow } from "./matrix.ts";
import { andList, declares, mono, type Phrase, phrase, reportWord, shortName } from "./words.ts";

/** The document's roll-ups. */
type RollUps = NonNullable<ComplianceDocument["rollups"]>;

/** A language or a configuration concern, as the build rolled it up. */
type RollUpLine = RollUps["languages"][number];

/** The four cards of the summary, in the page's order. */
export const ROLL_UPS = ["language", "kind", "concern", "repository"] as const;

/** One card of the summary. */
export type RollUp = (typeof ROLL_UPS)[number];

/** The states a line counts, in the order of the summary's columns. */
export const COUNT_STATES = ["compliant", "failing", "stale", "opted_out"] as const;

/** A state that a line counts. */
export type CountState = (typeof COUNT_STATES)[number];

/**
 * The states the By repository card counts, in the order of its columns (the
 * own-colour mockup): what counts as green first, then what keeps a
 * repository from green.
 */
const REPOSITORY_STATES: readonly CountState[] = ["compliant", "opted_out", "stale", "failing"];

/** The count a reader pressed: its card, its line and its state. */
export interface RollUpChoice {
  readonly by: RollUp;
  /** The line's `key`. */
  readonly line: string;
  readonly state: CountState;
}

/** One count of a line. */
export interface SummaryCount {
  readonly state: CountState;
  readonly count: number;
  /** What the chip shows: the count, or "no report" for a repository that sent none. */
  readonly word: string;
  /** What a screen reader says, such as "Rust, stale: 4 repositories". */
  readonly spoken: string;
}

/** One line of a card. */
export interface SummaryLine {
  /** The line's name in the page's address, which no other line of its card has. */
  readonly key: string;
  readonly name: string;
  /** Under the name, such as "rust-standards, 8 repositories"; null for nothing. */
  readonly detail: string | null;
  /** The line's counts, or null when nothing measures it. */
  readonly counts: readonly SummaryCount[] | null;
  /** Why nothing measures the line; null when something does. */
  readonly reason: string | null;
  /** A repository's state beside its name, such as "green" in the compliant colour; null on the other cards. */
  readonly chip: { readonly state: CountState; readonly word: string } | null;
}

/** One card: its heading, its columns and its lines. */
export interface SummaryCard {
  readonly by: RollUp;
  readonly heading: string;
  /** The heading of the lines' names, such as "Language". */
  readonly nameHeading: string;
  /** The heading of each count, in the order of `COUNT_STATES`. */
  readonly countHeadings: readonly string[];
  readonly lines: readonly SummaryLine[];
  /** The sentences under the table, such as which repositories a line leaves out. */
  readonly captions: readonly string[];
}

/** The repositories the page leaves out for one reason. */
export interface LeftOutItem {
  readonly repositories: readonly string[];
  readonly reason: string;
}

/** One entry of the key to the counts' colours. */
export interface CountKey {
  readonly state: CountState;
  readonly meaning: string;
}

/** The summary's words. */
export interface SummaryView {
  /** The page's heading, such as "crumbkit compliance". */
  readonly heading: string;
  /** Under the heading: when the page was built, from what, and when a check reads stale. */
  readonly built: Phrase;
  /** What the page covers, what it leaves out and what it does not measure. */
  readonly covers: string;
  /** The label of the list of repositories left out, or null when the page leaves out none. */
  readonly leftOutLabel: string | null;
  readonly leftOut: readonly LeftOutItem[];
  /** The last item of that list: how many private repositories the page leaves out without naming them; null for none. */
  readonly leftOutPrivate: string | null;
  /** Under the tiles: what they count and what the roll-ups count. */
  readonly tilesNote: string;
  readonly legend: readonly CountKey[];
  /** Beside the key: how many rules have no row, so that no line counts them; null when there are none. */
  readonly unreported: string | null;
  readonly cards: readonly SummaryCard[];
}

/** Each count's word, as its column, the filter bar and a screen reader name it. */
const STATE_WORDS: Readonly<Record<CountState, string>> = {
  compliant: "Compliant",
  failing: "Failing",
  stale: "Stale",
  opted_out: "Opted out",
};

/** Each kind's plural name. */
const KIND_WORDS: Readonly<Record<RollUps["kinds"][number]["kind"], string>> = {
  "command-line-tool": "Command-line tools",
  service: "Services",
  library: "Libraries",
  standard: "Standards",
};

/** The cell states each count stands for. */
const CELLS_OF: Readonly<Record<CountState, readonly CellState[]>> = {
  compliant: ["current"],
  failing: ["failing", "not_readable"],
  stale: ["stale", "not_reported"],
  opted_out: ["opted_out"],
};

/** Returns the cell states a count of `state` in `by` stands for: the By repository card's Opted out count holds n/a too. */
function cellsOf(by: RollUp, state: CountState): readonly CellState[] {
  return by === "repository" && state === "opted_out"
    ? ["opted_out", "not_applicable"]
    : CELLS_OF[state];
}

/** Returns the word of `state` in `by`, whose By repository card counts current, opted-out and n/a checks. */
function stateWord(by: RollUp, state: CountState): string {
  if (by !== "repository") return STATE_WORDS[state];
  if (state === "compliant") return "Current";
  if (state === "opted_out") return "Opted out · n/a";
  return STATE_WORDS[state];
}

/** Returns what a screen reader says for `state` in `by`. */
function spokenWord(by: RollUp, state: CountState): string {
  return by === "repository" && state === "opted_out"
    ? "opted out or n/a"
    : stateWord(by, state).toLowerCase();
}

/** Returns "1 repository" or "4 repositories". */
function repositoriesWord(count: number): string {
  return counted(count, "repository", "repositories");
}

/** Whether the build read the repository's report. */
function isRead(column: RepositoryColumn): boolean {
  return column.report === "current" || column.report === "stale";
}

/** Returns the columns at `indexes`, each with its index. */
function columnsAt(
  document: ComplianceDocument,
  indexes: readonly number[],
): { readonly index: number; readonly column: RepositoryColumn }[] {
  return indexes.flatMap((index) => {
    const column = document.repositories[index];
    return column === undefined ? [] : [{ index, column }];
  });
}

/** Returns a UTC time as "2026-12-15 04:08 UTC". */
function builtWord(iso: string): string {
  const text = new Date(iso).toISOString();
  return `${text.slice(0, 10)} ${text.slice(11, 16)} UTC`;
}

/**
 * Returns what the build read of each repository: "newest ci.yml run on
 * main" when every report comes from that workflow, "newest CI run on main"
 * when the workflows differ, and "newest report" when the branches do or a
 * report comes from no CI run.
 */
function sourceWords(document: ComplianceDocument): string {
  const sources = document.repositories.map((column) => column.source ?? null);
  const first = sources[0] ?? null;
  if (first === null || sources.some((source) => source?.branch !== first.branch)) {
    return "newest report";
  }
  const one = sources.every((source) => source?.workflow === first.workflow);
  return `newest ${one ? first.workflow : "CI"} run on ${first.branch}`;
}

/** Returns the sentence under the page's heading. */
function builtPhrase(document: ComplianceDocument): Phrase {
  const { from, commit } = document.imposed;
  const days = counted(document.stale_after_days, "day");
  return phrase(
    `Built ${builtWord(document.built_at)} from each repository's ${sourceWords(document)} · rules from ${from}`,
    ...(commit === null ? [] : [" at ", mono(commit.slice(0, 7))]),
    ` · a check older than ${days} reads stale`,
  );
}

/** Returns how many repositories the page leaves out, named or private. */
function leftOutCount(document: ComplianceDocument): number {
  return (document.left_out ?? []).reduce(
    (sum, each) => sum + each.repositories.length,
    document.left_out_private ?? 0,
  );
}

/**
 * Returns what the page covers, what it leaves out and what no report says.
 * It says that each repository left out is listed with its reason only when
 * none is private, because the list gives a private one no name and no reason.
 */
function coversText(document: ComplianceDocument): string {
  const columns = document.repositories;
  const unread = columns.filter((column) => !isRead(column)).length;
  const trew = columns.filter(isRead).every(declares);
  const covers = `This page covers ${columns.length} ${document.title} ${columns.length === 1 ? "repository" : "repositories"}`;
  const out = leftOutCount(document);
  const leaves = `It leaves out ${repositoriesWord(out)}`;
  return [
    unread === 0 && trew
      ? `${covers}: every repository whose CI uploads a trew report.`
      : `${covers}.`,
    ...(unread === 0 ? [] : [`${unread} of them sent no report that this page can read.`]),
    ...(out === 0
      ? []
      : [
          (document.left_out_private ?? 0) === 0
            ? `${leaves}; ${out === 1 ? "it" : "each"} is listed below with the reason.`
            : `${leaves}.`,
        ]),
    `It measures what each repository's ${trew ? "trew report" : "report"} states.`,
    "GitHub settings, such as rulesets and Dependabot security updates, are not in any report, so the page does not measure them.",
  ].join(" ");
}

/** Returns the sentence that counts the private repositories the page leaves out, or null when there are none. */
function privateSentence(document: ComplianceDocument): string | null {
  const count = document.left_out_private ?? 0;
  if (count === 0) return null;
  return `This page leaves out ${counted(count, "private repository", "private repositories")}.`;
}

/**
 * Returns the sentence that counts the rules no line counts because no
 * report checks or declares them, over every repository of the config, or
 * null when there are none. A repository can be compliant on a line while
 * its own report names such a rule as not reported, or leaves the rule out,
 * as a report in an older format does. The count cannot hold a rule that
 * every report leaves out.
 */
function uncountedSentence(document: ComplianceDocument): string | null {
  const count = unreportedCount(document);
  if (count === 0) return null;
  const one = count === 1;
  return [
    `${count} more ${one ? "rule has" : "rules have"} no check and no opt-out in any report that this page can read, so no count here includes ${one ? "it" : "them"}.`,
    one
      ? "A repository's page lists it when its own report names it as not reported."
      : "Each repository's page lists the ones that its own report names as not reported.",
    "A report in an older format can leave such rules out, so the real number can be higher.",
  ].join(" ");
}

/** Returns a line's counts over the repositories at `indexes`. */
function lineCounts(
  by: RollUp,
  name: string,
  cells: RollUpLine["cells"],
  indexes: readonly number[],
): SummaryCount[] {
  return COUNT_STATES.map((state) => {
    const count = indexes.filter((index) => cells[index]?.state === state).length;
    return {
      state,
      count,
      word: String(count),
      spoken: `${name}, ${spokenWord(by, state)}: ${repositoriesWord(count)}`,
    };
  });
}

/** Returns the indexes a line counts among `indexes`. */
function countedOn(cells: RollUpLine["cells"], indexes: readonly number[]): number[] {
  return indexes.filter((index) => {
    const state = cells[index]?.state;
    return state !== undefined && state !== "not_counted";
  });
}

/** Returns the line of a language or a concern. */
function configLine(
  by: "language" | "concern",
  line: RollUpLine,
  indexes: readonly number[],
): SummaryLine {
  if (line.measure === "nothing") {
    return {
      key: line.name,
      name: line.name,
      detail: line.detail,
      counts: null,
      reason: line.reason,
      chip: null,
    };
  }
  const total = repositoriesWord(countedOn(line.cells, indexes).length);
  const language = line.detail === null ? total : `${line.detail}, ${total}`;
  return {
    key: line.name,
    name: line.name,
    detail: by === "language" ? language : line.detail,
    counts: lineCounts(by, line.name, line.cells, indexes),
    reason: null,
    chip: null,
  };
}

/** Returns the short names of the repositories at `indexes`, as a sentence joins them. */
function namesOf(document: ComplianceDocument, indexes: readonly number[]): string {
  return andList(columnsAt(document, indexes).map(({ column }) => shortName(column.name)));
}

/** Returns the sentence that names the repositories whose languages no report says, or none. */
function languageCaptions(
  document: ComplianceDocument,
  rollups: RollUps,
  indexes: readonly number[],
): string[] {
  const unknown = columnsAt(document, indexes)
    .filter(
      ({ index, column }) =>
        !isRead(column) &&
        rollups.languages.every((line) => countedOn(line.cells, [index]).length === 0),
    )
    .map(({ index }) => index);
  if (unknown.length === 0) return [];
  const one = unknown.length === 1;
  return [
    `${namesOf(document, unknown)} sent no report that this page can read, so ${one ? "its" : "their"} languages are not known and no line here counts ${one ? "it" : "them"}.`,
  ];
}

/** Returns the sentences that name the repositories a concern leaves out, and those whose own report decides the adoption line. */
function concernCaptions(
  document: ComplianceDocument,
  rollups: RollUps,
  indexes: readonly number[],
): string[] {
  return rollups.concerns.flatMap((line) => {
    if (line.measure === "nothing") return [];
    const kept = countedOn(line.cells, indexes);
    const left = indexes.filter((index) => !kept.includes(index));
    const captions: string[] = [];
    if (left.length > 0) {
      const one = left.length === 1;
      captions.push(
        `${line.name} counts ${repositoriesWord(kept.length)}. ${namesOf(document, left)} ${one ? "reports" : "report"} no check in it, so ${one ? "it is" : "they are"} not in that line.`,
      );
    }
    if (line.measure === "adoption") {
      const judged = (state: CountState) =>
        columnsAt(document, indexes)
          .filter(({ index, column }) => isRead(column) && line.cells[index]?.state === state)
          .map(({ index }) => index);
      const says = (found: readonly number[], one: string, many: string, word: string) =>
        found.length === 0
          ? []
          : [
              `The ${found.length === 1 ? "report" : "reports"} of ${namesOf(document, found)} ${found.length === 1 ? one : many}, so ${line.name} counts ${found.length === 1 ? "it" : "them"} as ${word}.`,
            ];
      captions.push(
        ...says(
          judged("failing"),
          "differs from its standards",
          "differ from their standards",
          "failing",
        ),
        ...says(
          judged("stale"),
          "is old or read another commit of its standards",
          "are old or read another commit of their standards",
          "stale",
        ),
      );
    }
    return captions;
  });
}

/** Returns why a repository has no report that the page reads, or null when it has one. */
function unreadSentence(column: RepositoryColumn): string | null {
  if (column.report === "invalid_report")
    return "The page could not read this repository's newest report.";
  if (column.report !== "no_report") return null;
  const source = column.source ?? null;
  const run = column.newest_run ?? null;
  if (source === null || run === null || run.uploaded) {
    return "The page found no report for this repository.";
  }
  return `No report: the newest ${source.workflow} run on ${source.branch} uploaded no ${source.artifact} artifact.`;
}

/** Returns a repository's line, whose counts are its checks. */
function repositoryLine(column: RepositoryColumn): SummaryLine {
  const read = isRead(column);
  const counts = REPOSITORY_STATES.map((state): SummaryCount => {
    const count = cellsOf("repository", state).reduce((sum, each) => sum + column.counts[each], 0);
    const word = state === "failing" && !read ? reportWord(column.report) : String(count);
    const said = word === String(count) ? counted(count, "check") : word;
    return {
      state,
      // A repository with no report fails as a whole, and no count of checks
      // says how much.
      count: state === "failing" && !read ? Math.max(count, 1) : count,
      word,
      spoken: `${column.name}, ${spokenWord("repository", state)}: ${said}`,
    };
  });
  const has = (state: CountState) => counts.some((each) => each.state === state && each.count > 0);
  const state = (["failing", "stale"] as const).find(has) ?? "compliant";
  return {
    key: column.name,
    name: column.name,
    detail: unreadSentence(column),
    counts,
    reason: null,
    chip: { state, word: state === "compliant" ? "green" : STATE_WORDS[state].toLowerCase() },
  };
}

/** Returns the headings of the counts of `by`. */
function headings(by: RollUp): string[] {
  return (by === "repository" ? REPOSITORY_STATES : COUNT_STATES).map((state) =>
    stateWord(by, state),
  );
}

/** Returns the four cards over the repositories at `indexes`. */
function cardsOf(
  document: ComplianceDocument,
  rollups: RollUps,
  indexes: readonly number[],
): SummaryCard[] {
  const kinds = rollups.kinds.flatMap((line): SummaryLine[] => {
    const own = columnsAt(document, indexes).filter(({ column }) => column.kind === line.kind);
    if (own.length === 0) return [];
    const name = KIND_WORDS[line.kind];
    return [
      {
        key: line.kind,
        name,
        detail: own.map(({ column }) => shortName(column.name)).join(", "),
        counts: lineCounts("kind", name, line.cells, indexes),
        reason: null,
        chip: null,
      },
    ];
  });
  return [
    {
      by: "language",
      heading: "By language",
      nameHeading: "Language",
      countHeadings: headings("language"),
      lines: rollups.languages.map((line) => configLine("language", line, indexes)),
      captions: languageCaptions(document, rollups, indexes),
    },
    {
      by: "kind",
      heading: "By tool or service",
      nameHeading: "Kind",
      countHeadings: headings("kind"),
      lines: kinds,
      captions: [],
    },
    {
      by: "concern",
      heading: "By configuration",
      nameHeading: "Concern",
      countHeadings: headings("concern"),
      lines: rollups.concerns.map((line) => configLine("concern", line, indexes)),
      captions: concernCaptions(document, rollups, indexes),
    },
    {
      by: "repository",
      heading: "By repository",
      nameHeading: "Repository",
      countHeadings: headings("repository"),
      lines: columnsAt(document, indexes).map(({ column }) => repositoryLine(column)),
      captions: [
        "The numbers here count checks. A repository is green when nothing fails or is stale.",
      ],
    },
  ];
}

/**
 * Returns the summary of `document` over the repositories at `indexes`, or
 * null for a document built from a v1 config. The coverage statement counts
 * every repository of the config, shown or not.
 */
export function summaryView(
  document: ComplianceDocument,
  indexes: readonly number[],
): SummaryView | null {
  const rollups = document.rollups ?? null;
  if (rollups === null) return null;
  const out = leftOutCount(document);
  const days = counted(document.stale_after_days, "day");
  return {
    heading: `${document.title} compliance`,
    built: builtPhrase(document),
    covers: coversText(document),
    leftOutLabel: out === 0 ? null : `${repositoriesWord(out)} left out`,
    leftOut: document.left_out ?? [],
    leftOutPrivate: privateSentence(document),
    tilesNote:
      "The tiles count checks: one rule or suite in one repository. The roll-ups below count repositories, except By repository, which counts checks.",
    legend: [
      { state: "compliant", meaning: "Compliant: every check in the group is current" },
      {
        state: "failing",
        meaning: "Failing: a check fails, cannot be read, or the repository has no report",
      },
      {
        state: "stale",
        meaning: `Stale: no check fails, and a check is older than ${days}, has no current result or review, or is not reported`,
      },
      {
        state: "opted_out",
        meaning:
          "Opted out: compliant except for rules the repository opted out of, each with its reason",
      },
    ],
    unreported: uncountedSentence(document),
    cards: cardsOf(document, rollups, indexes),
  };
}

/** The rows and the repositories that one count of the summary stands for. */
export interface RollUpRows {
  /** The indexes of the repositories the count names. */
  readonly columns: readonly number[];
  /** Whether the count stands for a matrix row. */
  readonly keeps: (row: MatrixRow) => boolean;
  /** The line and the state, such as "Rust · Stale". */
  readonly title: string;
  /** What the matrix shows, such as "the 13 Rust rows where flare or starmap is stale, with those 2 repositories." */
  readonly text: string;
}

/** What a choice names: its line's name, its repositories, whether the line counts a row, and whether the rows are named after the line. */
interface Chosen {
  readonly name: string;
  readonly columns: readonly number[];
  readonly counts: (row: Row) => boolean;
  /** Whether a repository's state comes from its report and not from its cells, as on the adoption line. */
  readonly whole: boolean;
  readonly named: boolean;
}

/** Returns what `choice` names among the repositories at `indexes`, or null when the summary has no such line. */
function chosenLine(
  document: ComplianceDocument,
  rollups: RollUps,
  indexes: readonly number[],
  choice: RollUpChoice,
): Chosen | null {
  const every = () => true;
  if (choice.by === "repository") {
    const found = columnsAt(document, indexes).find(({ column }) => column.name === choice.line);
    if (found === undefined) return null;
    const name = found.column.name;
    return { name, columns: [found.index], counts: every, whole: false, named: false };
  }
  const inState = (cells: RollUpLine["cells"]) =>
    indexes.filter((index) => cells[index]?.state === choice.state);
  if (choice.by === "kind") {
    const line = rollups.kinds.find((each) => each.kind === choice.line);
    if (line === undefined) return null;
    const name = KIND_WORDS[line.kind];
    return { name, columns: inState(line.cells), counts: every, whole: false, named: false };
  }
  const lines = choice.by === "language" ? rollups.languages : rollups.concerns;
  const line = lines.find((each) => each.name === choice.line);
  if (line === undefined || line.measure === "nothing") return null;
  const whole = line.measure === "adoption";
  const named = document.named_rows?.find((row) => row.title === line.row);
  const counts = (row: Row) =>
    named === undefined
      ? (row.source === "imposed" || row.section === "suite") &&
        row.groups.some((group) => line.groups.includes(group))
      : row.source === "imposed" && named.rules.some((rule) => rule.id === row.id);
  return {
    name: line.name,
    columns: inState(line.cells),
    counts: whole ? every : counts,
    whole,
    named: !whole,
  };
}

/** Joins words as a sentence offers them: "a", "a or b", "a, b or c". */
function orList(words: readonly string[]): string {
  if (words.length <= 1) return words.join("");
  return `${words.slice(0, -1).join(", ")} or ${words.at(-1) ?? ""}`;
}

/** Returns what the cells of `state` at `columns` say, such as "is stale or not reported". */
function readsWords(
  document: ComplianceDocument,
  state: CountState,
  columns: readonly number[],
  cells: ReadonlySet<CellState>,
): string {
  if (state === "opted_out") {
    const said = [
      ...(cells.has("opted_out") ? ["has opted out"] : []),
      ...(cells.has("not_applicable") ? ["is n/a"] : []),
    ];
    return said.length === 0 ? "has opted out" : said.join(" or ");
  }
  if (state === "compliant") return "is current";
  if (state === "stale") {
    return `is ${orList([...(cells.has("stale") ? ["stale"] : []), ...(cells.has("not_reported") ? ["not reported"] : [])])}`;
  }
  const chosen = columnsAt(document, columns).map(({ column }) => column.report);
  const without = [
    ...(chosen.includes("no_report") ? ["without a report"] : []),
    ...(chosen.includes("invalid_report") ? ["without a readable report"] : []),
  ];
  const failing = cells.has("failing") ? ["failing"] : [];
  const unread =
    cells.has("not_readable") && chosen.some((report) => report === "current" || report === "stale")
      ? ["not readable"]
      : [];
  return `is ${orList([...failing, ...unread, ...without])}`;
}

/**
 * Returns the rows among `rows` and the repositories among `indexes` that
 * the count `choice` stands for, or null when the document has no such line
 * or no shown repository is in the state. Rows in trial are left out, as
 * from every count. On the adoption line each row that reaches a counted
 * repository stays, because the report decides that line's state and no row
 * does.
 */
export function rollUpRows(
  document: ComplianceDocument,
  rows: readonly MatrixRow[],
  indexes: readonly number[],
  choice: RollUpChoice,
): RollUpRows | null {
  const rollups = document.rollups ?? null;
  if (rollups === null) return null;
  const chosen = chosenLine(document, rollups, indexes, choice);
  if (chosen === null || chosen.columns.length === 0) return null;
  const wanted = cellsOf(choice.by, choice.state);
  const { columns } = chosen;
  const found = (row: Row): CellState[] => {
    if (row.trial === true || !chosen.counts(row)) return [];
    return columns.flatMap((index) => {
      const state = row.cells[index]?.state;
      if (state === undefined || state === "absent") return [];
      return chosen.whole || wanted.includes(state) ? [state] : [];
    });
  };
  const keeps = (row: MatrixRow) => !row.trial && row.rows.some((each) => found(each).length > 0);
  const kept = rows.filter(keeps);
  const states = new Set(kept.flatMap((row) => row.rows.flatMap(found)));
  const names = columnsAt(document, columns).map(({ column }) => shortName(column.name));
  const those = columns.length === 1 ? "that repository" : `those ${columns.length} repositories`;
  const what = `${chosen.named ? `${chosen.name} ` : ""}${kept.length === 1 ? "row" : "rows"}`;
  const which = chosen.whole
    ? `that ${kept.length === 1 ? "reaches" : "reach"} ${orList(names)}`
    : `where ${orList(names)} ${readsWords(document, choice.state, columns, states)}`;
  return {
    columns,
    keeps,
    title: `${chosen.name} · ${stateWord(choice.by, choice.state)}`,
    text:
      kept.length === 0
        ? `no report states a rule here for ${andList(names)}, so there is no row to show.`
        : `the ${kept.length} ${what} ${which}, with ${those}.`,
  };
}
