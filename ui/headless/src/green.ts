// The bar and the sentence under the headline of a page with trew's reports
// (the signed own-colour mockup). A check that a repository opted out of, or
// that does not apply to it, has a written reason and counts as green. The
// Compliance page and a repository's page are green when nothing fails, is
// stale or is not reported; the bar draws every check by what it means for
// green.
import { counted } from "@crumbkit/ui/a11y";

/** The checks a page or a repository counts, by state, and the repositories that sent no report. */
export interface GreenTally {
  readonly current: number;
  readonly opted_out: number;
  readonly not_applicable: number;
  readonly stale: number;
  readonly not_reported: number;
  readonly failing: number;
  readonly not_readable: number;
  readonly no_report: number;
}

/** Whether nothing keeps a page from green, or the worst thing that does. */
export type GreenState = "green" | "stale" | "failing";

/** One part of the bar: what its checks mean for green, and how many there are. */
export interface GreenSegment {
  readonly kind: "current" | "declared" | "stale" | "failing";
  readonly count: number;
}

/** The bar and the sentence under a headline. */
export interface GreenView {
  readonly state: GreenState;
  /** The bar's parts that hold a check, in the order the page draws them. */
  readonly bar: readonly GreenSegment[];
  /** What a screen reader says for the bar, such as "142 current, 40 opted out or n/a, 42 stale or not reported, 2 failing". */
  readonly spoken: string;
  /** Such as "182 of 226 checks count as green: 142 current, and 2 opted out and 38 n/a with a reason." */
  readonly sentence: string;
}

/** Returns the state of a page or a repository with `tally`. */
function stateOf(tally: GreenTally): GreenState {
  if (tally.failing + tally.not_readable + tally.no_report > 0) return "failing";
  if (tally.stale + tally.not_reported > 0) return "stale";
  return "green";
}

/** Returns "2 opted out and 38 n/a", "38 n/a" or "", naming only the kinds with checks. */
function declaredKinds(tally: GreenTally, are: boolean): string {
  const parts = [
    ...(tally.opted_out > 0 ? [[tally.opted_out, "opted out"] as const] : []),
    ...(tally.not_applicable > 0 ? [[tally.not_applicable, "n/a"] as const] : []),
  ];
  return parts
    .map(([count, word], at) => {
      const verb = are && at === 0 ? ` ${count === 1 ? "is" : "are"}` : "";
      return `${count}${verb} ${word}`;
    })
    .join(" and ");
}

/** Returns "1 check is current" or "186 checks are current". */
function currentWords(count: number): string {
  return `${counted(count, "check")} ${count === 1 ? "is" : "are"} current`;
}

/**
 * Returns the bar and the sentence for `tally`. The Compliance page counts
 * the checks that count as green out of every check until it is green, and
 * then says how many are current and how many are declared. A repository's
 * page always says how many are current and names each declared kind.
 */
export function greenView(tally: GreenTally, form: "page" | "repository"): GreenView {
  const declared = tally.opted_out + tally.not_applicable;
  const stale = tally.stale + tally.not_reported;
  const failing = tally.failing + tally.not_readable;
  const segments: GreenSegment[] = [
    { kind: "current", count: tally.current },
    { kind: "declared", count: declared },
    { kind: "stale", count: stale },
    { kind: "failing", count: failing },
  ];
  const state = stateOf(tally);
  const reason = declared === 1 ? "with a reason" : "each with a reason";
  let sentence: string;
  if (declared === 0 && (form === "repository" || state === "green")) {
    sentence = `${currentWords(tally.current)}.`;
  } else if (form === "repository") {
    sentence = `${currentWords(tally.current)}, and ${declaredKinds(tally, true)}, ${reason}.`;
  } else if (state === "green") {
    sentence = `${currentWords(tally.current)}, and ${declared} ${declared === 1 ? "is" : "are"} opted out or n/a, ${reason}.`;
  } else {
    const green = tally.current + declared;
    const of = `${green} of ${counted(green + stale + failing, "check")} count as green`;
    sentence =
      declared === 0
        ? `${of}, all of them current.`
        : `${of}: ${tally.current} current, and ${declaredKinds(tally, false)} with a reason.`;
  }
  return {
    state,
    bar: segments.filter((segment) => segment.count > 0),
    spoken: `${tally.current} current, ${declared} opted out or n/a, ${stale} stale or not reported, ${failing} failing`,
    sentence,
  };
}
