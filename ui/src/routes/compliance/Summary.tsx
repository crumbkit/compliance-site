// The parts of the Compliance page that a compliance-site/config/v2 file
// adds (the signed roll-up mockup): the heading with when and from what the
// page was built, the statement of what it covers and leaves out, the four
// roll-ups with their key, and the bar that names the count the matrix is
// narrowed to. The headless summary supplies every word, and each of them is
// drawn as text.
import type {
  RollUpChoice,
  RollUpRows,
  SummaryCard,
  SummaryCount,
  SummaryLine,
  SummaryView,
} from "@crumbkit/compliance-headless/summary";
import { COUNT_STATES, type CountState } from "@crumbkit/compliance-headless/summary";
import { Fragment, type Ref } from "react";
import { PhraseText, repositoryHash } from "./parts.tsx";

/** The colour of each count's chip, as the matrix colours the state. */
const CHIPS: Readonly<Record<CountState, string>> = {
  compliant: "cs-chip cs-count cs-current",
  failing: "cs-chip cs-count cs-failing",
  stale: "cs-chip cs-count cs-stale",
  opted_out: "cs-chip cs-count cs-declared",
};

/** The colour of a repository's state chip beside its name. */
const LINE_CHIPS: Readonly<Record<CountState, string>> = {
  compliant: "cs-current",
  failing: "cs-failing",
  stale: "cs-stale",
  opted_out: "cs-declared",
};

/** Returns the address of the matrix narrowed to a count. */
export type CountHash = (choice: RollUpChoice) => string;

/** The page's heading, with when it was built and from what. */
export function SummaryHeader({ summary }: { readonly summary: SummaryView }) {
  return (
    <>
      <h1>{summary.heading}</h1>
      <div className="cs-sub">
        <PhraseText phrase={summary.built} />
      </div>
    </>
  );
}

/** Repositories' names as a sentence joins them, each in bold. */
function BoldNames({ names }: { readonly names: readonly string[] }) {
  const joins = names.map((_, at) => (at === names.length - 1 ? " and " : ", "));
  return names.map((name, at) => (
    <Fragment key={name}>
      {at === 0 ? null : joins[at]}
      <b>{name}</b>
    </Fragment>
  ));
}

/** What the page covers, and the repositories it leaves out: each named one with its reason, then how many are private. */
export function Coverage({ summary }: { readonly summary: SummaryView }) {
  return (
    <section className="cs-card" aria-labelledby="covers-heading">
      <h2 className="cs-lab" id="covers-heading">
        What this page covers
      </h2>
      <div>{summary.covers}</div>
      {summary.leftOutLabel === null ? null : (
        <details className="cs-left-out">
          <summary>{summary.leftOutLabel}</summary>
          <ul>
            {summary.leftOut.map((item) => (
              <li key={item.repositories.join(" ")}>
                <BoldNames names={item.repositories} />: {item.reason}
              </li>
            ))}
            {summary.leftOutPrivate === null ? null : <li>{summary.leftOutPrivate}</li>}
          </ul>
        </details>
      )}
    </section>
  );
}

/** One count: a link to the rows and repositories it stands for, or a muted 0. */
function Count({ count, href }: { readonly count: SummaryCount; readonly href: string }) {
  if (count.count === 0) return <span className="cs-chip cs-count cs-zero">{count.word}</span>;
  return (
    <a className={CHIPS[count.state]} href={href} aria-label={count.spoken}>
      {count.word}
    </a>
  );
}

/** A link to a repository's page, whose name a narrow column breaks after its owner. */
function RepositoryName({ name }: { readonly name: string }) {
  const at = name.indexOf("/") + 1;
  return (
    <a href={repositoryHash(name)}>
      {name.slice(0, at)}
      <wbr />
      {name.slice(at)}
    </a>
  );
}

/** One line of a card: its counts, or the sentence it has in their place. */
function Line({
  card,
  line,
  hash,
}: {
  readonly card: SummaryCard;
  readonly line: SummaryLine;
  readonly hash: CountHash;
}) {
  return (
    <tr>
      <th scope="row">
        {card.by === "repository" ? <RepositoryName name={line.name} /> : line.name}
        {line.chip === null ? null : (
          <span className={`cs-chip cs-line-chip ${LINE_CHIPS[line.chip.state]}`}>
            {line.chip.word}
          </span>
        )}
        {line.detail === null ? null : <span className="cs-who">{line.detail}</span>}
      </th>
      {line.counts === null ? (
        <td
          colSpan={COUNT_STATES.length}
          className={line.lead === undefined ? "cs-cap" : undefined}
        >
          <b>{line.lead ?? "Not measured."}</b> {line.reason}
        </td>
      ) : (
        line.counts.map((count) => (
          <td key={count.state} className="cs-n">
            <Count count={count} href={hash({ by: card.by, line: line.key, state: count.state })} />
          </td>
        ))
      )}
    </tr>
  );
}

/** One roll-up. */
function Card({ card, hash }: { readonly card: SummaryCard; readonly hash: CountHash }) {
  const id = `rollup-${card.by}`;
  return (
    <section className="cs-card" aria-labelledby={id}>
      <h3 id={id}>{card.heading}</h3>
      <table className="cs-sum">
        <thead>
          <tr>
            <th scope="col">{card.nameHeading}</th>
            {card.countHeadings.map((heading) => (
              <th key={heading} scope="col" className="cs-n">
                {heading}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {card.lines.map((line) => (
            <Line key={line.key} card={card} line={line} hash={hash} />
          ))}
        </tbody>
      </table>
      {card.captions.map((caption) => (
        <div key={caption} className="cs-cap">
          {caption}
        </div>
      ))}
    </section>
  );
}

/** The four roll-ups, under the note on what they count and the key to their colours. */
export function Summary({
  summary,
  hash,
}: {
  readonly summary: SummaryView;
  readonly hash: CountHash;
}) {
  return (
    <>
      <div className="cs-cap">{summary.tilesNote}</div>
      <h2 className="cs-lab">Summary</h2>
      <dl className="cs-legend">
        {summary.legend.map((entry) => (
          <div key={entry.state} className="cs-legend-entry">
            <dt>
              <span className={CHIPS[entry.state]}>n</span>
            </dt>
            <dd className="cs-legend-meaning">{entry.meaning}</dd>
          </div>
        ))}
      </dl>
      {summary.unreported === null ? null : <div className="cs-cap">{summary.unreported}</div>}
      <div className="cs-cols2 cs-rollups">
        {summary.cards.map((card) => (
          <Card key={card.by} card={card} hash={hash} />
        ))}
      </div>
    </>
  );
}

/** The heading over the matrix, which takes the focus when a count narrows it, and the bar that names the count. */
export function RowsHeading({
  rows,
  heading,
  onClear,
}: {
  readonly rows: RollUpRows | null;
  readonly heading: Ref<HTMLHeadingElement>;
  readonly onClear: () => void;
}) {
  return (
    <>
      <h2 className="cs-lab" ref={heading} tabIndex={-1}>
        Rules
      </h2>
      {rows === null ? null : (
        <div className="cs-filter" role="status">
          <span className="cs-filter-text">
            <b>{rows.title}</b>: {rows.text}
          </span>
          <button type="button" className="cs-btn" onClick={onClear}>
            Show all rows
          </button>
        </div>
      )}
    </>
  );
}
