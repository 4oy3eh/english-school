import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { getListExamsQueryKey, useCopyExam } from "../api/generated/api.ts";

/** Copying an exam as a new draft, and whether the server refused it. */
export interface CopyAsDraft {
  /** Copies exam `id`, then opens the copy in the editor. */
  start: (id: number) => void;
  /** The server refused the last copy. */
  failed: boolean;
  /** Forgets the refusal. */
  dismiss: () => void;
}

/**
 * Copies an exam as a new one, a draft with its own files, and opens the
 * copy in the editor. Copying asks nothing first: it changes nothing that
 * exists, and the copy can be deleted.
 */
export function useCopyAsDraft(): CopyAsDraft {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [failed, setFailed] = useState(false);
  const copy = useCopyExam({
    mutation: {
      onSuccess: async (response) => {
        if (response.status !== 201) {
          setFailed(true);
          return;
        }
        await queryClient.invalidateQueries({ queryKey: getListExamsQueryKey() });
        await navigate({
          to: "/teacher/exams/$examId/edit",
          params: { examId: String(response.data.id) },
        });
      },
      onError: () => setFailed(true),
    },
  });
  return { start: (id) => copy.mutate({ id }), failed, dismiss: () => setFailed(false) };
}
