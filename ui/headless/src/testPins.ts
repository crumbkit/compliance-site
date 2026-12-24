// The documents that the tests of the pinned standards and of the named rows
// draw: the roll-up sample widened to fourteen invented repositories, with
// the pins that their reports name and a row that the config names itself.
import rollups from "../../../tests/fixtures/rollups/compliance.json" with { type: "json" };
import {
  CELL_STATES_WORST_FIRST,
  type Cell,
  type CellState,
  type ComplianceDocument,
  parseDocument,
  type RepositoryColumn,
  type Row,
} from "./document.ts";
import { withJoined } from "./testDocuments.ts";

type Pin = NonNullable<RepositoryColumn["standards"]>[number];
type LineState = NonNullable<
  ComplianceDocument["rollups"]
>["concerns"][number]["cells"][number]["state"];

/** The title of the row that the config names itself. */
export const WIRE = "Wire types and schemas";

/** Returns `start` as a full commit. */
const commit = (start: string) => start.padEnd(40, "0");

/** Returns a pin of `standard`, whose repository has the same name; a version means that it publishes releases. */
function pin(standard: string, at: string, behind: number | null): Pin {
  const release = at.includes(".");
  return {
    standard,
    source: `crumbkit/${standard}`,
    version: release ? at : "0.1.0",
    commit: release ? commit(`c${at.replaceAll(".", "")}`) : commit(at),
    behind,
  };
}

const RUST = pin("rust-standards", "d721385", 1);
const REPO = pin("repo-standards", "177cb9c", 2);

/**
 * Each repository: its short name, the column of the roll-up sample it
 * copies, its pins, and the states of the three rules of the named row. The
 * sample's column 4 has no report.
 */
const REPOSITORIES: readonly (readonly [
  name: string,
  copies: number,
  pins: readonly Pin[] | null,
  wire: readonly CellState[],
])[] = [
  ["anvil", 0, [pin("crumbkit", "0.6.16", 5), REPO, RUST], ["current", "absent", "absent"]],
  [
    "barrel",
    1,
    [
      pin("crumbkit", "0.6.19", 2),
      REPO,
      pin("rust-standards", "7c9a757", 25),
      pin("typescript-standards", "0531f36", 8),
    ],
    ["current", "current", "current"],
  ],
  [
    "candle",
    0,
    [REPO, pin("typescript-standards", "9068676", 2)],
    ["absent", "absent", "not_applicable"],
  ],
  ["drum", 0, [pin("crumbkit", "0.6.16", 5), REPO, RUST], ["current", "absent", "current"]],
  // An older report, which does not name the pins.
  ["easel", 3, null, ["absent", "absent", "absent"]],
  ["ferry", 0, [pin("crumbkit", "0.6.17", 4), REPO, RUST], ["current", "absent", "absent"]],
  // Two parts of one repository that pin two versions.
  [
    "garnet",
    0,
    [pin("crumbkit", "0.6.17", 4), pin("crumbkit", "0.7.1", 0), REPO, RUST],
    ["current", "absent", "current"],
  ],
  [
    "hammer",
    0,
    [pin("crumbkit", "0.6.18", 3), REPO, RUST, pin("typescript-standards", "0531f36", 8)],
    ["current", "not_reported", "current"],
  ],
  [
    "inkwell",
    2,
    [pin("crumbkit", "0.6.18", 3), REPO, RUST, pin("typescript-standards", "59d74aa", 7)],
    ["current", "not_reported", "stale"],
  ],
  ["jar", 0, [pin("crumbkit", "0.7.1", 0), REPO], ["current", "absent", "absent"]],
  ["kettle", 5, [REPO, pin("python-standards", "654eb6e", 0)], ["absent", "absent", "absent"]],
  ["lantern", 5, [pin("python-standards", "0c8ed8a", 0), REPO], ["absent", "absent", "absent"]],
  ["mortar", 4, null, ["not_readable", "not_readable", "not_readable"]],
  ["needle", 5, [], ["absent", "absent", "absent"]],
];

/** The rules of the named row, each with its sentence. */
const RULES = [
  [
    "/rules/crumbkit/KIT-4",
    "CI fails when the tool's schemas differ from their frozen copy without a new version.",
  ],
  [
    "/rules/typescript-standards/BASE-21",
    "Wire types and fixtures are generated from the published schema.",
  ],
  [
    "/rules/rust-standards/SVC-3",
    "Every change to a wire type is compatible in both directions, or has a new version.",
  ],
] as const;

/** Returns the row's state for the states of its rules, as the build joins them. */
function rowState(states: readonly CellState[]): CellState {
  const joined = states.map((state): CellState => {
    if (state === "not_reported") return "stale";
    return state === "not_applicable" ? "absent" : state;
  });
  return CELL_STATES_WORST_FIRST.find((state) => joined.includes(state)) ?? "absent";
}

/** Returns how the concern that measures the row counts a repository where the row reads `state`. */
function lineState(state: CellState): LineState {
  if (state === "absent") return "not_counted";
  if (state === "not_readable") return "failing";
  return state === "stale" ? "stale" : "compliant";
}

/** Returns the entries of `each`, one per column of the sample, for the fourteen repositories. */
function widen<T extends { readonly repository: string }>(each: readonly T[]): T[] {
  return REPOSITORIES.flatMap(([name, copies]) => {
    const own = each[copies];
    return own === undefined ? [] : [{ ...own, repository: `acme/${name}` }];
  });
}

/** Returns the row of a rule of the named row, whose stale cell has no result. */
function wireRow(template: Row, id: string, at: number): Row {
  const states = REPOSITORIES.map(([, , , wire]) => wire[at] ?? "absent");
  return {
    ...template,
    id,
    requirement: RULES[at]?.[1] ?? null,
    groups: ["/rules/groups/schemas"],
    cells: widen(template.cells).map((cell, index): Cell => {
      const state = states[index] ?? "absent";
      return { ...cell, state, result: state === "stale" ? "no_run" : null, age_s: null };
    }),
  };
}

/** Returns the document of fourteen repositories with their pins and the named row. */
export function pinnedDocument(): ComplianceDocument {
  const sample = structuredClone(parseDocument(rollups));
  const written = sample.rows.find((row) => row.id === "/rules/docs/readme");
  const sum = sample.rollups;
  if (written === undefined || sum === undefined || sum === null) throw new Error("no such sample");
  const row = {
    title: WIRE,
    rules: RULES.map(([id, sentence], at) => ({
      id,
      sentence,
      states: REPOSITORIES.map(([, , , wire]) => wire[at] ?? "absent"),
    })),
    states: REPOSITORIES.map(([, , , wire]) => rowState(wire)),
  };
  const line = {
    name: WIRE,
    detail: "generated wire types, frozen schemas, compatible APIs",
    measure: "row" as const,
    row: WIRE,
    groups: [],
    reason: null,
    cells: row.states.map((state, index) => ({
      repository: `acme/${REPOSITORIES[index]?.[0]}`,
      state: lineState(state),
    })),
  };
  const concerns = sum.concerns.map((each) => ({ ...each, cells: widen(each.cells) }));
  return withJoined([{ group: "/rules/groups/pins", title: "Language version", by: "written" }], {
    ...sample,
    title: "acme",
    left_out: [],
    repositories: REPOSITORIES.flatMap(([name, copies, pins]) => {
      const column = sample.repositories[copies];
      if (column === undefined) return [];
      return [{ ...column, name: `acme/${name}`, standards: pins === null ? null : [...pins] }];
    }),
    rows: [
      ...sample.rows
        .filter((each) => each.section !== "suite")
        .map((each) => ({ ...each, cells: widen(each.cells) })),
      // The second rule has no check in any repository, so no report holds it.
      wireRow(written, "/rules/crumbkit/KIT-4", 0),
      wireRow(written, "/rules/rust-standards/SVC-3", 2),
    ],
    groups: sample.groups.map((each) => ({ ...each, cells: widen(each.cells) })),
    named_rows: [row],
    rollups: {
      ...sum,
      languages: sum.languages.map((each) => ({ ...each, cells: widen(each.cells) })),
      kinds: sum.kinds.map((each) => ({ ...each, cells: widen(each.cells) })),
      concerns: concerns.toSpliced(3, 0, line),
    },
    standards: [
      ["crumbkit", { by: "release" as const, name: "0.7.1" }] as const,
      ...(
        [
          ["python-standards", "0c8ed8a"],
          ["repo-standards", "ae5ca3b"],
          ["rust-standards", "f301c25"],
          ["typescript-standards", "857f028"],
        ] as const
      ).map(([name, at]) => [name, { by: "commit" as const, name: commit(at) }] as const),
    ].map(([standard, newest]) => ({ standard, source: `crumbkit/${standard}`, newest })),
  });
}

/** Returns `document` as a build writes it when it does not know the newest version of `names`, every standard by default. */
export function withUnknownNewest(
  names?: readonly string[],
  document: ComplianceDocument = pinnedDocument(),
): ComplianceDocument {
  const unknown = (standard: string) => names === undefined || names.includes(standard);
  return {
    ...document,
    standards: document.standards.map((each) =>
      unknown(each.standard) ? { ...each, newest: null } : each,
    ),
    repositories: document.repositories.map((column) => ({
      ...column,
      standards:
        column.standards?.map((each) =>
          unknown(each.standard) ? { ...each, behind: null } : each,
        ) ?? null,
    })),
  };
}
