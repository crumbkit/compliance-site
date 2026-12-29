// The `compliance-site/compliance/v4` document that `compliance-site build`
// writes to compliance.json, as the zod schemas and the types they parse to.
// The schemas are generated from the JSON Schema that compliance-site publishes
// (api/generated/compliance/), so the Rust types stay their one home. A
// field the build adds later is dropped here until the pages read it.

import { z } from "@crumbkit/web/zod";
import type { branchRunSchema } from "./api/generated/compliance/branchRunSchema.ts";
import type { cellSchema } from "./api/generated/compliance/cellSchema.ts";
import { cellStateSchema } from "./api/generated/compliance/cellStateSchema.ts";
import { complianceDocumentSchema } from "./api/generated/compliance/complianceDocumentSchema.ts";
import { complianceEnvelopeSchema } from "./api/generated/compliance/complianceEnvelopeSchema.ts";
import type { driftSchema } from "./api/generated/compliance/driftSchema.ts";
import type { groupCellSchema } from "./api/generated/compliance/groupCellSchema.ts";
import type { groupSchema } from "./api/generated/compliance/groupSchema.ts";
import type { joinedRowSchema } from "./api/generated/compliance/joinedRowSchema.ts";
import type { reportStateSchema } from "./api/generated/compliance/reportStateSchema.ts";
import { repositoryColumnSchema } from "./api/generated/compliance/repositoryColumnSchema.ts";
import { rowSchema } from "./api/generated/compliance/rowSchema.ts";
import type { ruleFactsSchema } from "./api/generated/compliance/ruleFactsSchema.ts";
import type { sectionSchema } from "./api/generated/compliance/sectionSchema.ts";
import type { stateCountsSchema } from "./api/generated/compliance/stateCountsSchema.ts";
import type { suiteRunSchema } from "./api/generated/compliance/suiteRunSchema.ts";

/** The schema name the document's envelope carries. */
export const SCHEMA = complianceEnvelopeSchema.shape.schema.options[0];

/** What one cell reads, as the build spells it. */
export type CellState = z.infer<typeof cellStateSchema>;

/** Every cell state, worst first, as src/compliance/state.rs orders them. */
export const CELL_STATES_WORST_FIRST: readonly CellState[] = cellStateSchema.options;

// The published schema types a time as a plain string. The pages compute ages
// from these times, so the package checks each one is an RFC 3339 time.
/** An RFC 3339 time, such as "2026-11-25T06:00:00Z", with Z or an offset and any fraction of a second. */
const timeSchema = z.iso.datetime({ offset: true });

/** How many cells read each state. */
export type StateCounts = z.infer<typeof stateCountsSchema>;

/** What a repository's report reads as. */
export type ReportState = z.infer<typeof reportStateSchema>;

/** Where one repository differs from the imposed rule set. */
export type Drift = z.infer<typeof driftSchema>;

const PageRepositorySchema = repositoryColumnSchema.extend({
  generated: timeSchema.nullable(),
  committed: timeSchema.nullable(),
});

/** One finished run of a repository's workflow on its branch, as the fetch names it. */
export type BranchRun = z.infer<typeof branchRunSchema>;

/** One repository's column. */
export type RepositoryColumn = z.infer<typeof PageRepositorySchema>;

/** Which part of the matrix a row sits in. */
export type Section = z.infer<typeof sectionSchema>;

/** What a rule's checker measured in one repository. */
export type RuleFacts = z.infer<typeof ruleFactsSchema>;

/** A suite's newest qualifying run. */
export type SuiteRun = z.infer<typeof suiteRunSchema>;

/** One rule's or suite's cell in one repository. */
export type Cell = z.infer<typeof cellSchema>;

// The published schema lets a checker be any JSON value, because the build
// copies it from a report as it is. The pages read its fields by name, so
// the package admits only an object or null, as it always has.
const CheckerSchema = z.record(z.string(), z.unknown());

/** What a program checks, as the report gives it, such as `{ check: "budget", max: 60 }`. */
export type Checker = z.infer<typeof CheckerSchema>;

const PageRowSchema = rowSchema.extend({ checker: CheckerSchema.nullable() });

/** One rule or suite and its cell in each repository. */
export type Row = z.infer<typeof PageRowSchema>;

/** One group of rules and its roll-up in each repository. */
export type Group = z.infer<typeof groupSchema>;

/** One group's roll-up in one repository. */
export type GroupCell = z.infer<typeof groupCellSchema>;

/** What one group reads in one repository, as the build spells it. */
export type GroupState = GroupCell["state"];

/** One matrix row that stands for several rules, as the config's `[matrix]` asks. */
export type JoinedRow = z.infer<typeof joinedRowSchema>;

const PageDocumentSchema = complianceDocumentSchema.extend({
  built_at: timeSchema,
  next_build_at: timeSchema.nullable(),
  repositories: z.array(PageRepositorySchema),
  rows: z.array(PageRowSchema),
});

/** The compliance of every repository the build's config names. */
export type ComplianceDocument = z.infer<typeof PageDocumentSchema>;

// The pages never read `failures`, so the package does not check its entries.
// A newer build whose failure entries carry a new recovery kind or label
// field then still parses with an older package.
const PageEnvelopeSchema = complianceEnvelopeSchema.extend({
  data: PageDocumentSchema,
  failures: z.array(z.unknown()),
});

/** The document did not parse: `path` names the first field that failed, such as `data.rows.0.section`. */
export class InvalidDocument extends Error {
  readonly code = "invalid_document";
  readonly path: string;

  constructor(path: string, message: string, options?: ErrorOptions) {
    super(path === "" ? message : `${path}: ${message}`, options);
    this.name = "InvalidDocument";
    this.path = path;
  }
}

/**
 * Returns the document that `json`, the parsed compliance.json, holds. It
 * throws InvalidDocument, with the zod error as its cause, when the schema
 * is not `compliance-site/compliance/v4` or a field does not parse, so a page
 * never renders half a document.
 */
export function parseDocument(json: unknown): ComplianceDocument {
  const parsed = PageEnvelopeSchema.safeParse(json);
  if (parsed.success) return parsed.data.data;
  const issue = parsed.error.issues[0];
  const path = issue === undefined ? "" : issue.path.map(String).join(".");
  throw new InvalidDocument(path, issue?.message ?? "not a compliance document", {
    cause: parsed.error,
  });
}
