// The section of the matrix that says which version of each standard a
// repository pins: one row per standard, with the newest version under its
// name. A chip is green for the newest rules and grey for older ones or an
// unknown age, because a pin has no state.
import { UNUSED } from "@crumbkit/compliance-headless/matrix";
import { type PinCell, pinRows } from "@crumbkit/compliance-headless/pins";
import type { LineProps } from "./MatrixLine.tsx";
import { PinMark } from "./PinMark.tsx";

/** What one repository pins of a standard: every version, a dash, or that its report does not say. */
function Pins({ cell, name }: { readonly cell: PinCell; readonly name: string }) {
  if (cell.pins === null) return <span className="cs-cap">not in report</span>;
  if (cell.pins.length === 0) {
    return (
      <span className="cs-dash" title={UNUSED}>
        <span aria-hidden="true">–</span>
        <span className="cs-visually-hidden">
          {cell.repository}, {name}: not used
        </span>
      </span>
    );
  }
  return cell.pins.map((pin) => (
    <div key={`${pin.word} ${pin.caption}`}>
      <PinMark word={pin.word} newest={pin.newest} />
      <span className="cs-cap">{pin.caption}</span>
    </div>
  ));
}

/** The section, or nothing when no shown repository pins a standard. */
export function PinRows({
  document,
  added,
  columns,
  panel,
  span,
}: LineProps & {
  /** How many columns the table has. */
  readonly span: number;
}) {
  const rows = pinRows(document, columns);
  if (rows.length === 0) return null;
  return (
    <>
      <tr className="cs-grp">
        <td colSpan={span}>
          <span className="cs-wide-only">Standards each repository pins</span>
          <span className="cs-narrow-only">Pinned standards</span>
        </td>
      </tr>
      {rows.map((row) => (
        <tr key={row.key}>
          <td className="cs-name">
            {row.name}
            <span className="cs-ids">
              <span className="cs-wide-only">{row.before}</span>
              {row.newest}
              <span className="cs-wide-only">{row.after}</span>
            </span>
          </td>
          {panel === null ? <td className="cs-kind">{row.checker}</td> : null}
          {columns.map((index) => {
            const cell = row.cells[index];
            if (cell === undefined) return null;
            const tint = added.includes(cell.repository) ? " cs-added" : "";
            return (
              <td key={cell.repository} className={`cs-r${tint}`}>
                <Pins cell={cell} name={row.name} />
              </td>
            );
          })}
        </tr>
      ))}
    </>
  );
}
