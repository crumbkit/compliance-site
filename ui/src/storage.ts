import { CATEGORIES } from "@crumbkit/compliance-headless/shown";
import { z } from "@/api/zod";

// The storage owner (BASE-7). The page keeps one kind of value in the
// browser: the Compliance page's view, the repositories and categories its
// reader took off it, in localStorage under one key per imposed set.
// Nothing else reads or writes storage. A browser that refuses storage, as
// some private windows and a Flare share's frame do, gives the whole page,
// and a view lasts only for the visit. compliance-site 0.1.0 kept the view
// under a flightdeck key, which the first read moves to the new key and
// removes. A page opened at an address that names a view does not read, so
// a reader who goes back to the whole page removes the old key as well.

/** The Compliance page's view key for the imposed set `set`. */
function viewKey(set: string): string {
  return `compliance-site.view.${set}`;
}

/** The key compliance-site 0.1.0 kept the view of the imposed set `set` under. */
function oldViewKey(set: string): string {
  return `flightdeck.compliance.view.${set}`;
}

/** What the Compliance page stores: the repositories and the categories its reader took off it. */
const StoredView = z.object({
  v: z.literal(1),
  removed: z.array(z.string()),
  hidden: z.array(z.enum(CATEGORIES)),
});

/** The Compliance page's view: the repositories and the categories its reader took off it. */
export type ComplianceView = Omit<z.infer<typeof StoredView>, "v">;

/** The view of a page its reader has not changed. */
const WHOLE: ComplianceView = { removed: [], hidden: [] };

/** Returns the view `text` stores, or undefined when it fails its schema. */
function parseView(text: string): ComplianceView | undefined {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return undefined;
  }
  const parsed = StoredView.safeParse(value);
  return parsed.success ? { removed: parsed.data.removed, hidden: parsed.data.hidden } : undefined;
}

/**
 * Moves the view that compliance-site 0.1.0 kept for the imposed set `set`
 * to the new key, once. A view the new key already holds wins, and an old
 * view that fails its schema is dropped; the old key is removed either way.
 * When the browser refuses the write to the new key, this throws and the old
 * key stays, so a later visit can move it.
 */
function moveOldView(set: string): void {
  const oldKey = oldViewKey(set);
  // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
  const text = localStorage.getItem(oldKey);
  if (text === null) return;
  // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
  if (localStorage.getItem(viewKey(set)) === null && parseView(text) !== undefined) {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.setItem(viewKey(set), text);
  }
  // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
  localStorage.removeItem(oldKey);
}

/** Returns the stored view of the imposed set `set`, or the whole page when none is stored, it fails its schema or storage is refused. */
export function readView(set: string): ComplianceView {
  try {
    moveOldView(set);
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    const text = localStorage.getItem(viewKey(set));
    return (text === null ? undefined : parseView(text)) ?? WHOLE;
  } catch {
    return WHOLE;
  }
}

/**
 * Stores `view` for the imposed set `set`, leaving out each removed
 * repository that `names`, the config's repositories, no longer lists.
 * Returns whether the browser kept it; when it refuses, the page keeps the
 * view for the visit.
 */
export function writeView(set: string, view: ComplianceView, names: readonly string[]): boolean {
  const removed = view.removed.filter((name) => names.includes(name));
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.setItem(viewKey(set), JSON.stringify({ v: 1, removed, hidden: view.hidden }));
    return true;
  } catch {
    return false;
  }
}

/** The key the storage owner writes and removes at once to learn whether the browser keeps a value. */
const probeKey = "compliance-site.probe";

/** Returns whether the browser keeps a Compliance view, by writing and removing a probe value. */
export function canKeepView(): boolean {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.setItem(probeKey, "1");
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.removeItem(probeKey);
    return true;
  } catch {
    return false;
  }
}

/**
 * Forgets the view that compliance-site 0.1.0 kept for the imposed set `set`.
 * Only a reader's own change to the whole page calls this: a page can also
 * show the whole matrix because the move was refused, and a later visit then
 * still needs the old view.
 */
export function forgetOldView(set: string): void {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.removeItem(oldViewKey(set));
  } catch {
    // Nothing was stored.
  }
}

/** Removes the view stored under the new key for the imposed set `set`, when the page shows the whole matrix. */
export function clearView(set: string): void {
  try {
    // biome-ignore lint/style/noRestrictedGlobals: this module owns storage (BASE-7)
    localStorage.removeItem(viewKey(set));
  } catch {
    // Nothing was stored.
  }
}
