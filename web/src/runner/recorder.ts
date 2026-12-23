/**
 * The integrity events of a running attempt (step 3.4a) and their sending:
 * numbered per page load, so an event sent twice is kept once; sent in
 * batches every few seconds and at once when the page is hidden; kept in
 * this browser until the server took them, so the next load sends what a
 * closed page could not. Each page load keeps its own queue and takes over
 * the queues it finds: a second tab of the same test only sends some
 * events twice, which the server keeps once. Records only: the rules that read the events are
 * the server's (step 3.4b).
 */
import { type EventInput, recordEvents } from "../api/generated/api.ts";

/** How often the queue is sent. */
const SEND_EVERY_MS = 5000;

/** Most events in one request (the server takes 200). */
const BATCH_SIZE = 200;

/** Most events waiting; the oldest go beyond it. */
const MAX_QUEUE = 2000;

/** The first wait before a failed send is tried again; it doubles each time. */
const FIRST_RETRY_MS = 1000;

/** The longest wait between two tries of a failed send. */
const MAX_RETRY_MS = 30_000;

/** Where this browser keeps its id. */
const DEVICE_KEY = "integrity:device";

/** An event with the page load it belongs to. */
interface Queued {
  /** The page load's id. */
  page: string;
  /** The event. */
  event: EventInput;
}

/** What an event says, without its number and time. */
export type Recorded = Omit<EventInput, "seq" | "page_ms">;

/**
 * A random id of 32 hex digits. `crypto.getRandomValues` works on the
 * classroom network's plain `http` too, where `crypto.randomUUID` does not.
 */
export function randomId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return [...bytes].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** This browser's id, kept in its storage; a new one when storage fails. */
function deviceId(): string {
  try {
    const kept = localStorage.getItem(DEVICE_KEY);
    if (kept !== null && /^[a-f0-9]{32}$/.test(kept)) {
      return kept;
    }
    const made = randomId();
    localStorage.setItem(DEVICE_KEY, made);
    return made;
  } catch {
    return randomId();
  }
}

/** The events of one attempt on this page load, and their sending. */
export class EventRecorder {
  private readonly attemptId: number;
  private readonly page = randomId();
  private readonly prefix: string;
  private queue: Queued[];
  private seq = 0;
  private sending = false;
  private failures = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** Starts with what an earlier page left unsent and records the load. */
  constructor(attemptId: number) {
    this.attemptId = attemptId;
    this.prefix = `integrity:events:${attemptId}:`;
    this.queue = this.adopt();
    this.record({ kind: "page_load", device: deviceId() });
  }

  /** Records an event now. */
  record(what: Recorded): void {
    const event: EventInput = { ...what, seq: this.seq, page_ms: Math.round(performance.now()) };
    this.seq += 1;
    this.queue.push({ page: this.page, event });
    if (this.queue.length > MAX_QUEUE) {
      console.warn("Integrity events dropped:", this.queue.length - MAX_QUEUE);
      this.queue = this.queue.slice(-MAX_QUEUE);
    }
    this.persist();
    this.schedule(SEND_EVERY_MS);
  }

  /**
   * Sends the queue now, the request outliving the page (`keepalive`): the
   * page is being hidden and may never come back.
   */
  sendNow(): void {
    clearTimeout(this.timer);
    this.timer = undefined;
    void this.send(true);
  }

  /** Stops the timer; what is queued stays in storage for the next load. */
  stop(): void {
    clearTimeout(this.timer);
    this.timer = undefined;
  }

  /** Sends the queue after `wait` unless a send is already planned. */
  private schedule(wait: number): void {
    if (this.timer === undefined && this.queue.length > 0) {
      this.timer = setTimeout(() => {
        this.timer = undefined;
        void this.send(false);
      }, wait);
    }
  }

  /** Sends the first batch (events of one page) and goes on with the rest. */
  private async send(keepalive: boolean): Promise<void> {
    const first = this.queue[0];
    if (this.sending || first === undefined) {
      return;
    }
    const batch = this.queue.slice(0, BATCH_SIZE).filter((each) => each.page === first.page);
    this.sending = true;
    let status: number | "network";
    try {
      const events = batch.map((each) => each.event);
      status = (await recordEvents(this.attemptId, { page: first.page, events }, { keepalive }))
        .status;
    } catch (error) {
      console.warn("Could not send the integrity events", error);
      status = "network";
    }
    this.sending = false;
    this.settle(batch, status);
  }

  /** What follows a send: the next batch, a retry, or the batch dropped. */
  private settle(batch: Queued[], status: number | "network"): void {
    if (status === "network" || status >= 500) {
      this.failures += 1;
      this.schedule(Math.min(FIRST_RETRY_MS * 2 ** (this.failures - 1), MAX_RETRY_MS));
      return;
    }
    if (status !== 204) {
      console.error("The server refused integrity events with", status);
    }
    this.failures = 0;
    const sent = new Set(batch);
    this.queue = this.queue.filter((each) => !sent.has(each));
    this.persist();
    if (this.queue.length > 0) {
      void this.send(false);
    }
  }

  /** Keeps the queue in this browser's storage (nothing when it fails). */
  private persist(): void {
    const key = this.prefix + this.page;
    try {
      if (this.queue.length === 0) {
        localStorage.removeItem(key);
      } else {
        localStorage.setItem(key, JSON.stringify(this.queue));
      }
    } catch (error) {
      console.warn("Could not keep the integrity events", error);
    }
  }

  /**
   * The queues other page loads of this attempt left in storage, taken
   * over: removed there, sent from here. A page still open writes its
   * queue again at its next change.
   */
  private adopt(): Queued[] {
    const adopted: Queued[] = [];
    try {
      const keys = Object.keys(localStorage).filter((key) => key.startsWith(this.prefix));
      for (const key of keys) {
        const kept: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
        localStorage.removeItem(key);
        adopted.push(...(Array.isArray(kept) ? kept.filter(isQueued) : []));
      }
    } catch (error) {
      console.warn("Could not read the unsent integrity events", error);
    }
    return adopted.slice(-MAX_QUEUE);
  }
}

/** Whether `value` looks like a queued event read back from storage. */
function isQueued(value: unknown): value is Queued {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const { page, event } = value as Partial<Queued>;
  return typeof page === "string" && typeof event === "object" && event !== null;
}
