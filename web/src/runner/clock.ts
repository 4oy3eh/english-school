/**
 * The runner's clock: the time left counted on the page from what the
 * server said, never from the device's clock (a phone's clock may be
 * wrong), and how the timer shows it (Cambridge's digital exam).
 */
import { useEffect, useState } from "react";
import { minutesText } from "../exam/papers.ts";

/** From this much time left the timer shows seconds too: the last 5 minutes. */
const SECONDS_FROM_MS = 5 * 60_000;

/** From this much time left the timer is red: the last minute. */
export const RED_FROM_MS = 60_000;

/** The warnings, in time left: 10 and 2 minutes (the old version's). */
export const WARNINGS_MS = [10 * 60_000, 2 * 60_000] as const;

/** How often the page counts down. */
const TICK_MS = 250;

/** What the server said about the time left, and when the page heard it. */
export interface Clock {
  /** Milliseconds left when the server answered. */
  remainingMs: number;
  /** `performance.now()` when the answer arrived. */
  at: number;
}

/** A clock read from a server's answer now. */
export function clockOf(remainingMs: number): Clock {
  return { remainingMs, at: performance.now() };
}

/** Milliseconds left on `clock`, counted down on the page, at least 0. */
export function useRemaining(clock: Clock): number {
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(performance.now()), TICK_MS);
    return () => clearInterval(timer);
  }, []);
  return Math.max(0, clock.remainingMs - (Math.max(now, clock.at) - clock.at));
}

/**
 * The timer's text: whole minutes ("42 min", rounded up, so "1 min" until
 * the end of the last minute is near), minutes and seconds ("4:05") in the
 * last 5 minutes.
 */
export function clockText(remainingMs: number, locale: string): string {
  if (remainingMs > SECONDS_FROM_MS) {
    return minutesText(Math.ceil(remainingMs / 60_000), locale);
  }
  const seconds = Math.ceil(remainingMs / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}
