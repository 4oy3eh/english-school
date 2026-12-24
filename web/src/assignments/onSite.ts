/** On-site tests (step 5.1a): whether one may still be started. */
import { type Assignment, TestKind } from "../api/generated/api.ts";

/**
 * Whether the teacher can still start an on-site test: it waits for
 * "Start now" or starts later.
 *
 * @param test - The test.
 * @param nowMs - The moment it is asked, in milliseconds since the epoch.
 * @returns `true` for an on-site test not started yet.
 */
export function canStartNow(test: Assignment, nowMs: number): boolean {
  return (
    test.kind === TestKind.on_site &&
    (test.starts_at == null || new Date(test.starts_at).getTime() > nowMs)
  );
}
