import { wireTypes } from "@crumbkit/ui/kubb";
import { defineConfig } from "kubb";

// `pnpm run schemas` writes the zod schemas from the golden output of
// `compliance-site schemas show compliance-site/compliance/v4`, which the
// Rust tests keep equal to what the binary prints (BASE-21).
export default defineConfig([
  wireTypes({
    schema: "../tests/golden/schemas/compliance-site-compliance-v4.json",
    root: "ComplianceEnvelope",
    output: "headless/src/api/generated/compliance",
    importPath: "@crumbkit/web/zod",
  }),
]);
