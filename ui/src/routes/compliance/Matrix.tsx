// The matrix of rules and checks by repository (artboards 66 to 74): the
// organisation over its repositories' columns, each column's remove menu,
// one row per rule, suite or joined group with each repository's own value
// under its chip, a line for each hidden category, and the trial rows of
// signed artboard 60. The versions of the standards that the repositories
// pin come before the written rules.
import { captionKey } from "@crumbkit/compliance-headless/compliance";
import type { ComplianceDocument } from "@crumbkit/compliance-headless/document";
import { type MatrixRow, matrixHeading } from "@crumbkit/compliance-headless/matrix";
import { unknownPins } from "@crumbkit/compliance-headless/pins";
import {
  type Category,
  type MatrixLayout,
  sharedHeading,
} from "@crumbkit/compliance-headless/shown";
import type { useCompliance } from "@crumbkit/compliance-react/useCompliance";
import { counted } from "@crumbkit/ui/a11y";
import { Fragment, useState } from "react";
import { type Filters, shownRows, shownTrialRows } from "./filters.ts";
import { MatrixHead } from "./MatrixHead.tsx";
import { MatrixLine, type PanelPlace } from "./MatrixLine.tsx";
import { PinRows } from "./PinRows.tsx";
import { StateMark } from "./parts.tsx";
import type { StoredView } from "./stored.ts";
import { TrialSection } from "./TrialSection.tsx";

export type { PanelPlace };

/** Each section's heading, and its shorter form at phone width (artboard 73). */
const HEADINGS: Readonly<Record<string, { long: string; short: string }>> = {
  measured: { long: "Rules measured on each check", short: "Measured" },
  zero: { long: "Zero rules, read from a suite's newest run", short: "Zero rules" },
  suite: { long: "Suites, from each newest clean full run", short: "Suites" },
  written: { long: "Written rules, judged by a review or a CI job", short: "Written" },
  grouped: { long: "Written rules, one row per group", short: "Written" },
};

/** The consecutive columns of one organisation, which share one header. */
interface OrgRun {
  readonly owner: string;
  readonly count: number;
}

/** Returns the runs of consecutive shown columns that share an owner. */
function orgRuns(document: ComplianceDocument, columns: readonly number[]): OrgRun[] {
  const runs: { owner: string; count: number }[] = [];
  for (const index of columns) {
    const name = document.repositories[index]?.name ?? "";
    const owner = name.includes("/") ? (name.split("/")[0] ?? "") : "";
    const last = runs.at(-1);
    if (last !== undefined && last.owner === owner) last.count += 1;
    else runs.push({ owner, count: 1 });
  }
  return runs;
}

/**
 * Returns the class that sizes a grouped matrix's repository columns: 150 px
 * for two (artboard 69), 110 px for three (artboard 74), 90 px for eight or
 * more (artboard 68), and otherwise 96 px (artboard 66).
 */
function columnWidth(count: number): string {
  if (count <= 2) return "cs-cols-wide";
  if (count === 3) return "cs-cols-mid";
  if (count >= 8) return "cs-cols-narrow";
  return "";
}

/** Over a page without [matrix]: what sits under each column's name (signed artboard 54). */
const PLAIN_CAPTION =
  "Under each name: the age of its newest report at the snapshot. Under a suite's state: run age · commits since.";

/** A section's heading row, with the button that hides its category. */
function SectionHeading({
  heading,
  span,
  onHide,
}: {
  readonly heading: { long: string; short: string };
  readonly span: number;
  readonly onHide: () => void;
}) {
  return (
    <tr className="cs-grp">
      <td colSpan={span}>
        <span className="cs-row cs-between cs-nowrap">
          <span>
            <span className="cs-wide-only">{heading.long}</span>
            <span className="cs-narrow-only">{heading.short}</span>
          </span>
          <button type="button" className="cs-btn cs-inline cs-hide" onClick={onHide}>
            Hide
          </button>
        </span>
      </td>
    </tr>
  );
}

/** The matrix card. */
export function MatrixCard({
  document,
  page,
  layout,
  columns,
  filters,
  stored,
  panel,
  openPanel,
  dim,
  narrowed,
}: {
  readonly document: ComplianceDocument;
  readonly page: ReturnType<typeof useCompliance>;
  readonly layout: MatrixLayout;
  readonly columns: readonly number[];
  readonly filters: Filters;
  readonly stored: StoredView;
  readonly panel: PanelPlace | null;
  readonly openPanel: (place: PanelPlace | null) => void;
  readonly dim: boolean;
  /** Whether a count of the summary narrows the matrix, whose written rows are then drawn without their button. */
  readonly narrowed: boolean;
}) {
  const view = page.view;
  const key = captionKey(view);
  const [menu, setMenu] = useState<string | null>(null);
  const span = columns.length + (panel === null ? 2 : 1);
  const grouped = (document.joined ?? []).length > 0;
  const line = { document, grouped, added: stored.added, columns, panel, openPanel };
  const writtenJoined = view.written.rows.some((row) => row.joined !== null);
  const writtenOpen = writtenJoined || view.written.rows.some((row) => row.named !== null);
  // A pin has no state, so a filter that keeps the rows in one state keeps no pin.
  const pinned =
    !narrowed &&
    view.show !== "not_current" &&
    (filters.tile === "all" || filters.tile === "no_report");
  const unknown = pinned ? unknownPins(document, columns) : null;
  const trial = view.trial;
  const hiddenLine = (category: Category) => {
    const hidden = layout.hidden.find((each) => each.category === category);
    if (hidden === undefined) return null;
    return (
      <tr key={`hidden ${category}`} className="cs-hid">
        <td colSpan={span} className="cs-hid-cell">
          <span className="cs-row cs-between cs-nowrap">
            <span>{hidden.text}</span>
            <button
              type="button"
              className="cs-btn cs-inline"
              onClick={() => stored.toggle(category)}
            >
              Show
            </button>
          </span>
        </td>
      </tr>
    );
  };
  const section = (key: "measured" | "zero" | "suite") => {
    const found = layout.sections.find((each) => each.key === key);
    const rows = found === undefined ? [] : shownRows(found.rows, filters, columns);
    if (found === undefined || rows.length === 0) return null;
    return (
      <Fragment key={key}>
        <SectionHeading
          heading={heading(key)}
          span={span}
          onHide={() => stored.toggle(found.category)}
        />
        {rows.map((row) => (
          <MatrixLine key={row.key} row={row} {...line} />
        ))}
      </Fragment>
    );
  };
  // A page without [matrix] keeps signed artboard 54's section headings.
  const heading = (key: string) => {
    const own = HEADINGS[key] ?? { long: key, short: key };
    const plain =
      key === "written"
        ? view.written.heading
        : view.sections.find((each) => each.key === key)?.heading;
    return grouped || plain === undefined ? own : { ...own, long: plain };
  };
  const orgs = orgRuns(document, columns);
  const writtenSection = layout.sections.find((each) => each.key === "written");
  const written =
    writtenSection === undefined ? [] : shownRows(writtenSection.rows, filters, columns);
  const drawnTrial = (rows: readonly MatrixRow[]) =>
    shownTrialRows(
      rows.filter((row) => layout.trial.includes(row)),
      filters,
    );
  const trialRows = trial === null ? [] : drawnTrial(trial.rows);
  const trialWritten = trial === null ? [] : drawnTrial(trial.written.rows);
  const degraded = columns.flatMap((index) => {
    const column = document.repositories[index];
    return column !== undefined &&
      (column.report === "no_report" || column.report === "invalid_report")
      ? [column]
      : [];
  });
  const stays = stored.kept ? "for your next visit" : "for this visit";
  const phoneShared = grouped && layout.sharing && filters.rows === "shared" && !narrowed;
  const left = layout.single.length;
  return (
    <section className={dim ? "cs-card cs-dim" : "cs-card"} aria-labelledby="matrix-heading">
      <div className="cs-head">
        <h2 className="cs-lab" id="matrix-heading">
          <span className="cs-wide-only">{matrixHeading(columns.length)}</span>
          <span className="cs-narrow-only">
            By repository ·{" "}
            {phoneShared
              ? sharedHeading(layout)
              : counted(columns.length, "repository", "repositories")}
          </span>
        </h2>
        {grouped && layout.caption === "" ? null : (
          // A phone names the shared rows in the heading instead (artboard 73).
          <span className={grouped ? "cs-cap cs-wide-only" : "cs-cap"}>
            {grouped
              ? layout.caption
              : [PLAIN_CAPTION, view.unreported].filter((each) => each !== null).join(" ")}
          </span>
        )}
      </div>
      {unknown === null ? null : <div className="cs-cap">{unknown}</div>}
      <div className="cs-scroll">
        <table className={grouped ? `cs-mx cs-grouped ${columnWidth(columns.length)}` : "cs-mx"}>
          <thead>
            {orgs.some((run) => run.owner !== "") ? (
              <tr className="cs-orgs">
                <td />
                {/* The Checker column's place, which a phone drops with the column. */}
                {panel === null ? <td className="cs-kind" /> : null}
                {orgs.map((run, at) => (
                  <td
                    // biome-ignore lint/suspicious/noArrayIndexKey: an owner's runs are told apart by their place.
                    key={`${run.owner} ${at}`}
                    className="cs-org"
                    colSpan={run.count}
                  >
                    {run.owner === "" ? null : <span>{run.owner}</span>}
                  </td>
                ))}
              </tr>
            ) : null}
            <MatrixHead
              document={document}
              view={view}
              columns={columns}
              grouped={grouped}
              stored={stored}
              panel={panel}
              openPanel={openPanel}
              menu={menu}
              setMenu={setMenu}
            />
          </thead>
          <tbody>
            {section("measured")}
            {section("zero")}
            {hiddenLine("measured")}
            {section("suite")}
            {hiddenLine("suites")}
            {pinned ? <PinRows span={span} {...line} /> : null}
            {written.length === 0 || !writtenOpen ? null : (
              <>
                <SectionHeading
                  heading={HEADINGS.grouped ?? { long: "", short: "" }}
                  span={span}
                  onHide={() => stored.toggle("written")}
                />
                {written.map((row) => (
                  <MatrixLine key={row.key} row={row} {...line} />
                ))}
              </>
            )}
            {written.length === 0 || writtenOpen ? null : (
              <>
                <SectionHeading
                  heading={heading("written")}
                  span={span}
                  onHide={() => stored.toggle("written")}
                />
                {narrowed ? null : (
                  <tr>
                    <td className="cs-name" colSpan={panel === null ? 2 : 1}>
                      <button className="cs-ghost" {...page.getWrittenToggleProps()}>
                        {page.writtenOpen
                          ? `Hide the ${counted(written.length, "written rule")} ▾`
                          : `Show ${counted(written.length, "written rule")} ▸`}
                      </button>
                    </td>
                    <td colSpan={columns.length} className="cs-cap">
                      {view.written.note}
                    </td>
                  </tr>
                )}
              </>
            )}
            {hiddenLine("written")}
          </tbody>
          {written.length === 0 || writtenOpen ? null : (
            <tbody {...(narrowed ? {} : page.getWrittenRegionProps())}>
              {written.map((row) => (
                <MatrixLine key={row.key} row={row} {...line} />
              ))}
            </tbody>
          )}
          {trial === null ? null : (
            <TrialSection
              trial={trial}
              rows={trialRows}
              written={trialWritten}
              span={span}
              nameSpan={panel === null ? 2 : 1}
              columns={columns.length}
              page={page}
              line={(row) => <MatrixLine key={row.key} row={row} {...line} />}
              grouped={grouped}
            />
          )}
          {layout.hidden.some((each) => each.category === "trial") ? (
            <tbody>{hiddenLine("trial")}</tbody>
          ) : null}
        </table>
      </div>
      {key.length === 0 ? null : (
        <dl className="cs-key" aria-label="What a failing caption says">
          {key.map((entry) => (
            <div key={entry.caption}>
              <dt>{entry.caption}</dt>
              <dd>{entry.meaning}</dd>
            </div>
          ))}
        </dl>
      )}
      {view.legend === null ? null : (
        // biome-ignore lint/a11y/useSemanticElements: a group names the key's three lists, and no element does that.
        <div className="cs-key-groups" role="group" aria-label="What each state means">
          {view.legend.map((group) => (
            <div key={group.heading} className="cs-key-group">
              <div className="cs-key-heading">{group.heading}</div>
              <dl className="cs-key cs-states" aria-label={group.heading}>
                {group.keys.map((entry) => (
                  <div key={entry.word}>
                    <dt>
                      <StateMark word={entry.word} />
                    </dt>
                    <dd>{entry.meaning}</dd>
                  </div>
                ))}
              </dl>
            </div>
          ))}
        </div>
      )}
      {(grouped ? degraded : []).map((column) => (
        <div key={column.name} className="cs-cap">
          <span className="cs-mono">{column.name}</span>
          {column.report === "invalid_report" ? (
            <>
              : the newest report could not be read (<span className="cs-mono">{column.code}</span>
              {column.field === null ? null : (
                <>
                  {" "}
                  at <span className="cs-mono">{column.field}</span>
                </>
              )}
              ).{column.field === "$type" && column.message !== null ? ` ${column.message}` : ""}
            </>
          ) : (
            ": no report was found for it."
          )}{" "}
          It stays on this page {stays} until you remove it.
        </div>
      ))}
      {grouped && left > 0 ? (
        <div className="cs-cap cs-narrow-only">
          {counted(left, "row")} {left === 1 ? "reaches" : "reach"} only one of them. All rules
          shows them.
        </div>
      ) : null}
      {grouped ? (
        <div className="cs-cap cs-wide-only">
          Under a version rule: the pinned version. Under a budget: used / limit. Under a suite: age
          of its newest clean run, and the commits since.
          {writtenJoined
            ? " A written cell counts the group's rules that reach the repository."
            : ""}
        </div>
      ) : null}
      <div className={grouped ? "cs-row cs-wide-only" : "cs-row"}>
        <span className="cs-cap">{view.staleNote}</span>
      </div>
    </section>
  );
}
