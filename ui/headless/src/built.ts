// What a page with a summary says of its build: when it ran, what it read of
// each repository, when a check reads stale, and how many repositories the
// page leaves out.
import { counted } from "@crumbkit/ui/a11y";
import type { ComplianceDocument } from "./document.ts";
import { mono, type Phrase, phrase, shortCommit } from "./words.ts";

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
export function builtPhrase(document: ComplianceDocument): Phrase {
  const { from, commit } = document.imposed;
  const days = counted(document.stale_after_days, "day");
  return phrase(
    `Built ${builtWord(document.built_at)} from each repository's ${sourceWords(document)} · rules from ${from}`,
    ...(commit === null ? [] : [" at ", mono(shortCommit(commit))]),
    ` · a check older than ${days} reads stale`,
  );
}

/** Returns how many repositories the page leaves out, named or private. */
export function leftOutCount(document: ComplianceDocument): number {
  return (document.left_out ?? []).reduce(
    (sum, each) => sum + each.repositories.length,
    document.left_out_private ?? 0,
  );
}

/** Returns the sentence that counts the private repositories the page leaves out, or null when there are none. */
export function privateSentence(document: ComplianceDocument): string | null {
  const count = document.left_out_private ?? 0;
  if (count === 0) return null;
  return `This page leaves out ${counted(count, "private repository", "private repositories")}.`;
}
