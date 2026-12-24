/**
 * The Listening paper's player (step 3.2c): one hidden audio element for
 * the whole test, so moving between parts never stops a recording. The
 * server keeps the rules (`crates/server/src/attempts/listening.rs`): the
 * player reports each start, resume, end, stop and load error, and how far
 * a play got every few seconds; the tracks it gets back say what may play.
 * Unlocked tracks play in the page's own player; only their first start is
 * reported, which opens the next track. A student's player reports over
 * HTTP; the teacher's in a mock exam lesson reports to the room (step
 * 5.1e), whose snapshots bring the tracks back.
 */
import { useEffect, useState, useSyncExternalStore } from "react";
import {
  type AttemptView,
  type PlayerEvent,
  type TrackView,
  playTrack,
} from "../api/generated/api.ts";
import { assetUrl } from "../exam/assets.ts";

/** Milliseconds of playing between two reports of how far a play got. */
const REPORT_EVERY_MS = 5000;

/** Minutes and seconds, such as "1:05". */
export function minutesSeconds(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** Why a play stopped on this page, as the panel explains it. */
export type Notice = "blocked" | "failed" | "unreachable";

/** What a part's recording panel shows. */
export type Look =
  | { kind: "waiting" }
  | { kind: "closed" }
  | { kind: "skipped" }
  | { kind: "free"; track: TrackView }
  | { kind: "playing"; positionMs: number; durationMs: number | null }
  | { kind: "stopped"; positionMs: number; notice: Notice | undefined }
  | { kind: "ready"; left: number; plays: number; again: boolean }
  | { kind: "done" };

/** How a report to the server came back. */
type Reply = "ok" | "refused" | "unreachable";

/**
 * Sends one player event of a part's recording: the tracks the server
 * gives back, `"sent"` when they come later (a room's snapshot), or why it
 * failed. It throws when the server cannot be reached.
 */
export type Report = (
  sectionId: number,
  event: PlayerEvent,
) => Promise<TrackView[] | typeof SENT | "refused">;

/** A report's reply when the tracks come later, in the room's snapshot. */
export const SENT = "sent";

/** The player of one attempt's recordings, or of a mock exam's. */
export class ListeningPlayer {
  private readonly audio = new Audio();
  private readonly listeners = new Set<() => void>();
  private readonly notices = new Map<number, Notice>();
  private readonly reportTo: Report;
  private readonly examId: number;
  private tracks: TrackView[];
  /** The track in the audio element and whether it plays now. */
  private loaded: TrackView | undefined;
  private playing = false;
  /** The position last reported, in milliseconds. */
  private reportedMs = 0;
  /** Reports go one after the other, in the order they happened. */
  private queue: Promise<unknown> = Promise.resolve();
  private version = 0;
  private second = -1;
  private volumeLevel = 1;

  /** Starts from the tracks the server gave; `reportTo` sends the events. */
  constructor(reportTo: Report, examId: number, tracks: TrackView[]) {
    this.reportTo = reportTo;
    this.examId = examId;
    this.tracks = tracks;
    this.audio.preload = "none";
  }

  /** For `useSyncExternalStore`: called after every change. */
  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** For `useSyncExternalStore`: changes with every change. */
  readonly snapshot = () => this.version;

  /** Listens to the audio element; `detach` undoes it. */
  attach() {
    this.audio.addEventListener("timeupdate", this.onTime);
    this.audio.addEventListener("loadedmetadata", this.onTime);
    this.audio.addEventListener("ended", this.onEnded);
    this.audio.addEventListener("error", this.onError);
    this.audio.addEventListener("pause", this.onPause);
  }

  /** Stops the sound and the listening: the runner closed. */
  detach() {
    this.audio.removeEventListener("timeupdate", this.onTime);
    this.audio.removeEventListener("loadedmetadata", this.onTime);
    this.audio.removeEventListener("ended", this.onEnded);
    this.audio.removeEventListener("error", this.onError);
    this.audio.removeEventListener("pause", this.onPause);
    this.playing = false;
    this.audio.pause();
  }

  /** Takes the tracks of an attempt read again. */
  sync(tracks: TrackView[]) {
    this.tracks = tracks;
    this.changed();
  }

  /** The track a part plays under, if any. */
  trackOf(sectionId: number): TrackView | undefined {
    return this.tracks.find((track) => track.section_ids.includes(sectionId));
  }

  /** The track playing now, if any. */
  playingTrack(): TrackView | undefined {
    return this.playing ? this.loaded : undefined;
  }

  /** The volume, from 0 to 1. */
  volume(): number {
    return this.volumeLevel;
  }

  /** Sets the volume, from 0 to 1. */
  setVolume(level: number) {
    this.volumeLevel = level;
    this.audio.volume = level;
    this.changed();
  }

  /** What the panel of a track shows. */
  look(track: TrackView): Look {
    if (this.playing && this.loaded?.section_id === track.section_id) {
      const duration = this.audio.duration;
      return {
        kind: "playing",
        positionMs: this.audio.currentTime * 1000,
        durationMs: Number.isFinite(duration) ? duration * 1000 : null,
      };
    }
    if (track.phase === "skipped") {
      return { kind: "skipped" };
    }
    if (track.turn !== "open") {
      return { kind: track.turn };
    }
    if (!track.locked) {
      return { kind: "free", track };
    }
    if (track.phase === "playing" || track.phase === "stopped") {
      const notice = this.notices.get(track.section_id);
      return { kind: "stopped", positionMs: track.position_ms, notice };
    }
    const left = track.plays - track.plays_started;
    if (left > 0) {
      return { kind: "ready", left, plays: track.plays, again: track.plays_started > 0 };
    }
    return { kind: "done" };
  }

  /** A new play of a locked track; called from the student's click. */
  start(track: TrackView) {
    this.begin(track, 0, { action: "start" });
  }

  /** Goes on with a stopped play where it stopped; from a click. */
  resume(track: TrackView) {
    this.begin(track, track.position_ms, { action: "resume" });
  }

  /** The first start of an unlocked track in the page's own player. */
  freeStarted(track: TrackView) {
    if (this.playing) {
      this.halt();
    }
    if (track.plays_started === 0) {
      void this.report(track.section_id, { action: "start" });
    }
  }

  /**
   * Plays `track` from `positionMs` at once (a browser plays only right
   * after a click), then reports `event`; a refusal stops it again.
   */
  private begin(track: TrackView, positionMs: number, event: PlayerEvent) {
    pauseThePagesPlayers();
    this.notices.delete(track.section_id);
    this.audio.src = assetUrl(this.examId, track.asset_id);
    this.audio.currentTime = positionMs / 1000;
    this.audio.volume = this.volumeLevel;
    this.loaded = track;
    this.playing = true;
    this.reportedMs = positionMs;
    this.changed();
    this.audio.play().catch((error: unknown) => this.refusedToPlay(track, error));
    void this.report(track.section_id, event).then((reply) => {
      if (reply !== "ok" && this.loaded === track) {
        this.halt();
        if (reply === "unreachable") {
          this.notices.set(track.section_id, "unreachable");
        }
        this.changed();
      }
    });
  }

  /**
   * The browser would not play: without a click before or after an
   * interruption (`NotAllowedError`) the play stopped; a file it cannot
   * play (`NotSupportedError`, which may come before the `error` event) is
   * a load error. A newer play replacing it (`AbortError`) is neither.
   */
  private refusedToPlay(track: TrackView, error: unknown) {
    if (error instanceof DOMException && error.name === "AbortError") {
      return;
    }
    if (this.loaded !== track || !this.playing) {
      return;
    }
    if (error instanceof DOMException && error.name === "NotAllowedError") {
      console.warn("The browser did not play the recording", error);
      this.playing = false;
      this.notices.set(track.section_id, "blocked");
      void this.report(track.section_id, { action: "stopped", position_ms: this.positionMs() });
      this.changed();
    } else {
      this.failed(error);
    }
  }

  private readonly onTime = () => {
    const second = Math.floor(this.audio.currentTime);
    if (second !== this.second) {
      this.second = second;
      this.changed();
    }
    const position = this.positionMs();
    if (this.playing && this.loaded && position - this.reportedMs >= REPORT_EVERY_MS) {
      this.reportedMs = position;
      void this.report(this.loaded.section_id, { action: "progress", position_ms: position });
    }
  };

  private readonly onEnded = () => {
    if (this.loaded && this.playing) {
      this.playing = false;
      void this.report(this.loaded.section_id, { action: "ended" });
      this.changed();
    }
  };

  private readonly onError = () => this.failed(this.audio.error);

  /** A load error of the play under way: reported once, it stops the play. */
  private failed(error: unknown) {
    if (this.loaded && this.playing) {
      console.warn("The recording did not load", error);
      this.playing = false;
      this.notices.set(this.loaded.section_id, "failed");
      const event: PlayerEvent = { action: "error", position_ms: this.positionMs() };
      void this.report(this.loaded.section_id, event);
      this.changed();
    }
  }

  /** A pause the player did not ask for: the browser or the system stopped it. */
  private readonly onPause = () => {
    if (!this.loaded || !this.playing || this.audio.ended || this.audio.error) {
      return;
    }
    this.playing = false;
    this.notices.set(this.loaded.section_id, "blocked");
    const event: PlayerEvent = { action: "stopped", position_ms: this.positionMs() };
    void this.report(this.loaded.section_id, event);
    this.changed();
  };

  /** Stops the sound without a report (the server refused, or another plays). */
  private halt() {
    this.playing = false;
    this.audio.pause();
  }

  /** Where the play is, in whole milliseconds within the server's range. */
  private positionMs(): number {
    const position = Math.round(this.audio.currentTime * 1000);
    return Number.isFinite(position) ? Math.max(0, position) : 0;
  }

  /** Sends `event` after the reports before it; takes the tracks it returns. */
  private report(sectionId: number, event: PlayerEvent): Promise<Reply> {
    const sent = this.queue.then(() => this.send(sectionId, event));
    this.queue = sent;
    return sent;
  }

  private async send(sectionId: number, event: PlayerEvent): Promise<Reply> {
    try {
      const reply = await this.reportTo(sectionId, event);
      if (reply === "refused") {
        console.warn("The server refused a report of the recording", event);
        return "refused";
      }
      if (reply !== SENT) {
        this.tracks = reply;
        this.changed();
      }
      return "ok";
    } catch (error) {
      console.warn("Could not report the recording", event, error);
      return "unreachable";
    }
  }

  private changed() {
    this.version += 1;
    for (const listener of this.listeners) {
      listener();
    }
  }
}

/** Pauses the page's own players (an instructions clip, an unlocked track). */
function pauseThePagesPlayers() {
  for (const element of document.querySelectorAll("audio")) {
    element.pause();
  }
}

/**
 * A player kept for the component's life and in step with `tracks` as the
 * server sends them again; the component renders again on each change.
 *
 * @param create - Makes the player, once.
 * @param tracks - The tracks as the server sent them last.
 * @returns The player.
 */
export function usePlayer(create: () => ListeningPlayer, tracks: TrackView[]): ListeningPlayer {
  const [player] = useState(create);
  useEffect(() => {
    player.attach();
    return () => player.detach();
  }, [player]);
  useEffect(() => player.sync(tracks), [player, tracks]);
  useSyncExternalStore(player.subscribe, player.snapshot);
  return player;
}

/**
 * The player of a running attempt, kept for the runner's life and in step
 * with the attempt when it is read again; it reports over HTTP.
 */
export function useListening(attempt: AttemptView): ListeningPlayer {
  const report: Report = async (sectionId, event) => {
    const response = await playTrack(attempt.id, sectionId, event);
    return response.status === 200 ? response.data : "refused";
  };
  return usePlayer(
    () => new ListeningPlayer(report, attempt.exam_id, attempt.tracks),
    attempt.tracks,
  );
}
