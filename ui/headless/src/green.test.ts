// The bar and the sentence under a headline of a page with trew's reports
// (the signed own-colour mockup): opted-out and n/a checks count as green,
// and a page or a repository is green when nothing fails or is stale.
import { describe, expect, it } from "vitest";
import { type GreenTally, greenView } from "./green.ts";

/** The live page's counts on 21 December 2026, as the mockup draws them. */
const live: GreenTally = {
  current: 142,
  opted_out: 2,
  not_applicable: 38,
  stale: 15,
  not_reported: 27,
  failing: 2,
  not_readable: 0,
  no_report: 0,
};

/** The mockup's target state: every failing, stale and not reported check fixed. */
const target: GreenTally = {
  ...live,
  current: 186,
  stale: 0,
  not_reported: 0,
  failing: 0,
};

describe("the green line of the Compliance page", () => {
  it("counts the checks that count as green out of every check, with the declared ones by kind", () => {
    const view = greenView(live, "page");
    expect(view.state).toBe("failing");
    expect(view.sentence).toBe(
      "182 of 226 checks count as green: 142 current, and 2 opted out and 38 n/a with a reason.",
    );
  });

  it("draws current, declared, stale with not reported, and failing in the bar, and says each", () => {
    const view = greenView(live, "page");
    expect(view.bar).toEqual([
      { kind: "current", count: 142 },
      { kind: "declared", count: 40 },
      { kind: "stale", count: 42 },
      { kind: "failing", count: 2 },
    ]);
    expect(view.spoken).toBe(
      "142 current, 40 opted out or n/a, 42 stale or not reported, 2 failing",
    );
  });

  it("leaves a state with no checks out of the bar", () => {
    expect(greenView(target, "page").bar).toEqual([
      { kind: "current", count: 186 },
      { kind: "declared", count: 40 },
    ]);
  });

  it("is green when nothing fails or is stale, and says how many checks are declared", () => {
    const view = greenView(target, "page");
    expect(view.state).toBe("green");
    expect(view.sentence).toBe(
      "186 checks are current, and 40 are opted out or n/a, each with a reason.",
    );
  });

  it("is stale when a check is stale or not reported and none fails", () => {
    expect(greenView({ ...target, not_reported: 1 }, "page").state).toBe("stale");
    expect(greenView({ ...target, stale: 1 }, "page").state).toBe("stale");
  });

  it("fails when a check fails or cannot be read, or a repository sent no report", () => {
    expect(greenView({ ...target, not_readable: 1 }, "page").state).toBe("failing");
    expect(greenView({ ...target, no_report: 1 }, "page").state).toBe("failing");
  });

  it("names only the declared kinds that have checks", () => {
    const none = { ...live, opted_out: 0 };
    expect(greenView(none, "page").sentence).toBe(
      "180 of 224 checks count as green: 142 current, and 38 n/a with a reason.",
    );
    const neither = { ...live, opted_out: 0, not_applicable: 0 };
    expect(greenView(neither, "page").sentence).toBe(
      "142 of 186 checks count as green, all of them current.",
    );
    expect(greenView({ ...target, opted_out: 0, not_applicable: 0 }, "page").sentence).toBe(
      "186 checks are current.",
    );
  });
});

describe("the green line of a repository's page", () => {
  /** crumbkit/deadband in the mockup: 13 current, 2 opted out, 7 n/a and 4 not reported. */
  const deadband: GreenTally = {
    current: 13,
    opted_out: 2,
    not_applicable: 7,
    stale: 0,
    not_reported: 4,
    failing: 0,
    not_readable: 0,
    no_report: 0,
  };

  it("says how many checks are current and how many are declared, whatever its state", () => {
    expect(greenView(deadband, "repository").sentence).toBe(
      "13 checks are current, and 2 are opted out and 7 n/a, each with a reason.",
    );
    const fixed = { ...deadband, current: 17, not_reported: 0 };
    expect(greenView(fixed, "repository").state).toBe("green");
    expect(greenView(fixed, "repository").sentence).toBe(
      "17 checks are current, and 2 are opted out and 7 n/a, each with a reason.",
    );
  });

  it("says one kind alone, and one check in the singular", () => {
    const one = { ...deadband, current: 1, opted_out: 0, not_applicable: 1 };
    expect(greenView(one, "repository").sentence).toBe(
      "1 check is current, and 1 is n/a, with a reason.",
    );
    expect(greenView({ ...one, not_applicable: 0 }, "repository").sentence).toBe(
      "1 check is current.",
    );
  });
});
