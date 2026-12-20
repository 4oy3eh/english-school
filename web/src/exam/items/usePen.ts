import { useLingui } from "@lingui/react/macro";
import { type PointerEvent, useRef, useState } from "react";
import {
  MAX_POINTS,
  MAX_STROKES,
  MIN_STEP,
  type Point,
  type Stroke,
  pointCount,
} from "./strokes.ts";

/** A picture's size in its own pixels. */
export interface Size {
  w: number;
  h: number;
}

/** The point of `event` in picture pixels, kept on the picture. */
function pointOn(event: { clientX: number; clientY: number }, box: DOMRect, size: Size): Point {
  const x = ((event.clientX - box.left) / box.width) * size.w;
  const y = ((event.clientY - box.top) / box.height) * size.h;
  return [Math.max(0, Math.min(size.w, x)), Math.max(0, Math.min(size.h, y))];
}

/** `stroke` with the points of `moves` that are far enough from the last one. */
function extended(stroke: Stroke, moves: Point[], step: number, room: number): Stroke {
  const points = [...stroke.points];
  for (const point of moves.slice(0, Math.max(0, room))) {
    const last = points.at(-1);
    if (!last || Math.hypot(point[0] - last[0], point[1] - last[1]) >= step) {
      points.push(point);
    }
  }
  return { ...stroke, points };
}

/**
 * Pointer handlers that draw strokes of `colour` on a picture of `size`:
 * mouse, finger or pen, one pointer at a time (a second finger is
 * ignored). Points closer than `MIN_STEP` of the width are skipped; at
 * the caps a new stroke is refused and `note` says why.
 */
export function usePen(
  size: Size | undefined,
  colour: string,
  strokes: Stroke[],
  setStrokes: (change: (before: Stroke[]) => Stroke[]) => void,
) {
  const { t } = useLingui();
  const pointer = useRef<number | undefined>(undefined);
  const [note, setNote] = useState("");
  const full = t`Too many lines. Undo some or clear the picture.`;
  const onPointerDown = (event: PointerEvent<HTMLElement>) => {
    if (!size || pointer.current !== undefined || event.button !== 0) {
      return;
    }
    event.preventDefault();
    if (strokes.length >= MAX_STROKES || pointCount(strokes) >= MAX_POINTS) {
      setNote(full);
      return;
    }
    setNote("");
    event.currentTarget.setPointerCapture(event.pointerId);
    pointer.current = event.pointerId;
    const start = pointOn(event, event.currentTarget.getBoundingClientRect(), size);
    setStrokes((before) => [...before, { colour, points: [start] }]);
  };
  const onPointerMove = (event: PointerEvent<HTMLElement>) => {
    if (!size || event.pointerId !== pointer.current) {
      return;
    }
    const box = event.currentTarget.getBoundingClientRect();
    // A browser without coalesced events gives only the event itself.
    const native = event.nativeEvent;
    const coalesced = "getCoalescedEvents" in native ? native.getCoalescedEvents() : [];
    const moves = (coalesced.length ? coalesced : [event]).map((each) => pointOn(each, box, size));
    const room = MAX_POINTS - pointCount(strokes);
    setStrokes((before) => {
      const last = before.at(-1);
      return last
        ? [...before.slice(0, -1), extended(last, moves, MIN_STEP * size.w, room)]
        : before;
    });
  };
  const onPointerEnd = (event: PointerEvent<HTMLElement>) => {
    if (event.pointerId === pointer.current) {
      pointer.current = undefined;
    }
  };
  return {
    note,
    clearNote: () => setNote(""),
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp: onPointerEnd,
      onPointerCancel: onPointerEnd,
    },
  };
}
