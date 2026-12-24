// The matrix rows that the config names itself, which a roll-up's line can
// count in place of groups.
import type { ComplianceDocument, Row } from "./document.ts";

/** A line of the roll-ups by language or by configuration concern. */
type Line = NonNullable<ComplianceDocument["rollups"]>["concerns"][number];

/**
 * Whether `line` of `document` counts `row`: a rule of the named row whose
 * title the line gives, or else an imposed rule or a suite of its groups.
 */
export const countsRow = (document: ComplianceDocument, line: Line, row: Row): boolean => {
  if (row.source !== "imposed" && row.section !== "suite") return false;
  const named = document.named_rows?.find((each) => each.title === line.row);
  return named === undefined
    ? row.groups.some((group) => line.groups.includes(group))
    : row.source === "imposed" && named.rules.some((rule) => rule.id === row.id);
};
