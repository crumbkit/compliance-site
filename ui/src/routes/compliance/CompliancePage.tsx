// The Compliance page of the site (signed artboard 54, the snapshot of
// artboard 46): the headline, the Show and Group filters, the count tiles
// that narrow the matrix, the matrix of rules and checks by repository, and
// the lists of failing checks, repositories without a current report and
// stale checks. A document with trial rows (signed artboards 60 and 62) adds
// the trial note, the In trial tile, the In trial section of the matrix, the
// Trial list and the roll-up of the groups that hold a trial member. A
// failing pattern, tree, exists or contains rule's caption and the key under
// the matrix that explains it follow artboard 72. The matrix, the live
// controls that add and remove repositories and hide categories, the
// shared-rules filter and the group panel follow artboards 66 to 74. A
// document with roll-ups adds the coverage statement, the four roll-ups and
// the bar over the matrix (the signed roll-up mockup). A page with trew's
// reports draws the bar and the sentence under the headline, and opted-out
// and n/a checks in their own blue (the signed own-colour mockup). The
// headless views supply every word.

import {
  type CheckItem,
  type ComplianceView,
  complianceAddress,
  type MissingItem,
  type Tile,
} from "@crumbkit/compliance-headless/compliance";
import type { ComplianceDocument } from "@crumbkit/compliance-headless/document";
import type { MatrixRow } from "@crumbkit/compliance-headless/matrix";
import { type MatrixLayout, matrixLayout } from "@crumbkit/compliance-headless/shown";
import { rollUpRows, summaryView } from "@crumbkit/compliance-headless/summary";
import type { TrialRollUp } from "@crumbkit/compliance-headless/trial";
import { commitSource, shortName } from "@crumbkit/compliance-headless/words";
import { useCompliance } from "@crumbkit/compliance-react/useCompliance";
import { counted } from "@crumbkit/ui/a11y";
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { joinSearch, placeHash, sharedSource } from "@/compliance-site/address";
import { AddRepository, Categories } from "./Controls.tsx";
import { GroupFilter, RowsFilter, ShowFilter } from "./FilterButtons.tsx";
import {
  chosenCount,
  type Filters,
  filtersAddress,
  groupsOf,
  NO_COUNT,
  shownColumns,
} from "./filters.ts";
import { GroupPanel } from "./GroupPanel.tsx";
import { MatrixCard, type PanelPlace } from "./Matrix.tsx";
import { GreenLine, PhraseText, RepositoryLink, RunLink, StateChip } from "./parts.tsx";
import { type CountHash, Coverage, RowsHeading, Summary, SummaryHeader } from "./Summary.tsx";
import { useStoredView } from "./stored.ts";

/** What every page of the site is given: the document and its page's query. */
export interface PageProps {
  readonly document: ComplianceDocument;
  readonly search: string;
  /** Moves to `search` on the same page, as a new history entry unless `replace` is set. */
  readonly navigate: (search: string, options?: { readonly replace?: boolean }) => void;
}

/** An item of the Failing or Stale list. */
function CheckLine({
  document,
  item,
  note = null,
}: {
  readonly document: ComplianceDocument;
  readonly item: CheckItem;
  readonly note?: string | null;
}) {
  const column = document.repositories.find((each) => each.name === item.repositories[0]);
  return (
    <div className="cs-item">
      <div>
        {item.repositories.map((name, at) => (
          <Fragment key={name}>
            {at === 0 ? null : ", "}
            <RepositoryLink name={name} rule={item.rule} />
          </Fragment>
        ))}{" "}
        · {item.name}
        <div className="cs-cap">
          <PhraseText phrase={item.phrase} />
          {note === null ? null : ` ${note}`}
        </div>
      </div>
      {item.run === null ? null : <RunLink column={column} label={item.run} className="cs-cap" />}
    </div>
  );
}

/**
 * Returns what a Failing item adds when the shared-rules matrix leaves out
 * the row of its rule, such as "This suite reaches only deadband, so the
 * matrix leaves it out." (artboard 69), or null.
 */
function leftOutNote(view: ComplianceView, layout: MatrixLayout, item: CheckItem): string | null {
  if (item.rule === null || layout.single.length === 0) return null;
  const rows = [...view.sections.flatMap((section) => section.rows), ...view.written.rows];
  const row = rows.find((each) => each.rows.some((own) => own.id === item.rule));
  const single = row === undefined ? undefined : layout.single.find((each) => each.key === row.key);
  if (row === undefined || single === undefined) return null;
  const what = row.section === "suite" ? "suite" : "rule";
  return `This ${what} reaches only ${shortName(single.repository)}, so the matrix leaves it out.`;
}

/** An item of the list of repositories without a current report. */
function MissingLine({
  document,
  item,
}: {
  readonly document: ComplianceDocument;
  readonly item: MissingItem;
}) {
  const column = document.repositories.find((each) => each.name === item.repository);
  return (
    <div className="cs-item">
      <div>
        <RepositoryLink name={item.repository} /> · {item.word}
        <div className="cs-cap">{item.detail}</div>
        {column?.report === "invalid_report" && column.code !== null ? (
          <div className="cs-cap cs-mono">{column.code}</div>
        ) : null}
      </div>
      {item.run === null ? null : <RunLink column={column} label={item.run} className="cs-cap" />}
    </div>
  );
}

/** The roll-up of the groups that hold a trial member, over the repositories the filters keep. */
function RollUpCard({
  document,
  rollUp,
  columns,
}: {
  readonly document: ComplianceDocument;
  readonly rollUp: TrialRollUp;
  readonly columns: readonly number[];
}) {
  return (
    <section className="cs-card" aria-labelledby="rollup-heading">
      <div className="cs-head">
        <h2 className="cs-lab" id="rollup-heading">
          {rollUp.heading}
        </h2>
        <span className="cs-cap">{rollUp.caption}</span>
      </div>
      <div className="cs-scroll">
        <table className="cs-mx">
          <thead>
            <tr>
              <th className="cs-name" scope="col">
                Group
              </th>
              {columns.map((index) => (
                <th key={index} className="cs-r" scope="col">
                  {document.repositories[index]?.name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rollUp.groups.map((group) => (
              <tr key={group.id}>
                <td className="cs-name">
                  {group.title}
                  <div className="cs-cap">{group.members}</div>
                </td>
                {columns.map((index) => {
                  const cell = group.cells[index];
                  if (cell === undefined) return <td key={index} className="cs-r" />;
                  return (
                    <td
                      key={cell.repository}
                      className={cell.kind === "absent" ? "cs-r cs-dash" : "cs-r"}
                    >
                      <span aria-hidden="true">
                        {cell.kind === "state" ? (
                          <StateChip word={cell.word} />
                        ) : (
                          <span className={cell.kind === "trial" ? "cs-cap" : undefined}>
                            {cell.word}
                          </span>
                        )}
                        {cell.caption === null ? null : (
                          <span className="cs-cap">{cell.caption}</span>
                        )}
                      </span>
                      <span className="cs-visually-hidden">{cell.spoken}</span>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="cs-cap">{rollUp.note}</div>
    </section>
  );
}

/** The Compliance page of `document`, with its filters in `search`. */
export function CompliancePage({ document, search, navigate }: PageProps) {
  const filters = filtersAddress.parse(search);
  const filtersSearch = filtersAddress.format(filters);
  const showSearch = complianceAddress.format(complianceAddress.parse(search));
  // The view's part of the query sits after the Show and the filters' parts,
  // and a change to any one part keeps the others.
  const stored = useStoredView(document, {
    search,
    navigate: (viewSearch, options) =>
      navigate(joinSearch(showSearch, filtersSearch, viewSearch), options),
  });
  // The Show choice and a count of the summary each say which rows the matrix
  // draws, so choosing one ends the other.
  const others = joinSearch(filtersAddress.format({ ...filters, ...NO_COUNT }), stored.address);
  const source = useMemo(() => sharedSource(search, others, navigate), [search, others, navigate]);
  // A page without [matrix] keeps signed artboard 54's Show and Group row.
  const grouped = (document.joined ?? []).length > 0;
  // The No report tile narrows only the matrix's columns; the headline, the
  // tiles and the lists count the repositories the reader chose.
  const counting = shownColumns(document, { ...filters, tile: "all" }, stored.removed);
  const page = useCompliance(document, source, counting);
  const view = page.view;
  const summary = summaryView(document, counting);
  const count = chosenCount(filters);
  const narrowed =
    count === null
      ? null
      : rollUpRows(
          document,
          [...view.sections.flatMap((section) => section.rows), ...view.written.rows],
          counting,
          count,
        );
  const columns = narrowed?.columns ?? shownColumns(document, filters, stored.removed);
  // A tile and the Rows choice also say which rows the matrix draws, so each
  // ends a count's filter, and a change of group keeps it.
  const change = (next: Partial<Filters>) => {
    const ends = next.tile !== undefined || next.rows !== undefined;
    const changed = { ...filters, ...(ends ? NO_COUNT : {}), ...next };
    navigate(joinSearch(showSearch, filtersAddress.format(changed), stored.address));
  };
  const countHash: CountHash = (choice) =>
    placeHash(
      { page: "compliance" },
      joinSearch(
        filtersAddress.format({ ...filtersAddress.parse(""), group: filters.group, ...choice }),
        stored.address,
      ),
    );
  // Pressing a count moves the reader to the rows it stands for; opening an
  // address that already names one leaves the page at its top.
  const rowsHeading = useRef<HTMLHeadingElement>(null);
  const countKey = narrowed === null || count === null ? null : JSON.stringify(count);
  const lastCount = useRef(countKey);
  useEffect(() => {
    if (countKey !== null && countKey !== lastCount.current) rowsHeading.current?.focus();
    lastCount.current = countKey;
  }, [countKey]);
  const [adding, setAdding] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const [panel, setPanel] = useState<PanelPlace | null>(null);
  const layout = matrixLayout(view, {
    columns,
    rows: filters.rows,
    hidden: stored.hidden,
    ...(narrowed === null ? {} : { only: narrowed.keeps }),
  });
  const shownNames = new Set(counting.map((index) => document.repositories[index]?.name));
  const keeps = (names: readonly string[]) => names.some((name) => shownNames.has(name));
  const groups = groupsOf(document);
  // An item that groups several repositories names only the shown ones.
  const shownOnly = (items: readonly CheckItem[]) =>
    items
      .filter((item) => keeps(item.repositories))
      .map((item) => ({
        ...item,
        repositories: item.repositories.filter((name) => shownNames.has(name)),
      }));
  const failing = shownOnly(view.failing.items);
  const stale = shownOnly(view.stale.items);
  const missing = view.missing.items.filter((item) => shownNames.has(item.repository));
  const trial = view.trial;
  const trialItems = trial === null ? [] : shownOnly(trial.items);
  const trialList = useRef<HTMLElement>(null);
  const imposed = document.imposed;
  const total = document.repositories.length;
  const panelRow: MatrixRow | undefined =
    panel === null
      ? undefined
      : [...view.sections.flatMap((section) => section.rows), ...view.written.rows].find(
          (row) => row.key === panel.key,
        );
  const panelColumn = panel === null ? undefined : document.repositories[panel.index];
  const open =
    panel !== null &&
    panelRow !== undefined &&
    panelColumn !== undefined &&
    columns.includes(panel.index)
      ? { panel, row: panelRow, column: panelColumn }
      : null;
  const matrix = (
    <MatrixCard
      document={document}
      page={page}
      layout={layout}
      columns={columns}
      filters={filters}
      stored={stored}
      panel={open === null ? null : open.panel}
      openPanel={setPanel}
      dim={adding}
      narrowed={narrowed !== null}
    />
  );
  return (
    <>
      <div>
        {summary === null ? (
          <>
            <div className="cs-sub">Compliance</div>
            <h1>{view.headline}</h1>
          </>
        ) : (
          <>
            <SummaryHeader summary={summary} />
            {view.green === null ? null : <p className="cs-hl">{view.headline}</p>}
          </>
        )}
        {view.green === null ? null : <GreenLine green={view.green} chip />}
        {view.trialNote === null ? null : (
          <div className="cs-cap">
            {view.trialNote}{" "}
            <button
              type="button"
              className="cs-plain cs-link"
              // Focus scrolls the list into view and moves a keyboard there.
              onClick={() => trialList.current?.focus()}
            >
              {view.trialLink}
            </button>
          </div>
        )}
      </div>

      {summary === null ? null : <Coverage summary={summary} />}

      {stored.toast === null ? null : (
        <div className="cs-toast" role="status">
          <span>
            Added <span className="cs-mono">{stored.toast}</span>.{" "}
            {stored.kept ? "It stays on this page for your next visit." : stored.keptNote}
          </span>
          <button type="button" className="cs-btn" onClick={stored.undo}>
            Undo
          </button>
        </div>
      )}

      {grouped ? null : (
        <div className="cs-row cs-between cs-nowrap">
          <div className="cs-row cs-nowrap">
            <ShowFilter page={page} />
            <span className="cs-cap">Filters run in the page, and they change nothing.</span>
          </div>
          <GroupFilter groups={groups} chosen={filters.group} change={change} />
        </div>
      )}
      <div className="cs-row cs-between cs-controls">
        <div className="cs-row">
          <span className="cs-ctl-add">
            <AddRepository document={document} stored={stored} open={adding} setOpen={setAdding} />
          </span>
          {stored.removed.length === 0 ? null : (
            <span className="cs-cap cs-ctl-showing">
              Showing {columns.length} of the config's{" "}
              {counted(total, "repository", "repositories")}
              <span className="cs-narrow-only">. {stored.keptNote}</span>
            </span>
          )}
          {stored.removed.length + stored.hidden.length === 0 ? null : (
            <button type="button" className="cs-btn cs-wide-only" onClick={stored.reset}>
              Reset
            </button>
          )}
          <span className="cs-cap cs-wide-only">Categories</span>
          <span className="cs-ctl-categories">
            <Categories
              categories={layout.categories}
              stored={stored}
              open={choosing}
              setOpen={setChoosing}
            />
          </span>
        </div>
        <div className="cs-row">
          {layout.sharing ? (
            <RowsFilter rows={narrowed === null ? filters.rows : null} change={change} />
          ) : null}
          {grouped ? <ShowFilter page={page} wide /> : null}
        </div>
      </div>
      {grouped ? <GroupFilter groups={groups} chosen={filters.group} change={change} /> : null}

      {/* biome-ignore lint/a11y/useSemanticElements: the tiles are toggle buttons that narrow the matrix. */}
      <div
        className={[
          "cs-tiles",
          view.tiles.length === 5 ? "cs-five" : "",
          view.tiles.length === 6 ? "cs-six" : "",
          adding ? "cs-dim" : "",
        ]
          .filter((name) => name !== "")
          .join(" ")}
        role="group"
        aria-label="Filter the matrix by state"
      >
        {view.tiles.map((tile) => {
          const on = filters.tile === tile.key;
          return (
            <button
              key={tile.key}
              type="button"
              className={TILE_CLASSES[tile.key] ?? "cs-tile"}
              aria-pressed={on}
              onClick={() => change({ tile: on ? "all" : tile.key })}
            >
              {tile.key === "written" ? (
                <span>
                  <span className="cs-wide-only">{tile.label}</span>
                  <span className="cs-narrow-only">Written</span>
                </span>
              ) : (
                <span>{tile.label}</span>
              )}
              <span className={tile.key === "declared" ? "cs-row cs-tile-stack" : "cs-row"}>
                <span className="cs-big">{tile.figure ?? tile.count}</span>
                <TileMark tile={tile} />
              </span>
            </button>
          );
        })}
      </div>

      {summary === null ? null : (
        <>
          <Summary summary={summary} hash={countHash} />
          <RowsHeading
            rows={narrowed}
            heading={rowsHeading}
            onClear={() => {
              change({ rows: "all", tile: "all" });
              rowsHeading.current?.focus();
            }}
          />
        </>
      )}

      {open === null ? (
        matrix
      ) : (
        <div className="cs-side">
          {matrix}
          <GroupPanel
            document={document}
            row={open.row}
            index={open.panel.index}
            repository={open.column.name}
            onClose={() => setPanel(null)}
          />
        </div>
      )}

      <div className="cs-cols2">
        <section className="cs-card cs-list" aria-labelledby="failing-heading">
          <div className="cs-head">
            <h2 className="cs-lab" id="failing-heading">
              Failing · {view.failing.count}
            </h2>
            <span className="cs-cap">Each links to the run that reported it</span>
          </div>
          {failing.map((item) => (
            <CheckLine
              key={item.key}
              document={document}
              item={item}
              note={leftOutNote(view, layout, item)}
            />
          ))}
          {failing.length === 0 && view.failing.empty !== null ? (
            <div className="cs-cap">{view.failing.empty}</div>
          ) : null}
        </section>
        <div className="cs-colm">
          {columns.length !== 2 ||
          filters.rows !== "shared" ||
          narrowed !== null ||
          layout.single.length === 0 ? null : (
            // A phone says how many rows reach one under the matrix instead (artboard 73).
            <section className="cs-card cs-list cs-wide-only" aria-labelledby="single-heading">
              <div className="cs-head">
                <h2 className="cs-lab" id="single-heading">
                  Reach only one of them · {counted(layout.single.length, "row")}
                </h2>
                <button
                  type="button"
                  className="cs-btn cs-inline"
                  onClick={() => change({ rows: "all" })}
                >
                  Show all rules
                </button>
              </div>
              {layout.reachOne.map((item) => (
                <div key={item.key} className="cs-item">
                  <div>
                    {item.name}
                    <div className="cs-cap">
                      {item.repository} · {item.word}
                    </div>
                  </div>
                </div>
              ))}
            </section>
          )}
          {trial === null ? null : (
            <section
              className="cs-card cs-list"
              aria-labelledby="trial-heading"
              ref={trialList}
              tabIndex={-1}
            >
              <div className="cs-head">
                <h2 className="cs-lab" id="trial-heading">
                  {trial.listHeading}
                </h2>
                <span className="cs-cap">{trial.listCaption}</span>
              </div>
              {trial.older === null ? null : <div className="cs-cap">{trial.older}</div>}
              {trialItems.map((item) => (
                <CheckLine key={item.key} document={document} item={item} />
              ))}
            </section>
          )}
          <section className="cs-card cs-list" aria-labelledby="missing-heading">
            <div className="cs-head">
              <h2 className="cs-lab" id="missing-heading">
                Repositories without a current report · {missing.length}
              </h2>
            </div>
            {missing.map((item) => (
              <MissingLine key={item.key} document={document} item={item} />
            ))}
          </section>
          <section className="cs-card cs-list" aria-labelledby="stale-heading">
            <div className="cs-head">
              <h2 className="cs-lab" id="stale-heading">
                Stale checks · {view.stale.count}
              </h2>
              <span className="cs-cap">Oldest first</span>
            </div>
            {stale.map((item) => (
              <CheckLine key={item.key} document={document} item={{ ...item, run: null }} />
            ))}
          </section>
        </div>
      </div>

      {view.rollUp === null ? null : (
        <RollUpCard document={document} rollUp={view.rollUp} columns={columns} />
      )}

      <div className="cs-cap">
        Built against {imposed.name} in <span className="cs-mono">{imposed.from}</span>
        {imposed.commit === null ? null : (
          <>
            {" "}
            at <span className="cs-mono">{imposed.commit.slice(0, 7)}</span>
            {commitSource(imposed)}
          </>
        )}
        . The snapshot is one file, <span className="cs-mono">compliance.html</span>, with its
        document inside it; whoever hosts it decides who can open it.
      </div>
    </>
  );
}

/** The class of a tile whose look differs from the others': the dashed trial tile and the blue Opted out · n/a tile. */
const TILE_CLASSES: Partial<Record<Tile["key"], string>> = {
  trial: "cs-tile cs-muted",
  declared: "cs-tile cs-declared",
};

/** A tile's chip, or its caption in place of one, such as the Opted out · n/a tile's "Counts as green". */
function TileMark({ tile }: { readonly tile: Tile }) {
  if (tile.caption === undefined) return <StateChip word={tile.word} />;
  const note = tile.key === "declared" ? "cs-tile-note" : "cs-cap";
  return <span className={note}>{tile.caption}</span>;
}
