/**
 * Strokes drawn over a picture, and their answer strings. Coordinates are
 * pixels of the picture (`w` × `h`), so an answer means the same on every
 * screen. A drawing is saved in the old version's format,
 * `{"w","h","strokes":[[[x,y],…],…]}`, which its grader reads; a colouring
 * keeps each stroke's colour, `{"w","h","strokes":[{"colour","points"}]}`.
 */

/** A point `[x, y]` in picture pixels. */
export type Point = [number, number];

/** The colour of a drawing's pen. */
export const INK = "ink";

/** The colour of a colouring's eraser: paints the picture's white back. */
export const ERASER = "eraser";

/** One stroke: its colour (`INK`, `ERASER` or a palette colour) and points. */
export interface Stroke {
  colour: string;
  points: Point[];
}

/** What is drawn on a picture of `w` × `h` pixels. */
export interface Picture {
  w: number;
  h: number;
  strokes: Stroke[];
}

/** At most this many strokes (the old grader's cap is 300). */
export const MAX_STROKES = 250;

/** At most this many points in all (the old grader's cap is 5 000). */
export const MAX_POINTS = 4000;

/** At most this many characters in an answer (the old grader's cap is 300 000). */
const MAX_CHARS = 200_000;

/** Points closer than this share of the picture's width are skipped. */
export const MIN_STEP = 1 / 300;

/** The number of points in all strokes. */
export function pointCount(strokes: Stroke[]): number {
  return strokes.reduce((sum, stroke) => sum + stroke.points.length, 0);
}

/** Whether `value` is a point of two finite numbers. */
function isPoint(value: unknown): value is Point {
  return (
    Array.isArray(value) &&
    value.length === 2 &&
    value.every((coordinate) => typeof coordinate === "number" && Number.isFinite(coordinate))
  );
}

/** A stroke of either answer format, or `undefined` for anything else. */
function readStroke(value: unknown): Stroke | undefined {
  if (Array.isArray(value)) {
    return value.every(isPoint) ? { colour: INK, points: value } : undefined;
  }
  if (typeof value !== "object" || value === null) {
    return undefined;
  }
  const { colour, points } = value as { colour?: unknown; points?: unknown };
  return typeof colour === "string" && Array.isArray(points) && points.every(isPoint)
    ? { colour, points }
    : undefined;
}

/** Reads an answer of either format; `undefined` for none or a broken one. */
export function parsePicture(answer: string): Picture | undefined {
  if (!answer.trim()) {
    return undefined;
  }
  let data: unknown;
  try {
    data = JSON.parse(answer);
  } catch {
    // Not an answer of ours: shown as nothing drawn, like an empty answer.
    return undefined;
  }
  const { w, h, strokes } = (data ?? {}) as { w?: unknown; h?: unknown; strokes?: unknown };
  if (typeof w !== "number" || typeof h !== "number" || !(w > 0 && h > 0)) {
    return undefined;
  }
  if (!Array.isArray(strokes)) {
    return undefined;
  }
  const read = strokes.map(readStroke);
  return read.every((stroke) => stroke !== undefined) ? { w, h, strokes: read } : undefined;
}

/** Distance from `point` to the segment from `start` to `end`. */
function segmentDistance(point: Point, start: Point, end: Point): number {
  const dx = end[0] - start[0];
  const dy = end[1] - start[1];
  const length = dx * dx + dy * dy;
  const along = length
    ? Math.max(0, Math.min(1, ((point[0] - start[0]) * dx + (point[1] - start[1]) * dy) / length))
    : 0;
  return Math.hypot(point[0] - (start[0] + along * dx), point[1] - (start[1] + along * dy));
}

/** Ramer–Douglas–Peucker: drops points closer than `epsilon` to the line; keeps the ends. */
function simplify(points: Point[], epsilon: number): Point[] {
  if (points.length < 3) {
    return points;
  }
  const keep = points.map((_, index) => index === 0 || index === points.length - 1);
  const ranges: [number, number][] = [[0, points.length - 1]];
  for (let range = ranges.pop(); range; range = ranges.pop()) {
    const [low, high] = range;
    let farthest = -1;
    let distance = epsilon;
    for (let index = low + 1; index < high; index += 1) {
      const here = segmentDistance(
        points[index] as Point,
        points[low] as Point,
        points[high] as Point,
      );
      if (here > distance) {
        distance = here;
        farthest = index;
      }
    }
    if (farthest > 0) {
      keep[farthest] = true;
      ranges.push([low, farthest], [farthest, high]);
    }
  }
  return points.filter((_, index) => keep[index]);
}

/** A coordinate rounded to 0.1 px. */
function round(value: number): number {
  return Math.round(value * 10) / 10;
}

/** The JSON of `picture`, its strokes simplified by `epsilon` pixels. */
function encode(picture: Picture, epsilon: number, coloured: boolean): [string, number] {
  const strokes = picture.strokes.map((stroke) => ({
    colour: stroke.colour,
    points: simplify(stroke.points, epsilon).map(([x, y]): Point => [round(x), round(y)]),
  }));
  const saved = coloured ? strokes : strokes.map((stroke) => stroke.points);
  const json = JSON.stringify({ w: round(picture.w), h: round(picture.h), strokes: saved });
  return [json, pointCount(strokes)];
}

/**
 * The answer string of `picture`: a colouring keeps each stroke's colour,
 * a drawing only its points. Simplified harder until it fits the caps, as
 * the old version did; "" when nothing is drawn.
 */
export function answerOf(picture: Picture, coloured: boolean): string {
  if (!picture.strokes.length) {
    return "";
  }
  let epsilon = 0;
  for (let attempt = 0; attempt < 12; attempt += 1) {
    const [json, points] = encode(picture, epsilon, coloured);
    if (points <= MAX_POINTS && json.length <= MAX_CHARS) {
      return json;
    }
    epsilon = epsilon ? epsilon * 2 : Math.max(0.5, picture.w / 800);
  }
  // Only the ends of each stroke: within the caps, since strokes are capped.
  return encode(picture, Number.POSITIVE_INFINITY, coloured)[0];
}

/** The SVG path of a stroke; a single point becomes a dot. */
export function pathOf(points: Point[]): string {
  const [first] = points;
  if (!first) {
    return "";
  }
  const line = points.map(([x, y], index) => `${index ? "L" : "M"}${x} ${y}`).join("");
  return points.length === 1 ? `${line}L${first[0] + 0.01} ${first[1]}` : line;
}
