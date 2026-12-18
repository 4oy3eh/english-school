import { useEffect, useRef, useState } from "react";
import type { AudioView, ClientMessage } from "../api/generated/api.ts";

/** Drift between this player and the room before the player jumps. */
const TOLERANCE_MS = 1500;

/**
 * A recording that follows the room: it plays, stops and jumps when the
 * room does. A user with control who uses the player's own buttons sends
 * that to the room; without control the player goes back to the room's
 * state.
 */
export function SyncedAudio({
  src,
  audio,
  receivedAt,
  canControl,
  send,
}: {
  src: string;
  audio: AudioView;
  receivedAt: number;
  canControl: boolean;
  send: (message: ClientMessage) => void;
}) {
  const ref = useRef<HTMLAudioElement>(null);
  const [blocked, setBlocked] = useState(false);
  const expectedMs = () => audio.position_ms + (audio.playing ? performance.now() - receivedAt : 0);
  const positionMs = (element: HTMLAudioElement) => Math.round(element.currentTime * 1000);

  // Follow the room after every snapshot.
  useEffect(() => {
    const element = ref.current;
    if (!element) {
      return;
    }
    const expected = audio.position_ms + (audio.playing ? performance.now() - receivedAt : 0);
    if (Math.abs(positionMs(element) - expected) > TOLERANCE_MS) {
      element.currentTime = expected / 1000;
    }
    if (audio.playing && element.paused) {
      // Browsers refuse to play before the user touched the page.
      element.play().then(
        () => setBlocked(false),
        () => setBlocked(true),
      );
    } else if (!audio.playing && !element.paused) {
      element.pause();
    }
  }, [audio, receivedAt]);

  const onPlay = (element: HTMLAudioElement) => {
    if (audio.playing) {
      return;
    }
    if (canControl) {
      send({ type: "play", position_ms: positionMs(element) });
    } else {
      element.pause();
    }
  };
  const onPause = (element: HTMLAudioElement) => {
    if (!audio.playing || element.ended) {
      return;
    }
    if (canControl) {
      send({ type: "pause", position_ms: positionMs(element) });
    } else {
      void element.play();
    }
  };
  const onSought = (element: HTMLAudioElement) => {
    if (Math.abs(positionMs(element) - expectedMs()) <= TOLERANCE_MS) {
      return;
    }
    if (canControl) {
      send({ type: "seek", position_ms: positionMs(element) });
    } else {
      element.currentTime = expectedMs() / 1000;
    }
  };

  return (
    <div>
      <audio
        ref={ref}
        controls
        preload="auto"
        src={src}
        onPlay={(event) => onPlay(event.currentTarget)}
        onPause={(event) => onPause(event.currentTarget)}
        onSought={(event) => onSought(event.currentTarget)}
      />
      {blocked ? (
        <button
          type="button"
          onClick={() => void ref.current?.play().then(() => setBlocked(false))}
        >
          Turn on the sound
        </button>
      ) : null}
    </div>
  );
}
