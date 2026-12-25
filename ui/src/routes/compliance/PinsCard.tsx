// The card of a repository's own page that lists the standards it pins, each
// with the newest version and how old the pin is.
import type { ComplianceDocument, RepositoryColumn } from "@crumbkit/compliance-headless/document";
import { pinLines } from "@crumbkit/compliance-headless/pins";
import { PinMark } from "./PinMark.tsx";

/** The card, or nothing when the report names no pinned standard. */
export function PinsCard({
  document,
  column,
}: {
  readonly document: ComplianceDocument;
  readonly column: RepositoryColumn;
}) {
  const lines = pinLines(document, column);
  if (lines.length === 0) return null;
  return (
    <section className="cs-card" aria-labelledby="pins-heading">
      <div className="cs-head">
        <h2 className="cs-lab" id="pins-heading">
          Standards it pins · {lines.length}
        </h2>
        <span className="cs-cap">From the adoption maps at the reported commit</span>
      </div>
      <table className="cs-stack">
        <thead>
          <tr>
            <th scope="col">Standard</th>
            <th scope="col">Pinned</th>
            <th scope="col">Newest</th>
            <th scope="col" style={{ width: 110 }}>
              Age
            </th>
          </tr>
        </thead>
        <tbody>
          {lines.map((line) => (
            <tr key={line.key}>
              <td>{line.standard}</td>
              <td className="cs-cap cs-mono">
                <span className="cs-narrow-only">pinned </span>
                {line.pinned}
              </td>
              <td className="cs-cap cs-mono">
                <span className="cs-narrow-only">newest </span>
                {line.newest}
              </td>
              <td className="cs-st">
                <PinMark {...line.age} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
