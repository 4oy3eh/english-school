import { useState } from "react";

/** The browser's key of an attempt's flags. */
function keyOf(attemptId: number): string {
  return `test-flags:${attemptId}`;
}

/** The items flagged on this browser, read from its storage. */
function storedFlags(attemptId: number): ReadonlySet<number> {
  const stored = localStorage.getItem(keyOf(attemptId));
  try {
    const parsed: unknown = stored === null ? [] : JSON.parse(stored);
    return new Set(Array.isArray(parsed) ? parsed.filter((id) => typeof id === "number") : []);
  } catch (error) {
    console.warn("Ignoring unreadable flags of attempt", attemptId, error);
    return new Set();
  }
}

/**
 * The questions a student flagged to come back to ("Review later"), kept in
 * this browser only (owner, 2026-12-21): a personal note, lost on another
 * device, like the highlights.
 */
export function useFlags(attemptId: number) {
  const [flags, setFlags] = useState(() => storedFlags(attemptId));
  return {
    flags,
    toggle: (itemId: number) => {
      const next = new Set(flags);
      if (!next.delete(itemId)) {
        next.add(itemId);
      }
      localStorage.setItem(keyOf(attemptId), JSON.stringify([...next]));
      setFlags(next);
    },
  };
}
