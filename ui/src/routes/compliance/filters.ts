// The Compliance page's filters beside the Show chips that the headless
// view holds: a count tile, which keeps the matrix's rows with a cell in its
// state, for No report the repositories without a report, and for In trial
// the trial rows alone, the Group chips, which keep the repositories of one
// group, Rows, which keeps the rows that reach two or more shown
// repositories or every row, and a count of the summary, which keeps the rows
// and the repositories it stands for. All four live in the page's address.

import type { ComplianceDocument } from "@crumbkit/compliance-headless/document";
import type { MatrixRow } from "@crumbkit/compliance-headless/matrix";
import { COUNT_STATES, ROLL_UPS, type RollUpChoice } from "@crumbkit/compliance-headless/summary";
import { defineAddress, oneOf, text } from "@crumbkit/ui/address";

/** The tiles that narrow the matrix. */
export const TILES = [
  "failing",
  "stale",
  "not_reported",
  "current",
  "no_report",
  "written",
  "declared",
  "trial",
] as const;

/** The filters' address: `?tile=failing&group=Platform&rows=all`, or `?by=language&line=Rust&state=stale` for a count of the summary. */
export const filtersAddress = defineAddress({
  tile: oneOf(["all", ...TILES], "all"),
  group: text(""),
  rows: oneOf(["shared", "all"], "shared"),
  by: oneOf(["none", ...ROLL_UPS], "none"),
  line: text(""),
  state: oneOf(["none", ...COUNT_STATES], "none"),
});

/** The values the filters hold. */
export type Filters = ReturnType<typeof filtersAddress.parse>;

/** The filters' values when no count of the summary narrows the matrix. */
export const NO_COUNT = { by: "none", line: "", state: "none" } as const;

/** Returns the count of the summary the filters name, or null for none. */
export function chosenCount(filters: Filters): RollUpChoice | null {
  const { by, line, state } = filters;
  return by === "none" || state === "none" ? null : { by, line, state };
}

/** Returns the groups the repositories name, in the order they first appear. */
export function groupsOf(document: ComplianceDocument): string[] {
  const groups: string[] = [];
  for (const column of document.repositories) {
    if (column.group !== null && !groups.includes(column.group)) groups.push(column.group);
  }
  return groups;
}

/** Returns the indexes of the repositories the filters keep and the reader has not removed, in the document's order. */
export function shownColumns(
  document: ComplianceDocument,
  filters: Filters,
  removed: readonly string[] = [],
): number[] {
  return document.repositories.flatMap((column, index) => {
    if (removed.includes(column.name)) return [];
    if (filters.group !== "" && column.group !== filters.group) return [];
    if (
      filters.tile === "no_report" &&
      column.report !== "no_report" &&
      column.report !== "invalid_report"
    ) {
      return [];
    }
    return [index];
  });
}

/** Returns the counted rows the tile keeps: those with a cell in its state among `columns` (opted out or n/a for Declared), every row for All and No report, and none for In trial. */
export function shownRows(
  rows: readonly MatrixRow[],
  filters: Filters,
  columns: readonly number[],
): MatrixRow[] {
  const tile = filters.tile;
  if (tile === "all" || tile === "no_report") return [...rows];
  if (tile === "trial") return [];
  return rows.filter((row) =>
    columns.some((index) => {
      const state = row.cells[index]?.state;
      return tile === "declared"
        ? state === "opted_out" || state === "not_applicable"
        : state === tile;
    }),
  );
}

/** Returns the trial rows the tile keeps: every one for All, No report and In trial, and none for a counted state's tile, whose count leaves them out. */
export function shownTrialRows(rows: readonly MatrixRow[], filters: Filters): MatrixRow[] {
  const tile = filters.tile;
  return tile === "all" || tile === "no_report" || tile === "trial" ? [...rows] : [];
}
