import type { RecordedEvent } from "../api/generated/api.ts";

/**
 * The kinds that say where the student was: moves between parts, questions
 * opened and paragraphs of a long text on screen.
 */
const VIEW_KINDS: ReadonlySet<RecordedEvent["kind"]> = new Set(["part", "open", "para"]);

/** Whether `event` says where the student was; they are many, so lists hide them unless asked. */
export function isView(event: RecordedEvent): boolean {
  return VIEW_KINDS.has(event.kind);
}
