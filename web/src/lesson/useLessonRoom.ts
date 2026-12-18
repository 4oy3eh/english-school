import { useCallback, useEffect, useRef, useState } from "react";
import {
  type ClientMessage,
  type RoomView,
  type ServerMessage,
  getConnectUrl,
} from "../api/generated/api.ts";

/** Where the connection to the room is. */
type RoomStatus = "connecting" | "open" | "reconnecting" | "ended";

/** Longest wait between two reconnection attempts. */
const MAX_RETRY_MS = 5000;

/** The room's latest state and a way to send it messages. */
export interface LessonRoom {
  /** The latest snapshot; `null` until the first arrives. */
  room: RoomView | null;
  /** `performance.now()` when `room` arrived (to move the audio position on). */
  receivedAt: number;
  /** The reason of the last refused message, until cleared. */
  refusal: string | null;
  clearRefusal: () => void;
  status: RoomStatus;
  /** Sends a message if the connection is open; dropped otherwise (the
   * next snapshot shows the real state anyway). */
  send: (message: ClientMessage) => void;
}

/** The WebSocket URL of room `lessonId` on this page's origin. */
function socketUrl(lessonId: number): string {
  const url = new URL(getConnectUrl(lessonId), window.location.href);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  return url.toString();
}

/**
 * Joins lesson room `lessonId` over a WebSocket and keeps its latest
 * snapshot. A dropped connection is opened again (1 s, 2 s, … up to 5 s);
 * the server sends the whole state on every connect, so nothing is lost.
 * Call it only once the user may join (the page checks that over HTTP,
 * where a refusal has a status).
 */
export function useLessonRoom(lessonId: number): LessonRoom {
  const [room, setRoom] = useState<RoomView | null>(null);
  const [receivedAt, setReceivedAt] = useState(0);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [status, setStatus] = useState<RoomStatus>("connecting");
  const socketRef = useRef<WebSocket | null>(null);

  useEffect(() => {
    let stopped = false;
    let attempt = 0;
    let retry: number | undefined;
    const handle = (message: ServerMessage) => {
      if (message.type === "snapshot") {
        setRoom(message.room);
        setReceivedAt(performance.now());
      } else if (message.type === "refused") {
        setRefusal(message.reason);
      } else {
        stopped = true;
        setStatus("ended");
      }
    };
    const open = () => {
      const socket = new WebSocket(socketUrl(lessonId));
      socketRef.current = socket;
      socket.addEventListener("open", () => {
        attempt = 0;
        setStatus("open");
      });
      socket.addEventListener("message", (event) => {
        handle(JSON.parse(String(event.data)) as ServerMessage);
      });
      socket.addEventListener("close", () => {
        if (stopped) {
          return;
        }
        attempt += 1;
        setStatus("reconnecting");
        retry = window.setTimeout(open, Math.min(1000 * attempt, MAX_RETRY_MS));
      });
    };
    open();
    return () => {
      stopped = true;
      window.clearTimeout(retry);
      socketRef.current?.close();
    };
  }, [lessonId]);

  const send = useCallback((message: ClientMessage) => {
    const socket = socketRef.current;
    if (socket?.readyState === WebSocket.OPEN) {
      socket.send(JSON.stringify(message));
    }
  }, []);
  const clearRefusal = useCallback(() => setRefusal(null), []);
  return { room, receivedAt, refusal, clearRefusal, status, send };
}
