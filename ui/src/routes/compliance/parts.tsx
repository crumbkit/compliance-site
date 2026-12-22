// What the three Compliance site pages share: a state's chip, a sentence
// with its paths and commits in the mono face, the link to a repository's
// page, the link to the CI run that made a report, and the bar and sentence
// under a headline.
import type { RepositoryColumn } from "@crumbkit/compliance-headless/document";
import type { GreenView } from "@crumbkit/compliance-headless/green";
import { namedRun } from "@crumbkit/compliance-headless/runs";
import type { Phrase } from "@crumbkit/compliance-headless/words";
import type { ReactNode } from "react";
import { placeHash } from "@/compliance-site/address";

/** A sentence, with its paths, commits and measures in the mono face, and a pattern's matched text as code. */
export function PhraseText({ phrase }: { readonly phrase: Phrase }) {
  return (
    <>
      {phrase.map((piece, at) => {
        if (typeof piece === "string") return piece;
        if ("link" in piece) {
          // A declaration's link comes from a report others wrote, so only an
          // https address becomes a link.
          return piece.link.startsWith("https://") ? (
            // biome-ignore lint/suspicious/noArrayIndexKey: a phrase's pieces never move, so their place is their key.
            <OutLink key={at} href={piece.link}>
              {piece.link}
            </OutLink>
          ) : (
            // biome-ignore lint/suspicious/noArrayIndexKey: a phrase's pieces never move, so their place is their key.
            <span key={at} className="cs-mono">
              {piece.link}
            </span>
          );
        }
        if ("code" in piece) {
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: a phrase's pieces never move, so their place is their key.
            <code key={at} className="cs-code">
              {piece.code}
            </code>
          );
        }
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: a phrase's pieces never move, so their place is their key.
          <span key={at} className="cs-mono">
            {piece.mono}
          </span>
        );
      })}
    </>
  );
}

/** Returns the class of a state's chip, by the word it shows: the state's colour, or a quiet grey for any other word. */
export function chipClass(word: string): string {
  switch (word) {
    case "failing":
      return "cs-chip cs-state cs-failing";
    case "stale":
      return "cs-chip cs-state cs-stale";
    case "current":
    case "matches":
      return "cs-chip cs-state cs-current";
    // Not reported counts like stale, so it takes the stale colour; its word tells it apart.
    case "not reported":
      return "cs-chip cs-state cs-stale cs-nr";
    // Opted out and n/a count as green, in their own blue; the word tells them apart.
    case "opted out":
    case "n/a":
      return "cs-chip cs-state cs-declared";
    default:
      return "cs-chip cs-state cs-quiet";
  }
}

/**
 * Returns the class of a trial cell's chip (artboards 60 and 62): dashed, on
 * the card's colour, with its state's colour in its border and its word.
 * A trial cell whose column has no report takes the stale colour, as
 * artboard 62 draws it.
 */
function trialChipClass(word: string): string {
  return `${chipClass(word === "no report" ? "stale" : word)} cs-trial`;
}

/** A state's chip: its word, in its colour, or dashed for a cell of a rule in trial. */
export function StateChip({
  word,
  trial = false,
}: {
  readonly word: string;
  readonly trial?: boolean;
}) {
  return <span className={trial ? trialChipClass(word) : chipClass(word)}>{word}</span>;
}

/** A state as the matrix and the legends draw it: "–" as a dash, and any other word as its chip. */
export function StateMark({
  word,
  trial = false,
}: {
  readonly word: string;
  readonly trial?: boolean;
}) {
  if (word === "–") return <span className="cs-dash">–</span>;
  return <StateChip word={word} trial={trial} />;
}

/** The tag beside the name of a rule in trial. */
export function TrialTag() {
  return <span className="cs-tag-trial">trial</span>;
}

/** Returns the hash of a repository's page, with `rule` selected when given. */
export function repositoryHash(name: string, rule: string | null = null): string {
  const search = rule === null ? "" : `?rule=${encodeURIComponent(rule)}`;
  return placeHash({ page: "repository", name }, search);
}

/** A link to a repository's page, in the mono face. */
export function RepositoryLink({
  name,
  rule = null,
}: {
  readonly name: string;
  readonly rule?: string | null;
}) {
  return (
    <a className="cs-mono" href={repositoryHash(name, rule)}>
      {name}
    </a>
  );
}

/**
 * Returns the address of the GitHub Actions run a page names for a column:
 * the newest run when it uploaded no report, or the run that made the
 * report; null for a report from no CI run.
 */
export function runUrl(column: RepositoryColumn | undefined): string | null {
  return column === undefined ? null : (namedRun(column)?.url ?? null);
}

/**
 * A link that leaves the page, such as to a CI run. It opens in a new tab,
 * which a host that frames the page without popups refuses, so the page
 * itself never navigates away.
 */
export function OutLink({
  href,
  className,
  children,
}: {
  readonly href: string;
  readonly className?: string;
  readonly children: ReactNode;
}) {
  return (
    <a
      className={className === undefined ? "cs-ext" : `${className} cs-ext`}
      href={href}
      target="_blank"
      rel="noreferrer"
    >
      {children}
    </a>
  );
}

/** The run a page names for a column, as a link when it is a CI run. */
export function RunLink({
  column,
  label,
  className,
}: {
  readonly column: RepositoryColumn | undefined;
  readonly label: string;
  readonly className?: string;
}) {
  const href = runUrl(column);
  if (href === null) return <span className={className}>{label}</span>;
  return (
    <OutLink href={href} {...(className === undefined ? {} : { className })}>
      {label}
    </OutLink>
  );
}

/**
 * The bar and the sentence under a headline of a page with trew's reports
 * (the own-colour mockup): every counted check by what it means for green,
 * and with `chip`, a green chip before the sentence once nothing keeps the
 * page from green.
 */
export function GreenLine({
  green,
  chip = false,
}: {
  readonly green: GreenView;
  readonly chip?: boolean;
}) {
  return (
    <div className="cs-green">
      <div className="cs-bar" role="img" aria-label={green.spoken}>
        {green.bar.map((segment) => (
          <span
            key={segment.kind}
            className={`cs-bar-part cs-bar-${segment.kind}`}
            style={{ flexGrow: segment.count }}
          />
        ))}
      </div>
      <div className="cs-cap">
        {chip && green.state === "green" ? (
          <>
            <span className="cs-chip cs-state cs-current">green</span>{" "}
          </>
        ) : null}
        {green.sentence}
      </div>
    </div>
  );
}
