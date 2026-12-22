// Documents the tests build from the compliance build's fixture, each a
// fresh copy, with the changes a test needs and the counts recomputed as the
// build computes them.
import fixture from "../../../tests/fixtures/compliance/compliance.json" with { type: "json" };
import {
  type BranchRun,
  CELL_STATES_WORST_FIRST,
  type CellState,
  type ComplianceDocument,
  type GroupState,
  parseDocument,
  type RepositoryColumn,
  type Row,
  type RuleFacts,
} from "./document.ts";

/** Returns a fresh copy of the fixture, parsed. */
export function fixtureDocument(): ComplianceDocument {
  return parseDocument(fixture);
}

const DAY = 86_400;

/** Recounts the document's and each column's cells, as the build does. */
function recount(document: ComplianceDocument): ComplianceDocument {
  const zero = (): Record<CellState, number> => ({
    failing: 0,
    stale: 0,
    not_reported: 0,
    not_readable: 0,
    current: 0,
    written: 0,
    opted_out: 0,
    not_applicable: 0,
    absent: 0,
  });
  const total = zero();
  const trial = zero();
  const repositories = document.repositories.map((column, index) => {
    const counts = zero();
    for (const row of document.rows) {
      const cell = row.cells[index];
      if (cell === undefined) continue;
      if (row.trial === true) {
        trial[cell.state] += 1;
        continue;
      }
      counts[cell.state] += 1;
      total[cell.state] += 1;
    }
    return { ...column, counts };
  });
  const reports = { current: 0, stale: 0, no_report: 0, invalid_report: 0 };
  for (const column of repositories) reports[column.report] += 1;
  const { trial_counts: _, ...rest } = document;
  const trialCounts = document.rows.some((row) => row.trial === true)
    ? { trial_counts: trial }
    : {};
  return { ...rest, ...trialCounts, counts: total, reports, repositories };
}

/** The group states a measured member gives, worst first. */
const MEASURED: readonly GroupState[] = ["failing", "stale", "not_readable", "current", "written"];

/**
 * Returns `document`, the fixture by default, with each imposed rule in
 * `rules` in trial, recounted as the build counts it: its cells leave every
 * count, each group with a trial member rolls up its other members alone,
 * and each such group's cells carry the trial members' counts.
 */
export function withTrial(
  rules: readonly string[],
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) =>
    rules.includes(row.id) && row.source === "imposed" ? { ...row, trial: true } : row,
  );
  const byId = new Map(rows.filter((row) => row.source === "imposed").map((row) => [row.id, row]));
  const groups = document.groups.map((group) => {
    const members = group.members.flatMap((member) => {
      const row = byId.get(member);
      return row === undefined ? [] : [row];
    });
    if (!members.some((row) => row.trial === true)) return group;
    return {
      ...group,
      cells: group.cells.map((cell, index) => {
        const counted = members
          .filter((row) => row.trial !== true)
          .map((row) => row.cells[index]?.state ?? "absent");
        // As src/compliance/groups.rs rolls a group up: the worst measured
        // member, else not reached when a member reaches the repository
        // unmeasured, else absent.
        const ranks = counted.flatMap((state) => {
          const rank = MEASURED.findIndex((each) => each === state);
          return rank === -1 ? [] : [rank];
        });
        const unmeasured = counted.some(
          (state) =>
            state === "not_reported" || state === "opted_out" || state === "not_applicable",
        );
        let state: GroupState = unmeasured ? "not_reached" : "absent";
        if (ranks.length > 0) state = MEASURED[Math.min(...ranks)] ?? state;
        const trial: Record<CellState, number> = {
          failing: 0,
          stale: 0,
          not_reported: 0,
          not_readable: 0,
          current: 0,
          written: 0,
          opted_out: 0,
          not_applicable: 0,
          absent: 0,
        };
        for (const row of members.filter((each) => each.trial === true)) {
          trial[row.cells[index]?.state ?? "absent"] += 1;
        }
        return { ...cell, state, trial_counts: trial };
      }),
    };
  });
  return recount({ ...document, rows, groups });
}

/** Returns the fixture with `name`'s report `days` old, so its current rule cells read stale. */
export function withStaleReport(
  name: string,
  days: number,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const index = document.repositories.findIndex((column) => column.name === name);
  const repositories = document.repositories.map((column, at) =>
    at === index ? { ...column, report: "stale" as const, age_s: days * DAY + 60 } : column,
  );
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) =>
      at === index && row.section !== "suite" && cell.state === "current"
        ? { ...cell, state: "stale" as const }
        : cell,
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/** Returns the fixture with `repository`'s cell of the suite `suite` stale with no run. */
export function withSuiteWithoutRun(suite: string, repository: string): ComplianceDocument {
  const document = fixtureDocument();
  const rows = document.rows.map((row) =>
    row.id === suite
      ? {
          ...row,
          cells: row.cells.map((cell) =>
            cell.repository === repository
              ? { ...cell, state: "stale" as const, run: null, age_s: null }
              : cell,
          ),
        }
      : row,
  );
  return recount({ ...document, rows });
}

/** Returns `document`, the fixture by default, with `repository`'s report invalid at `field`. */
export function withInvalidReport(
  repository: string,
  field: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const index = document.repositories.findIndex((column) => column.name === repository);
  const code = "compliance-site::compliance::invalid_report";
  const repositories = document.repositories.map((column, at) =>
    at === index
      ? {
          ...column,
          report: "invalid_report" as const,
          code,
          field,
          message: "unknown variant",
          generated: null,
          age_s: null,
          drift: null,
          source_run: null,
        }
      : column,
  );
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) =>
      at === index
        ? {
            ...cell,
            state: "not_readable" as const,
            code,
            result: null,
            facts: null,
            reason: null,
            link: null,
            declared_by: null,
            run: null,
            age_s: null,
          }
        : cell,
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/** Returns `document`, the fixture by default, without the column of `name`. */
export function withoutRepository(
  name: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const index = document.repositories.findIndex((column) => column.name === name);
  const repositories = document.repositories.filter((_, at) => at !== index);
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.filter((_, at) => at !== index),
  }));
  const groups = document.groups.map((group) => ({
    ...group,
    cells: group.cells.filter((_, at) => at !== index),
  }));
  return recount({ ...document, repositories, rows, groups });
}

/** Returns `document`, the fixture by default, with `fields` set on each row of the rule `rule`. */
export function withRow(
  rule: string,
  fields: Partial<Row>,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) => (row.id === rule ? { ...row, ...fields } : row));
  return { ...document, rows };
}

/** Returns `document` with `change` applied to the facts of `repository`'s cell of the rule `rule`. */
export function withFacts(
  repository: string,
  rule: string,
  change: (facts: RuleFacts) => RuleFacts,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) =>
    row.id === rule
      ? {
          ...row,
          cells: row.cells.map((cell) =>
            cell.repository === repository && cell.facts !== null
              ? { ...cell, facts: change(cell.facts) }
              : cell,
          ),
        }
      : row,
  );
  return { ...document, rows };
}

/** Returns `document` with `repository`'s cell of the rule `rule` pinning each of `versions`. */
export function withPins(
  repository: string,
  rule: string,
  versions: readonly string[],
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const pins = versions.map((found) => ({ file: "/rust-toolchain.toml", line: 1, found }));
  return withFacts(repository, rule, (facts) => ({ ...facts, pins }), document);
}

/** Returns `document` with `repository`'s cell of the rule `rule` current, as a report within its limit gives it. */
export function withPassing(
  repository: string,
  rule: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) =>
    row.id === rule
      ? {
          ...row,
          cells: row.cells.map((cell) =>
            cell.repository === repository
              ? { ...cell, state: "current" as const, result: "within" as const }
              : cell,
          ),
        }
      : row,
  );
  return recount({ ...document, rows });
}

/**
 * Returns `document`, the fixture by default, with `repository`'s cell of
 * the rule `rule` reading `state`, recounted. A not-readable cell gets the
 * code trew gives a word limit that matches no file.
 */
export function withState(
  repository: string,
  rule: string,
  state: CellState,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const unreadable = state === "not_readable";
  const rows = document.rows.map((row) =>
    row.id === rule
      ? {
          ...row,
          cells: row.cells.map((cell) =>
            cell.repository === repository
              ? {
                  ...cell,
                  state,
                  code: unreadable ? "trew::limits::no_file" : null,
                  result: unreadable ? ("unreadable" as const) : cell.result,
                }
              : cell,
          ),
        }
      : row,
  );
  return recount({ ...document, rows });
}

/**
 * Returns a run of `name`'s workflow on main, `number`, that started
 * `ageS` seconds before the fixture's build, as a fetch record names it.
 */
export function branchRun(
  name: string,
  number: number,
  ageS: number,
  uploaded: boolean,
  document: ComplianceDocument = fixtureDocument(),
): BranchRun {
  const started = new Date(new Date(document.built_at).getTime() - ageS * 1000);
  const id = 9000 + number;
  return {
    run_id: id,
    run_number: number,
    commit: `${String(number).padStart(4, "0")}e19b04f7c2a95d18b3e06f4a1c87d25b9e3f0`,
    branch: "main",
    started_at: started.toISOString().replace(/\.\d{3}Z$/, "Z"),
    url: `https://github.com/${name}/actions/runs/${id}`,
    uploaded,
    age_s: ageS,
  };
}

/** Returns `document`, the fixture by default, with `fields` set on the column of `name`. */
export function withColumn(
  name: string,
  fields: Partial<RepositoryColumn>,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const repositories = document.repositories.map((column) =>
    column.name === name ? { ...column, ...fields } : column,
  );
  return { ...document, repositories };
}

/**
 * Returns `document`, the fixture by default, as a build writes it when the
 * newest run of `name` uploaded no report and an earlier run's report is
 * beside the fetch record: the column reads no report and names both runs,
 * and each cell its report held reads no report.
 */
export function withSupersededReport(
  name: string,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const index = document.repositories.findIndex((column) => column.name === name);
  const code = "compliance-site::compliance::no_report";
  const repositories = document.repositories.map((column, at) =>
    at === index
      ? {
          ...column,
          report: "no_report" as const,
          code,
          generated: null,
          age_s: null,
          commit: null,
          committed: null,
          uncommitted: null,
          board_version: null,
          rules_from: null,
          rules_commit: null,
          source_run: null,
          drift: null,
          newest_run: branchRun(name, 12, 3 * 3600, false, document),
          report_run: branchRun(name, 11, 2 * DAY, true, document),
        }
      : column,
  );
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell, at) =>
      at === index && cell.state !== "absent"
        ? {
            ...cell,
            state: "not_readable" as const,
            code,
            result: null,
            facts: null,
            reason: null,
            link: null,
            declared_by: null,
            run: null,
            age_s: null,
          }
        : cell,
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/**
 * Returns `document`, the fixture by default, with the Rust toolchain rule
 * written as a standard's rule, as trew writes an adopted rule that also
 * joins a concern group: `/rules/rust-standards/BASE-26`, in its own group
 * `/rules/groups/rust-standards` and in `concern`, `/rules/groups/rust` by
 * default.
 */
export function withStandardMember(
  concern = "/rules/groups/rust",
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) =>
    row.id === "/rules/toolchains/rust"
      ? {
          ...row,
          id: "/rules/rust-standards/BASE-26",
          groups: ["/rules/groups/rust-standards", concern],
        }
      : row,
  );
  return { ...document, rows };
}

/**
 * Returns `document`, the fixture by default, with the Rust docs rule
 * written as trew writes a local rule that also joins a concern group:
 * `/rules/local/docs-tree`, in its own group `/rules/groups/local` and in
 * `/rules/groups/rust`.
 */
export function withLocalMember(
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const rows = document.rows.map((row) =>
    row.id === "/rules/rust/docs" && row.source === "imposed"
      ? {
          ...row,
          id: "/rules/local/docs-tree",
          groups: ["/rules/groups/local", "/rules/groups/rust"],
        }
      : row,
  );
  return { ...document, rows };
}

/**
 * Returns `document`, the fixture by default, with the columns in `names`
 * read from reports trew wrote, as their `board_version` says; every column
 * that names a program when `names` is null.
 */
export function withTrewColumns(
  names: readonly string[] | null = null,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const repositories = document.repositories.map((column) =>
    column.board_version !== null && (names === null || names.includes(column.name))
      ? { ...column, board_version: "trew 0.1.0" }
      : column,
  );
  return { ...document, repositories };
}

/** One group to join as the build joins it: its path, its title and how it joins. */
interface JoinAs {
  readonly group: string;
  readonly title: string;
  readonly by: "one_row" | "written";
}

/**
 * Returns `document`, the fixture by default, with a joined row for each of
 * `groups`, as the build writes `joined`: the counted imposed rows and the
 * suite rows the group holds, written rows alone for a written group, and
 * each cell's worst state, the members that reach it and the members that
 * decide it.
 */
export function withJoined(
  groups: readonly JoinAs[],
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const sections = ["measured", "zero", "suite", "written"] as const;
  const joined = groups.flatMap(({ group, title, by }) => {
    const members = document.rows
      .filter(
        (row) =>
          ((row.source === "imposed" && row.trial !== true) || row.section === "suite") &&
          row.groups.includes(group) &&
          (by === "one_row" || row.section === "written"),
      )
      .sort((a, b) => a.id.localeCompare(b.id));
    const first = Math.min(...members.map((row) => sections.indexOf(row.section)));
    const section = sections[first];
    if (section === undefined) return [];
    return [
      {
        group,
        title,
        by,
        section,
        members: members.map((row) => row.id),
        cells: document.repositories.map((column, index) => {
          const states = members.map((row) => ({
            id: row.id,
            state: row.cells[index]?.state ?? ("absent" as const),
          }));
          const rank = Math.min(
            CELL_STATES_WORST_FIRST.length - 1,
            ...states.map((each) => CELL_STATES_WORST_FIRST.indexOf(each.state)),
          );
          const state = CELL_STATES_WORST_FIRST[rank] ?? "absent";
          return {
            repository: column.name,
            state,
            reaching: states.filter((each) => each.state !== "absent").map((each) => each.id),
            deciding:
              state === "absent"
                ? []
                : states.filter((each) => each.state === state).map((each) => each.id),
          };
        }),
      },
    ];
  });
  return { ...document, joined };
}

/** Returns `document`, the fixture by default, with every repository's report current and every cell that reaches one current. */
export function withEveryCheckCurrent(
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const repositories = document.repositories.map((column) => ({
    ...column,
    report: "current" as const,
    code: null,
  }));
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell) =>
      cell.state === "absent" ? cell : { ...cell, state: "current" as const, code: null },
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/** Returns `document` with every report current and every cell current that is not opted out or n/a. */
export function withEveryUndeclaredCheckCurrent(document: ComplianceDocument): ComplianceDocument {
  const repositories = document.repositories.map((column) => ({
    ...column,
    report: "current" as const,
    code: null,
  }));
  const kept = new Set(["absent", "opted_out", "not_applicable"]);
  const rows = document.rows.map((row) => ({
    ...row,
    cells: row.cells.map((cell) =>
      kept.has(cell.state) ? cell : { ...cell, state: "current" as const, code: null },
    ),
  }));
  return recount({ ...document, repositories, rows });
}

/** The state each result of a written rule reads as. */
const WRITTEN_STATES = { within: "current", no_run: "stale", stale: "stale" } as const;

/** What trew records for a written rule in one repository: a pass, no CI result or review, or an out-of-date review. */
type WrittenResult = keyof typeof WRITTEN_STATES;

/**
 * Returns `document`, the fixture by default with every report written by
 * trew, with one more written rule as trew writes it: `id`, such as
 * "/rules/rust-standards/BASE-24", in its standard's own group and in the
 * concern group `/rules/groups/rust`, with `results` by repository. The rule
 * reaches no other repository. Its requirement is null, as the build writes
 * it when the reports give it different requirements, unless `fields` sets one.
 */
export function withTrewRule(
  id: string,
  results: Readonly<Record<string, WrittenResult>>,
  fields: Partial<Row> = {},
  document: ComplianceDocument = withTrewColumns(),
): ComplianceDocument {
  const model = document.rows.find((row) => row.section === "written" && row.source === "imposed");
  if (model === undefined) throw new Error("the document has no written rule to copy");
  const standard = id.split("/").at(-2) ?? "";
  const facts = model.cells.find((cell) => cell.state === "written")?.facts ?? null;
  const row: Row = {
    ...model,
    id,
    section: "written",
    source: "imposed",
    requirement: null,
    purpose: null,
    checker: null,
    judged_by: null,
    kind: "standing",
    show: "failing",
    groups: [`/rules/groups/${standard}`, "/rules/groups/rust"],
    cells: document.repositories.map((column) => {
      const result = results[column.name];
      return {
        repository: column.name,
        state: result === undefined ? "absent" : WRITTEN_STATES[result],
        code: null,
        result: result ?? null,
        facts: result === undefined ? null : facts,
        reason: null,
        link: null,
        declared_by: null,
        run: null,
        age_s: null,
      };
    }),
    ...fields,
  };
  const rows = [...document.rows, row].sort(
    (a, b) =>
      Number(a.section === "written") - Number(b.section === "written") ||
      (a.section === "written" ? a.id.localeCompare(b.id) : 0),
  );
  return recount({ ...document, rows });
}

/** The report type trew 0.5 and later write. */
export const TREW_REPORT = "trew/compliance-report/v1";

/**
 * Returns `document`, the fixture by default, with the reports of `names`,
 * or of every column with a report, written by trew 0.5 as
 * `trew/compliance-report/v1`.
 */
export function withTrewReports(
  names: readonly string[] | null = null,
  document: ComplianceDocument = fixtureDocument(),
): ComplianceDocument {
  const repositories = document.repositories.map((column) =>
    column.board_version !== null && (names === null || names.includes(column.name))
      ? { ...column, board_version: "trew 0.5.0", report_type: TREW_REPORT }
      : column,
  );
  return { ...document, repositories };
}

/** What trew's report says of a rule in one repository. */
export interface Declared {
  readonly result: "opted_out" | "not_applicable" | "not_reported" | "within";
  readonly reason?: string;
  readonly link?: string;
  readonly by?: "standards.toml" | "profile";
}

/** The state each of trew's results reads as. */
const DECLARED_STATES = {
  opted_out: "opted_out",
  not_applicable: "not_applicable",
  not_reported: "not_reported",
  within: "current",
} as const;

/**
 * Returns `document`, the fixture by default with every report written by
 * trew 0.5, with one more written rule `id`, such as
 * "/rules/rust-standards/DUR-1", whose cell in each repository of
 * `declared` reads as trew's report says. The rule reaches no other
 * repository.
 */
export function withDeclaredRule(
  id: string,
  declared: Readonly<Record<string, Declared>>,
  document: ComplianceDocument = withTrewReports(),
): ComplianceDocument {
  const added = withTrewRule(id, {}, {}, document);
  const rows = added.rows.map((row) =>
    row.id !== id
      ? row
      : {
          ...row,
          cells: row.cells.map((cell) => {
            const said = declared[cell.repository];
            if (said === undefined) return cell;
            return {
              ...cell,
              state: DECLARED_STATES[said.result],
              result: said.result,
              reason: said.reason ?? null,
              link: said.link ?? null,
              declared_by: said.by ?? null,
            };
          }),
        },
  );
  return recount({ ...added, rows });
}
