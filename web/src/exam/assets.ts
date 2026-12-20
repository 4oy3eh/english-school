import { getGetAssetUrl } from "../api/generated/api.ts";

/** URL of a picture or recording of exam `examId`. */
export function assetUrl(examId: number, name: string): string {
  return getGetAssetUrl(examId, encodeURIComponent(name));
}

/** The classes of every picture in an exam. */
export const IMAGE = "block max-h-80 max-w-full rounded-md";
