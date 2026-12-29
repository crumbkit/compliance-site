// The page of fourteen repositories with their pinned standards and a row
// that the config names itself, as compliance.json holds it.
import type { ComplianceDocument } from "@crumbkit/compliance-headless/document";
import { pinnedDocument, withUnknownNewest } from "../../../headless/src/testPins.ts";
import { rollUpSampleOf } from "./rollup.ts";

/** Returns the sample as compliance.json holds it. */
export function pinnedJson(document: ComplianceDocument = pinnedDocument()): unknown {
  return rollUpSampleOf(document);
}

/** Returns the sample when the build does not know the newest version of `names`, every standard by default. */
export function pinnedUnknownJson(names?: readonly string[]): unknown {
  return rollUpSampleOf(withUnknownNewest(names));
}
