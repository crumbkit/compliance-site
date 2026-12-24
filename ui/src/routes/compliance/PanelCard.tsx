// The card that a cell of the matrix opens beside it: the repository, the
// row, the cell's state with how many of the row's rules decide it, and one
// entry for each rule.
import type { CellState } from "@crumbkit/compliance-headless/document";
import type { ReactNode } from "react";
import { StateMark } from "./parts.tsx";

/** The verb of a cell's summary, by its state and how many members decide it. */
function decides(state: CellState, count: number): string {
  const one = count === 1;
  switch (state) {
    case "failing":
      return one ? "fails" : "fail";
    case "stale":
      return one ? "is stale" : "are stale";
    case "not_readable":
      return "cannot be read";
    case "opted_out":
      return one ? "is opted out" : "are opted out";
    default:
      return one ? "is current" : "are current";
  }
}

/** The line beside the panel's chip, such as "1 of 2 members that reach flare fails". */
export function summaryLine(
  written: boolean,
  reaching: number,
  deciding: number,
  short: string,
  state: CellState,
): string {
  if (written)
    return `${reaching} written ${reaching === 1 ? "rule reaches" : "rules reach"} ${short}`;
  if (deciding === reaching) {
    const who = reaching === 1 ? "The one member" : `All ${reaching} members`;
    return `${who} that reach ${short} ${decides(state, reaching)}`;
  }
  return `${deciding} of ${reaching} members that reach ${short} ${decides(state, deciding)}`;
}

/** The card, with a button that closes it. */
export function PanelCard({
  title,
  repository,
  word,
  summary,
  onClose,
  children,
}: {
  readonly title: string;
  readonly repository: string;
  /** The word of the cell's state. */
  readonly word: string;
  readonly summary: string;
  readonly onClose: () => void;
  readonly children: ReactNode;
}) {
  return (
    <section className="cs-card cs-panel" aria-label={`${title} for ${repository}`}>
      <div className="cs-head cs-top-align">
        <div>
          <div className="cs-cap cs-mono">{repository}</div>
          <h2 className="cs-h2">{title}</h2>
        </div>
        <button type="button" className="cs-btn cs-x" aria-label="Close" onClick={onClose}>
          ×
        </button>
      </div>
      <div className="cs-row">
        <StateMark word={word} />
        <span className="cs-cap">{summary}</span>
      </div>
      {children}
    </section>
  );
}
