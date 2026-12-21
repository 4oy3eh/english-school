/**
 * The editor's changes of structure (add, delete, move a section or a
 * question): one at a time, then the exam is read again; a refusal is
 * kept so the page can say the change was not made.
 */
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { getGetExamQueryKey, getListExamsQueryKey } from "../api/generated/api.ts";

/** Re-reads the exam and the bank after a change of exam `examId`. */
export function useRefreshExam(examId: number): () => Promise<void> {
  const queryClient = useQueryClient();
  return async () => {
    await queryClient.invalidateQueries({ queryKey: getGetExamQueryKey(examId) });
    await queryClient.invalidateQueries({ queryKey: getListExamsQueryKey() });
  };
}

/** A change in progress, its outcome and how to run one. */
export interface Change {
  /** Whether a change is on its way. */
  pending: boolean;
  /** Whether the last change was refused or did not reach the server. */
  failed: boolean;
  /**
   * Sends `request`; on a 2xx answer re-reads the exam and resolves to
   * the answer, else to `null`.
   */
  run: <R extends { status: number }>(request: () => Promise<R>) => Promise<R | null>;
}

/** Runs structural changes of exam `examId` (see {@link Change}). */
export function useChange(examId: number): Change {
  const refresh = useRefreshExam(examId);
  const [pending, setPending] = useState(false);
  const [failed, setFailed] = useState(false);
  const run = async <R extends { status: number }>(request: () => Promise<R>) => {
    setPending(true);
    const response = await request().catch(() => null);
    const done = response !== null && response.status >= 200 && response.status < 300;
    setFailed(!done);
    if (done) {
      await refresh();
    }
    setPending(false);
    return done ? response : null;
  };
  return { pending, failed, run };
}
