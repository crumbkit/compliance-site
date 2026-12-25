// The matrix rows that the config names itself: what a cell of one shows,
// the lines of the panel it opens, and which rows a roll-up's line counts.
import { counted } from "@crumbkit/ui/a11y";
import { failureDetail, STALE_WORDS, staleReason } from "./cells.ts";
import {
  CELL_STATES_WORST_FIRST,
  type CellState,
  type ComplianceDocument,
  type Row,
} from "./document.ts";
import type { MatrixCell } from "./matrix.ts";
import { pinChip } from "./pins.ts";
import { ageWord, cellWord, spokenState, underADay } from "./words.ts";

/** A row that the config names itself, with its rules and its states. */
export type NamedRow = NonNullable<ComplianceDocument["named_rows"]>[number];

/** A line of the roll-ups by language or by configuration concern. */
type Line = NonNullable<ComplianceDocument["rollups"]>["concerns"][number];

/** The most rules a named row lists under its title before it ends the list with "…". */
const NAMES_SHOWN = 4;

/** Returns a rule's standard and id from its path, such as "crumbkit" and "KIT-4". */
function ruleParts(id: string): { readonly standard: string; readonly name: string } {
  const [standard = id, ...rest] = id.replace(/^\/rules\//, "").split("/");
  return { standard, name: rest.join("/") };
}

/** Returns the line under a named row's title, such as "2 rules · crumbkit KIT-4, rust-standards SVC-3". */
export function namedLine(row: NamedRow): string {
  const names = row.rules.map(({ id }) => {
    const { standard, name } = ruleParts(id);
    return `${standard} ${name}`.trim();
  });
  const more = names.length > NAMES_SHOWN ? ", …" : "";
  return `${counted(names.length, "rule")} · ${names.slice(0, NAMES_SHOWN).join(", ")}${more}`;
}

/** Returns where `state` stands in the panel, worst first: a rule that no check is bound to comes before a stale one. */
const rank = (state: CellState): number =>
  CELL_STATES_WORST_FIRST.indexOf(state === "not_reported" ? "stale" : state) -
  (state === "not_reported" ? 0.5 : 0);

/**
 * Returns the rules of `row` that reach the repository at `index`, worst
 * first, and how many of them decide the row's state there. A rule that no
 * check is bound to makes the row stale.
 */
function reaching(row: NamedRow, index: number) {
  const rules = row.rules
    .flatMap(({ id, sentence, states }) => {
      const state = states[index] ?? "absent";
      return state === "absent" || state === "not_applicable" ? [] : [{ id, sentence, state }];
    })
    .sort((a, b) => rank(a.state) - rank(b.state));
  const state = row.states[index] ?? "absent";
  const deciding = rules.filter(
    (rule) => (rule.state === "not_reported" ? "stale" : rule.state) === state,
  ).length;
  return { state, rules, deciding };
}

/** Returns the cell of `row` in `repository`, the column at `index`, with how many of its rules make it fail or stale. */
export function namedCell(row: NamedRow, index: number, repository: string): MatrixCell {
  const { state, rules, deciding } = reaching(row, index);
  const caption =
    state === "failing" || state === "stale" ? `${deciding} of ${rules.length}` : null;
  const values = caption === null ? [] : [{ text: caption, bad: false }];
  const spoken = `${repository}, ${row.title}: ${spokenState(state, null)}`;
  return {
    repository,
    state,
    word: cellWord(state, null),
    caption,
    finding: null,
    findings: [],
    values,
    wide: values,
    spoken: caption === null ? spoken : `${spoken}, ${caption}`,
    tip: null,
    title: null,
  };
}

/** One rule of the panel that a named row's cell opens. */
export interface NamedMember {
  readonly id: string;
  readonly sentence: string;
  readonly state: CellState;
  readonly word: string;
  /** Under the sentence: what the report says of the rule and the version of its standard that the repository pins. */
  readonly detail: string;
}

/** The panel that a named row's cell opens. */
export interface NamedPanelView {
  readonly state: CellState;
  readonly deciding: number;
  readonly members: readonly NamedMember[];
}

/** Returns what the report of the repository at `index` says of the rule `id` in `state`: why it has no result, what fails, or the report's age. */
function said(document: ComplianceDocument, id: string, state: CellState, index: number): string {
  if (state === "not_reported") return "no check bound";
  const row = document.rows.find((each) => each.id === id && each.source === "imposed");
  const cell = row?.cells[index];
  if (row !== undefined && cell !== undefined) {
    const reason = staleReason(row, cell);
    if (reason !== null) return reason === "no_run" ? "no result yet" : STALE_WORDS[reason];
    const failure = state === "failing" ? failureDetail(row, cell) : null;
    if (failure !== null) return failure;
  }
  const age = document.repositories[index]?.age_s ?? null;
  if (age === null) return "no time";
  return underADay(age) ? "today" : ageWord(age);
}

/** Returns the panel of `row` for the repository at `index`. */
export function namedPanel(
  document: ComplianceDocument,
  row: NamedRow,
  index: number,
): NamedPanelView {
  const { state, rules, deciding } = reaching(row, index);
  const pins = document.repositories[index]?.standards ?? [];
  const members = rules.map((rule) => {
    const { standard } = ruleParts(rule.id);
    const pinned = pins
      .filter((pin) => pin.standard === standard)
      .map((pin) => {
        const chip = pinChip(document, pin);
        return `pins ${standard} ${chip.word}, ${chip.caption}`;
      });
    return {
      ...rule,
      word: cellWord(rule.state, null),
      detail: [said(document, rule.id, rule.state, index), ...pinned].join(" · "),
    };
  });
  return { state, deciding, members };
}

/** Whether `line` of `document` counts `row`: an imposed rule or a suite of its groups. */
export const countsRow = (line: Line, row: Row): boolean =>
  (row.source === "imposed" || row.section === "suite") &&
  row.groups.some((group) => line.groups.includes(group));
