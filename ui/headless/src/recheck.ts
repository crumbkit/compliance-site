// How a reader checks one repository's report again, which the repository's
// page and the control's page each show beside a rule.

import type { RepositoryColumn } from "./document.ts";
import { shortName, trewWrote } from "./words.ts";

/** How to check a column's report again. */
export interface Recheck {
  /** The command that makes the report again in a checkout, or null when only the repository's CI makes it. */
  readonly argv: readonly string[] | null;
  readonly hint: string;
}

/**
 * Returns how to check `column`'s report again. A report that trew wrote
 * has trew's command, which reads the results file the repository's CI
 * wrote. A report that Board wrote has none, because Board no longer writes
 * one. `next` names what shows the new report, "snapshot" or "read".
 */
export function recheck(column: RepositoryColumn, next: "snapshot" | "read"): Recheck {
  const short = shortName(column.name);
  const shows = `The next ${next} shows the newest main run's report.`;
  if (!trewWrote(column)) {
    return { argv: null, hint: `Re-run ${short}'s CI on main. ${shows}` };
  }
  return {
    argv: ["trew", "report", "--results", "results.json"],
    hint: `Run it in a checkout of ${short}, where results.json is the results file that its CI wrote, or re-run its CI on main. ${shows}`,
  };
}
