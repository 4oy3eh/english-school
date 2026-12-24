/**
 * The answers of a running attempt and their saving: one queue per item,
 * each change with the next revision, one request per item at a time,
 * retries with a growing wait while the network or the server fails.
 */
import { type AttemptTime, type SavedAnswer, saveAnswer } from "../api/generated/api.ts";

/** Where the attempt's answers stand, as the bar shows it. */
export type SaveState = "saved" | "saving" | "failed";

/** The first wait before a failed save is sent again; it doubles each time. */
const FIRST_RETRY_MS = 1000;

/** The longest wait between two tries of a failed save. */
const MAX_RETRY_MS = 30_000;

/** One item's answer and how far its saving got. */
interface Entry {
  /** The answer shown ("" for none). */
  answer: string;
  /** The revision of `answer`: one more than the last change's. */
  revision: number;
  /** The newest revision the server took. */
  savedRevision: number;
  /** Whether a request for this item is on its way. */
  sending: boolean;
  /** Tries that failed in a row (network or server error). */
  failures: number;
  /** The next try after a failure. */
  retry: ReturnType<typeof setTimeout> | undefined;
  /** The server refused the answer in a way a retry cannot change. */
  refused: boolean;
}

/** What the saver tells the page. */
export interface SaverEvents {
  /** A save came back with the attempt's time. */
  onTime: (time: AttemptTime) => void;
  /** The server refused a save because the attempt's time stopped (`409`). */
  onStopped: () => void;
}

/** The answers of one attempt, kept on the page and saved to the server. */
export class AnswerSaver {
  private readonly entries = new Map<number, Entry>();
  private readonly listeners = new Set<() => void>();
  private readonly attemptId: number;
  private version = 0;
  private stopped = false;
  private events: SaverEvents = { onTime: () => {}, onStopped: () => {} };

  /** Starts from the answers the server has. */
  constructor(attemptId: number, saved: SavedAnswer[]) {
    this.attemptId = attemptId;
    for (const each of saved) {
      this.entries.set(each.item_id, {
        ...newEntry(),
        answer: each.answer,
        revision: each.revision,
        savedRevision: each.revision,
      });
    }
  }

  /** The answer shown for an item ("" for none). */
  answerOf(itemId: number): string {
    return this.entries.get(itemId)?.answer ?? "";
  }

  /** Sets what the saver tells the page (the page's latest handlers). */
  listen(events: SaverEvents): void {
    this.events = events;
  }

  /** Changes an item's answer and sends it; nothing once the time stopped. */
  set(itemId: number, answer: string): void {
    const entry = this.entries.get(itemId) ?? newEntry();
    if (this.stopped || entry.answer === answer) {
      return;
    }
    this.entries.set(itemId, entry);
    entry.answer = answer;
    entry.revision += 1;
    entry.refused = false;
    this.changed();
    void this.send(itemId);
  }

  /** Where the answers stand: all saved, some on their way, or some failing. */
  state(): SaveState {
    const unsaved = [...this.entries.values()].filter(
      (entry) => entry.revision > entry.savedRevision,
    );
    if (unsaved.some((entry) => entry.refused || (entry.failures > 0 && !entry.sending))) {
      return "failed";
    }
    return unsaved.length > 0 ? "saving" : "saved";
  }

  /**
   * Sends every unsaved answer now, failing ones too, and resolves once no
   * request is on its way: before a submit and when the time runs out.
   */
  async flush(): Promise<SaveState> {
    for (const [itemId, entry] of this.entries) {
      clearTimeout(entry.retry);
      entry.retry = undefined;
      void this.send(itemId);
    }
    await this.idle();
    return this.state();
  }

  /** Stops saving: the attempt ended. */
  stop(): void {
    this.stopped = true;
    for (const entry of this.entries.values()) {
      clearTimeout(entry.retry);
    }
  }

  /** Calls `listener` on every change; returns the unsubscribe. */
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** A number that changes with every change, for `useSyncExternalStore`. */
  snapshot = (): number => this.version;

  /** Sends an item's newest answer unless a request or a retry is pending. */
  private async send(itemId: number): Promise<void> {
    const entry = this.entries.get(itemId);
    if (
      entry === undefined ||
      this.stopped ||
      entry.sending ||
      entry.retry !== undefined ||
      entry.refused ||
      entry.revision <= entry.savedRevision
    ) {
      return;
    }
    entry.sending = true;
    this.changed();
    const revision = entry.revision;
    let status: number | "network";
    try {
      const response = await saveAnswer(this.attemptId, itemId, { answer: entry.answer, revision });
      status = response.status;
      if (response.status === 200) {
        this.events.onTime(response.data);
      }
    } catch (error) {
      console.warn("Could not save the answer to item", itemId, error);
      status = "network";
    }
    entry.sending = false;
    this.settle(itemId, entry, revision, status);
  }

  /** What follows a save's answer: the next revision, a retry, or a stop. */
  private settle(itemId: number, entry: Entry, revision: number, status: number | "network") {
    if (status === 200) {
      entry.savedRevision = Math.max(entry.savedRevision, revision);
      entry.failures = 0;
      void this.send(itemId);
    } else if (status === 409) {
      this.stop();
      this.events.onStopped();
    } else if (status === "network" || status >= 500 || status === 423) {
      // `423`: the teacher leads the parts and shows another one; the answer
      // is kept and tried again, so it saves once they come back to it.
      entry.failures += 1;
      const wait = Math.min(FIRST_RETRY_MS * 2 ** (entry.failures - 1), MAX_RETRY_MS);
      entry.retry = setTimeout(() => {
        entry.retry = undefined;
        void this.send(itemId);
      }, wait);
    } else {
      console.error("The server refused the answer to item", itemId, "with", status);
      entry.refused = true;
    }
    this.changed();
  }

  /** Resolves once no request is on its way. */
  private idle(): Promise<void> {
    return new Promise((resolve) => {
      const check = () => {
        if (![...this.entries.values()].some((entry) => entry.sending)) {
          unsubscribe();
          resolve();
        }
      };
      const unsubscribe = this.subscribe(check);
      check();
    });
  }

  /** Tells the listeners something changed. */
  private changed(): void {
    this.version += 1;
    for (const listener of this.listeners) {
      listener();
    }
  }
}

/** An item nobody answered yet. */
function newEntry(): Entry {
  return {
    answer: "",
    revision: 0,
    savedRevision: 0,
    sending: false,
    failures: 0,
    retry: undefined,
    refused: false,
  };
}
