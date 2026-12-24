import { CATEGORIES } from "@crumbkit/compliance-headless/shown";
import { store } from "@crumbkit/web/storage";
import { z } from "@crumbkit/web/zod";

// The page's storage keys (BASE-7). @crumbkit/web/storage owns every read
// and write of the browser's storage, and this module is the only one that
// calls it. The page keeps one kind of value in the browser: the Compliance
// page's view, the repositories and categories its reader took off it, in
// localStorage under one key per imposed set. A browser that refuses
// storage, as some private windows and a Flare share's frame do, gives the
// whole page, and a view lasts only for the visit. compliance-site 0.1.0
// kept the view under a flightdeck key, which the first read moves to the
// new key and removes. A page opened at an address that names a view does
// not read, so a reader who goes back to the whole page removes the old key
// as well.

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

/** The Compliance page's view of the imposed set `set`. */
function storedView(set: string) {
  return store(`compliance-site.view.${set}`, StoredView, "local");
}

/** The view compliance-site 0.1.0 kept for the imposed set `set`. */
function oldStoredView(set: string) {
  return store(`flightdeck.compliance.view.${set}`, StoredView, "local");
}

/**
 * Moves the view that compliance-site 0.1.0 kept for the imposed set `set`
 * to the new key, once. A view the new key already holds wins, and an old
 * view that fails its schema is dropped; the old key is removed either way.
 * When the browser refuses the write to the new key, the old key stays, so a
 * later visit can move it, and the page shows the whole matrix.
 */
function moveOldView(set: string): void {
  const old = oldStoredView(set);
  const moved = old.read();
  const current = storedView(set);
  if (moved !== undefined && current.read() === undefined && !current.write(moved)) {
    current.remove();
    return;
  }
  old.remove();
}

/** Returns the stored view of the imposed set `set`, or the whole page when none is stored, it fails its schema or storage is refused. */
export function readView(set: string): ComplianceView {
  moveOldView(set);
  const view = storedView(set).read();
  return view === undefined ? WHOLE : { removed: view.removed, hidden: view.hidden };
}

/**
 * Stores `view` for the imposed set `set`, leaving out each removed
 * repository that `names`, the config's repositories, no longer lists.
 * Returns whether the browser kept it; when it refuses, the page keeps the
 * view for the visit.
 */
export function writeView(set: string, view: ComplianceView, names: readonly string[]): boolean {
  const removed = view.removed.filter((name) => names.includes(name));
  return storedView(set).write({ v: 1, removed, hidden: view.hidden });
}

/** The value the page writes and removes at once to learn whether the browser keeps a value. */
const probe = store("compliance-site.probe", z.literal(1), "local");

/** Returns whether the browser keeps a Compliance view, by writing and removing a probe value. */
export function canKeepView(): boolean {
  const kept = probe.write(1);
  probe.remove();
  return kept;
}

/**
 * Forgets the view that compliance-site 0.1.0 kept for the imposed set `set`.
 * Only a reader's own change to the whole page calls this: a page can also
 * show the whole matrix because the move was refused, and a later visit then
 * still needs the old view.
 */
export function forgetOldView(set: string): void {
  oldStoredView(set).remove();
}

/** Removes the view stored under the new key for the imposed set `set`, when the page shows the whole matrix. */
export function clearView(set: string): void {
  storedView(set).remove();
}
