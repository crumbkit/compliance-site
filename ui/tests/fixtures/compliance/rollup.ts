// The sample of a page built from a compliance-site/config/v2 file: the
// document the binary builds from tests/fixtures/rollups/, whose
// repositories are invented. tests/rollups.rs keeps it equal to what the
// build writes.
import { type ComplianceDocument, parseDocument } from "@crumbkit/compliance-headless/document";
import built from "../../../../tests/fixtures/rollups/compliance.json" with { type: "json" };
import { withColumn } from "../../../headless/src/testDocuments.ts";

/** The sample as compliance.json holds it. */
export const rollUpSampleJson: unknown = built;

/** Returns a fresh copy of the sample, parsed. */
export function rollUpDocument(): ComplianceDocument {
  return parseDocument(built);
}

/** Returns the sample as compliance.json holds it, with `document` in place of its own. */
export function rollUpSampleOf(document: ComplianceDocument): unknown {
  return { ...built, data: document };
}

/**
 * Returns the sample as a build writes it when cabin's report and ferry's
 * name `rules` as not reported and no report gives them a result.
 */
export function rollUpUnreportedJson(rules: readonly string[]): unknown {
  const not_reported = [...rules];
  const cabin = withColumn("example/cabin", { not_reported }, rollUpDocument());
  return rollUpSampleOf(withColumn("example/ferry", { not_reported }, cabin));
}

/** Returns the sample as a build writes it when the config also leaves out `count` private repositories, or only those when `named` is false. */
export function rollUpPrivateJson(count: number, named = true): unknown {
  const document = rollUpDocument();
  if (!named) delete document.left_out;
  document.left_out_private = count;
  return rollUpSampleOf(document);
}
