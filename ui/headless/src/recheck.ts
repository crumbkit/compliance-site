// How a reader checks one repository's report again, which the repository's
// page and the control's page each show beside a rule.

import type { RepositoryColumn } from "./document.ts";
import { shortName } from "./words.ts";

/** How to check a column's report again: the command and what to do with it. */
export interface Recheck {
  readonly argv: readonly string[];
  readonly hint: string;
}

/**
 * Returns how to check `column`'s report again: the report of the
 * repository's checkout and its controls job. `next` names what shows the
 * new report, "snapshot" or "read".
 */
export function recheck(column: RepositoryColumn, next: "snapshot" | "read"): Recheck {
  const short = shortName(column.name);
  return {
    argv: ["board", "rules", "report", "--path", `/repos/${short}`],
    hint: `Run it in a checkout of ${short}, or re-run the controls job on main. The next ${next} shows the new report.`,
  };
}
