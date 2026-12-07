import { afterEach, describe, expect, it, vi } from "vitest";
import { canKeepView, readView } from "./storage.ts";

/** The imposed set the tests store a view for. */
const SET = "platform-standard";

/** The key compliance-site stores the view under. */
const KEY = `compliance-site.view.${SET}`;

/** The key compliance-site 0.1.0 stored the view under. */
const OLD_KEY = `flightdeck.compliance.view.${SET}`;

/** Returns the text a view of `removed` and `hidden` is stored as. */
function viewText(removed: readonly string[], hidden: readonly string[] = []): string {
  return JSON.stringify({ v: 1, removed, hidden });
}

afterEach(() => {
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("a view stored under the old key", () => {
  it("is read once, moved to the new key and removed from the old one", () => {
    window.localStorage.setItem(OLD_KEY, viewText(["web-portal"], ["suites"]));
    expect(readView(SET)).toEqual({ removed: ["web-portal"], hidden: ["suites"] });
    expect(window.localStorage.getItem(OLD_KEY)).toBeNull();
    expect(JSON.parse(window.localStorage.getItem(KEY) ?? "null")).toEqual({
      v: 1,
      removed: ["web-portal"],
      hidden: ["suites"],
    });
  });

  it("loses to a view the new key already holds, and is still removed", () => {
    window.localStorage.setItem(OLD_KEY, viewText(["web-portal"]));
    window.localStorage.setItem(KEY, viewText(["payments-api"]));
    expect(readView(SET)).toEqual({ removed: ["payments-api"], hidden: [] });
    expect(window.localStorage.getItem(OLD_KEY)).toBeNull();
    expect(JSON.parse(window.localStorage.getItem(KEY) ?? "null")).toEqual({
      v: 1,
      removed: ["payments-api"],
      hidden: [],
    });
  });

  it("is removed when it fails its schema, and the page shows the whole matrix", () => {
    window.localStorage.setItem(OLD_KEY, JSON.stringify({ v: 2, removed: "web-portal" }));
    expect(readView(SET)).toEqual({ removed: [], hidden: [] });
    expect(window.localStorage.getItem(OLD_KEY)).toBeNull();
    expect(window.localStorage.getItem(KEY)).toBeNull();
  });

  it("stays when the browser refuses the write to the new key, and the page shows the whole matrix", () => {
    window.localStorage.setItem(OLD_KEY, viewText(["web-portal"]));
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("refused", "QuotaExceededError");
    });
    expect(readView(SET)).toEqual({ removed: [], hidden: [] });
    expect(window.localStorage.getItem(OLD_KEY)).toBe(viewText(["web-portal"]));
  });
});

describe("a view stored only under the new key", () => {
  it("is read as stored and leaves storage as it was", () => {
    window.localStorage.setItem(KEY, viewText(["web-portal"], ["written"]));
    expect(readView(SET)).toEqual({ removed: ["web-portal"], hidden: ["written"] });
    expect(window.localStorage.length).toBe(1);
  });
});

describe("the storage probe", () => {
  it("writes and removes compliance-site.probe", () => {
    const written: string[] = [];
    const setItem = Storage.prototype.setItem;
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (
      this: Storage,
      key: string,
      value: string,
    ) {
      written.push(key);
      setItem.call(this, key, value);
    });
    expect(canKeepView()).toBe(true);
    expect(written).toEqual(["compliance-site.probe"]);
    expect(window.localStorage.length).toBe(0);
  });
});
