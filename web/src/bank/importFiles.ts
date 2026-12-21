/**
 * The files of an exam import, checked in the browser against the server's
 * limits (`crates/server/src/exams/upload.rs`) before anything is sent.
 */

/** Largest picture or recording, in bytes. */
export const FILE_LIMIT = 50 * 1024 * 1024;

/** Largest import: the exam file and every other file together, in bytes. */
const UPLOAD_LIMIT = 300 * 1024 * 1024;

/** Extensions the server stores (SVG is left out: it can carry script). */
const ASSET_EXTENSIONS = new Set(["png", "jpg", "jpeg", "gif", "webp", "mp3", "m4a", "ogg", "wav"]);

/** Whether `file` is a picture or recording the server can store. */
function isAsset(file: File): boolean {
  const extension = file.name.split(".").pop()?.toLowerCase() ?? "";
  return ASSET_EXTENSIONS.has(extension);
}

/** Whether `file` is an archive, such as an export chosen as it is. */
export function isZip(file: File): boolean {
  return file.name.toLowerCase().endsWith(".zip");
}

/**
 * The chosen files and the files of a chosen folder, one per name: a
 * folder's other files (notes, the exam file itself) are left out.
 */
export function mergeAssets(files: readonly File[], folder: readonly File[]): File[] {
  const byName = new Map<string, File>();
  for (const file of [...files, ...folder.filter(isAsset)]) {
    if (!byName.has(file.name)) {
      byName.set(file.name, file);
    }
  }
  return [...byName.values()];
}

/** What is too large in an import. */
export interface SizeCheck {
  /** Bytes of every file together. */
  total: number;
  /** Names of the files over {@link FILE_LIMIT}. */
  tooLarge: string[];
  /** Whether {@link total} is over {@link UPLOAD_LIMIT}. */
  overTotal: boolean;
}

/** Checks the sizes of `exam` and `assets` against the limits. */
export function checkSizes(exam: File | null, assets: readonly File[]): SizeCheck {
  const all = exam === null ? assets : [exam, ...assets];
  const total = all.reduce((sum, file) => sum + file.size, 0);
  return {
    total,
    tooLarge: all.filter((file) => file.size > FILE_LIMIT).map((file) => file.name),
    overTotal: total > UPLOAD_LIMIT,
  };
}

/** `bytes` in megabytes for `locale`, such as "23.4 MB". */
export function sizeText(bytes: number, locale: string): string {
  const format = new Intl.NumberFormat(locale, {
    style: "unit",
    unit: "megabyte",
    maximumFractionDigits: 1,
  });
  return format.format(bytes / (1024 * 1024));
}
