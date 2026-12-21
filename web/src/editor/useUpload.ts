/**
 * Uploading one picture or recording into an exam from the editor: the
 * size is checked first (the server's 50 MB), then the file is sent and
 * the exam's file list read again.
 */
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { type FileKind, getListFilesQueryKey, uploadFile } from "../api/generated/api.ts";
import { FILE_LIMIT } from "../bank/importFiles.ts";

/** The file types the chooser offers for each kind, as the server stores them. */
export const ACCEPT: Record<FileKind, string> = {
  picture: ".png,.jpg,.jpeg,.gif,.webp",
  recording: ".mp3,.m4a,.ogg,.wav",
};

/** Where the last upload stands. */
export type UploadState =
  | { step: "idle" }
  | { step: "sending" }
  | { step: "large" }
  | { step: "refused"; reason: string };

/**
 * The upload of a file into exam `examId`; `onStored` gets the name the
 * server stored it under (a name in use gets a number).
 */
export function useUpload(
  examId: number,
  onStored: (name: string) => void,
): { state: UploadState; send: (file: File) => Promise<void> } {
  const queryClient = useQueryClient();
  const [state, setState] = useState<UploadState>({ step: "idle" });
  const send = async (file: File) => {
    if (file.size > FILE_LIMIT) {
      setState({ step: "large" });
      return;
    }
    setState({ step: "sending" });
    const response = await uploadFile(examId, { file }).catch(() => null);
    if (response?.status === 201) {
      setState({ step: "idle" });
      await queryClient.invalidateQueries({ queryKey: getListFilesQueryKey(examId) });
      onStored(response.data.name);
      return;
    }
    const known = response?.status === 422 || response?.status === 413;
    setState({ step: "refused", reason: known ? response.data.reason : "" });
  };
  return { state, send };
}
