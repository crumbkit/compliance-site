// One row of the matrix of rules and checks: its name, its checker and its
// cell in each shown repository. A cell of a joined row or of a row that the
// config names itself opens the panel; any other links to its rule on the
// repository's page.
import type { ComplianceDocument } from "@crumbkit/compliance-headless/document";
import type { MatrixRow } from "@crumbkit/compliance-headless/matrix";
import { shortName } from "@crumbkit/compliance-headless/words";
import { useId } from "react";
import { chipClass, repositoryHash, StateChip, StateMark, TrialTag } from "./parts.tsx";

/** The cell the group panel shows: its row's key and its column's index. */
export interface PanelPlace {
  readonly key: string;
  readonly index: number;
}

/** Returns the path of the document row a matrix row's cell in `column` comes from, which the cell's link selects. */
function cellRule(row: MatrixRow, name: string): string {
  if (row.rows.length === 1) return row.rows[0]?.id ?? row.id;
  const own = row.id.replace("<repo>", shortName(name));
  return row.rows.find((each) => each.id === own)?.id ?? row.rows[0]?.id ?? row.id;
}

/** Returns the code of a cell its readable report refused, such as a checker's failure, or null. */
function refusalCode(row: MatrixRow, index: number, name: string): string | null {
  if (row.joined !== null) return null;
  const own = row.rows.find((each) => each.id === cellRule(row, name));
  const cell = own?.cells[index];
  if (cell === undefined || cell.state !== "not_readable") return null;
  return cell.code;
}

/** What every line of the matrix is given. */
export interface LineProps {
  readonly document: ComplianceDocument;
  /** Whether the document draws groups as rows, which artboards 66 to 74 draw; otherwise signed artboard 54. */
  readonly grouped: boolean;
  /** The repositories the reader added on this visit, whose cells are tinted. */
  readonly added: readonly string[];
  readonly columns: readonly number[];
  readonly panel: PanelPlace | null;
  readonly openPanel: (place: PanelPlace | null) => void;
}

/** A row's title, with a joined row's rule count and members under it, or the concern of a rule named by its id. */
function RowName({ row, panel }: { readonly row: MatrixRow; readonly panel: boolean }) {
  const ids = row.ids;
  const at = ids === null ? -1 : ids.indexOf(" · ");
  const count = ids === null || at === -1 ? ids : ids.slice(0, at);
  const names = ids === null || at === -1 ? null : ids.slice(at);
  return (
    <td className="cs-name">
      {row.name}
      {row.trial ? <TrialTag /> : null}
      {row.concern === null ? null : <span className="cs-ids">{row.concern}</span>}
      {ids === null ? null : (
        // A phone draws a written group's title alone (artboard 73).
        <span
          className={
            row.section === "written" && row.named === null ? "cs-ids cs-wide-only" : "cs-ids"
          }
        >
          {count}
          {panel ? ` · ${row.checker}` : <span className="cs-ids-names">{names}</span>}
        </span>
      )}
    </td>
  );
}

/**
 * A cell in a column with no report: a trial row's dashed chip, a grouped
 * page's "no report" chip (artboard 74), or the cell's word in grey on a
 * page without [matrix] (signed artboard 54).
 */
function NoReportCell({
  row,
  word,
  grouped,
}: {
  readonly row: MatrixRow;
  readonly word: string;
  readonly grouped: boolean;
}) {
  if (row.trial) return <StateChip word={word} trial />;
  if (grouped) return <span className={chipClass("stale")}>no report</span>;
  return <span className="cs-cap">{word}</span>;
}

/** One row of the matrix, with a cell for each shown repository. */
export function MatrixLine({
  document,
  grouped,
  added,
  row,
  columns,
  panel,
  openPanel,
}: LineProps & { readonly row: MatrixRow }) {
  const suite = row.section === "suite";
  const wide = columns.length <= 2;
  const tips = useId();
  return (
    <tr>
      <RowName row={row} panel={panel !== null} />
      {panel !== null ? null : (
        <td className="cs-kind">
          {/* A suite's checker is its pattern, set in mono; a group's
              "suite, written" is words, in the column's plain face. */}
          {suite && row.joined === null ? (
            <span className="cs-mono" style={{ fontSize: 12 }}>
              {row.checker}
            </span>
          ) : (
            row.checker
          )}
        </td>
      )}
      {columns.map((index) => {
        const cell = row.cells[index];
        const column = document.repositories[index];
        if (cell === undefined || column === undefined) return <td key={index} className="cs-r" />;
        // A column added on this visit keeps its tint down every cell (artboard 68).
        const r = added.includes(column.name) ? "cs-r cs-added" : "cs-r";
        if (cell.state === "absent") {
          return (
            <td key={cell.repository} className={`${r} cs-dash`} title={cell.title ?? undefined}>
              <span aria-hidden="true">{cell.word}</span>
              <span className="cs-visually-hidden">{cell.spoken}</span>
            </td>
          );
        }
        if (column.report === "no_report" || column.report === "invalid_report") {
          return (
            <td key={cell.repository} className={r}>
              <NoReportCell row={row} word={cell.word} grouped={grouped} />
            </td>
          );
        }
        const valueSpans = (values: MatrixRow["cells"][number]["values"], className: string) =>
          values.map((value) => (
            <span
              key={value.text}
              className={value.bad ? `cs-cap cs-bad ${className}` : `cs-cap ${className}`}
              aria-hidden="true"
            >
              {value.text}
            </span>
          ));
        // Two columns leave room for every member's value, except on a phone,
        // which keeps the one value artboard 73 shows.
        const shown = wide ? (
          <>
            {valueSpans(cell.wide, "cs-vals-wide")}
            {valueSpans(cell.values, "cs-vals-narrow")}
          </>
        ) : (
          valueSpans(cell.values, "")
        );
        if (row.joined !== null || row.named !== null) {
          const selected = panel?.key === row.key && panel.index === index;
          return (
            <td key={cell.repository} className={selected ? `${r} cs-sel` : r}>
              <button
                type="button"
                className="cs-plain cs-cellbtn"
                aria-label={cell.spoken}
                aria-pressed={selected}
                onClick={() => openPanel(selected ? null : { key: row.key, index })}
              >
                <StateMark word={cell.word} />
              </button>
              {shown}
            </td>
          );
        }
        const refused = refusalCode(row, index, column.name);
        const tip = cell.tip;
        const tipId = `${tips}-${index}`;
        return (
          <td key={cell.repository} className={tip === null ? r : `${r} cs-tipc`}>
            <a
              href={repositoryHash(column.name, cellRule(row, column.name))}
              aria-label={refused === null ? cell.spoken : `${cell.spoken}, ${refused}`}
              aria-describedby={tip === null ? undefined : tipId}
            >
              <StateMark word={cell.word} trial={row.trial} />
            </a>
            {tip === null ? null : (
              // Hovering the cell or focusing its link shows the reason (the opted-out mockup).
              <span className="cs-tip" role="tooltip" id={tipId}>
                <b>{tip.title}</b>
                {tip.text}
                {tip.source === null ? null : <span className="cs-src">{tip.source}</span>}
              </span>
            )}
            {refused === null ? null : (
              <span className="cs-cap cs-mono" aria-hidden="true">
                {refused}
              </span>
            )}
            {shown}
          </td>
        );
      })}
    </tr>
  );
}
