// The chip of a pinned version or of its age.

/** A chip that is green for the newest rules, and grey for older ones or an unknown age. */
export function PinMark({ word, newest }: { readonly word: string; readonly newest: boolean }) {
  return <span className={`cs-chip cs-state ${newest ? "cs-current" : "cs-quiet"}`}>{word}</span>;
}
