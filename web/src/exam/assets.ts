import { getGetAssetUrl } from "../api/generated/api.ts";

/** URL of a picture or recording of exam `examId`. */
export function assetUrl(examId: number, name: string): string {
  return getGetAssetUrl(examId, encodeURIComponent(name));
}

/**
 * The classes of every picture in an exam: its own shape at any size.
 * `w-auto h-auto` matter: a picture in a flex column would otherwise be
 * stretched to the column's width while its height stays capped.
 */
export const IMAGE = "block h-auto max-h-80 w-auto max-w-full rounded-md";

/**
 * The classes of a picture option of a pool above the questions (a Young
 * Learners word box), and of each question's own picture in such a part:
 * one width for both (`w-pool-picture`, two side by side on a phone), so a
 * question's picture is as large as the options it is matched with.
 */
export const POOL_PICTURE = "block h-auto w-pool-picture max-w-full object-contain rounded-md";

/**
 * The classes of a question's own picture, and of the example's, in a part
 * whose pool of pictures sits beside the questions (Movers Listening Part
 * 3): the width of the pool's pictures in its column (`w-pool-side`).
 */
export const SIDE_POOL_PICTURE = "block h-auto w-pool-side max-w-full object-contain rounded-md";
