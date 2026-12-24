import { describe, expect, it } from "vitest";
import { z } from "zod";
import { parseDocument } from "./document.ts";

// zod compiles fast parsers with `new Function` unless it is told not to,
// and its probe for that permission breaks a Content-Security-Policy that
// forbids eval (EMB-6). The schemas here build when their modules load, so
// zod must already be jitless by then.
describe("the document schemas", () => {
  it("leave zod jitless once they have loaded", () => {
    expect(typeof parseDocument).toBe("function");
    expect(z.config().jitless).toBe(true);
  });
});
