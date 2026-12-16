// The sample of a page built from a compliance-site/config/v2 file: the
// document the binary builds from tests/fixtures/rollups/, whose
// repositories are invented. tests/rollups.rs keeps it equal to what the
// build writes.
import { type ComplianceDocument, parseDocument } from "@crumbkit/compliance-headless/document";
import built from "../../../../tests/fixtures/rollups/compliance.json" with { type: "json" };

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
