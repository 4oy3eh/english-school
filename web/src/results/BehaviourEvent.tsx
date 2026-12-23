import { Trans } from "@lingui/react/macro";
import type { RecordedEvent } from "../api/generated/api.ts";

/** How the events name what they point at. */
export interface Naming {
  /** A question by its item id: "Reading Part 1, question 3". */
  question: (itemId: number) => string;
  /** The number of a page load, from 1 in the order they came. */
  page: (page: string) => number;
  /** The number of a browser by its id, from 1 in the order they came. */
  browser: (device: string) => number;
}

/** Milliseconds as minutes and seconds: "3:05". */
function clock(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** One recorded event: its page load, when on it, and what happened. */
export function EventRow({ event, naming }: { event: RecordedEvent; naming: Naming }) {
  const page = naming.page(event.page);
  const at = clock(event.page_ms);
  return (
    <li className="flex flex-wrap gap-x-3">
      <span className="text-muted-foreground tabular-nums">
        <Trans>
          Page load {page} · {at}
        </Trans>
      </span>
      <span>
        <EventText event={event} naming={naming} />
      </span>
    </li>
  );
}

/** What happened, in words. */
function EventText({ event, naming }: { event: RecordedEvent; naming: Naming }) {
  const chars = event.chars ?? 0;
  const question =
    event.item_id === null || event.item_id === undefined ? null : naming.question(event.item_id);
  switch (event.kind) {
    case "page_load": {
      const browser = naming.browser(event.device ?? "");
      const agent = event.user_agent ?? "";
      return (
        <>
          <Trans>Opened the test in browser {browser}</Trans>{" "}
          <span className="break-all text-muted-foreground">{agent}</span>
        </>
      );
    }
    case "hidden":
      return <Trans>Left the page: another tab or app</Trans>;
    case "visible":
      return <Trans>Came back to the page</Trans>;
    case "blur":
      return <Trans>Went to another window</Trans>;
    case "focus":
      return <Trans>Came back to the window</Trans>;
    case "answer":
      return <Trans>Answered {question}</Trans>;
    case "paste":
      return <Trans>Pasted {chars} characters copied in the test</Trans>;
    case "paste_blocked":
      return <Trans>A paste of {chars} characters from outside was refused</Trans>;
    case "insert":
      return event.scripted === true ? (
        <Trans>
          A script put {chars} characters into {question}
        </Trans>
      ) : (
        <Trans>
          {chars} characters came into {question} without typing
        </Trans>
      );
  }
}
