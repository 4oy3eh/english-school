import { Trans } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import {
  getGetExamQueryKey,
  getListExamsQueryKey,
  useDeleteExam,
  useUnpublishExam,
} from "../api/generated/api.ts";

/** The exam a dialog is about. */
interface ExamRef {
  /** Exam id. */
  id: number;
  /** Exam title (content, never translated). */
  title: string;
}

/** Props of a dialog opened from a menu or a button. */
interface DialogProps {
  /** The exam to change. */
  exam: ExamRef;
  /** Whether the dialog is open. */
  open: boolean;
  /** Opens or closes it. */
  onOpenChange: (open: boolean) => void;
  /** Called after the change was made. */
  onDone?: () => void;
}

/** Re-reads the bank and the exam after a change. */
function useRefreshExam(id: number) {
  const queryClient = useQueryClient();
  return async () => {
    await queryClient.invalidateQueries({ queryKey: getListExamsQueryKey() });
    await queryClient.invalidateQueries({ queryKey: getGetExamQueryKey(id) });
  };
}

/** Asks before taking a published exam back to the drafts. */
export function UnpublishDialog({ exam, open, onOpenChange, onDone }: DialogProps) {
  const refresh = useRefreshExam(exam.id);
  const unpublish = useUnpublishExam({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 204) {
          onOpenChange(false);
          await refresh();
          onDone?.();
        }
      },
    },
  });
  const status = unpublish.isError ? 0 : (unpublish.data?.status ?? 204);
  const title = exam.title;
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={(next) => {
        unpublish.reset();
        onOpenChange(next);
      }}
      title={<Trans>Unpublish {title}?</Trans>}
      text={
        <Trans>
          It goes back to the drafts: no lesson can start on it until a teacher publishes it again.
        </Trans>
      }
      keep={<Trans>Keep it published</Trans>}
      act={<Trans>Unpublish</Trans>}
      pending={unpublish.isPending}
      problem={
        status === 204 ? null : status === 409 ? (
          <Trans>A lesson on this exam is open. End the lesson first.</Trans>
        ) : (
          <Trans>Unpublishing failed. Reload the page.</Trans>
        )
      }
      onAct={() => unpublish.mutate({ id: exam.id })}
    />
  );
}

/** Asks before deleting an exam for good. */
export function DeleteDialog({ exam, open, onOpenChange, onDone }: DialogProps) {
  const refresh = useRefreshExam(exam.id);
  const remove = useDeleteExam({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 204) {
          onOpenChange(false);
          await refresh();
          onDone?.();
        }
      },
    },
  });
  const status = remove.isError ? 0 : (remove.data?.status ?? 204);
  const title = exam.title;
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={(next) => {
        remove.reset();
        onOpenChange(next);
      }}
      title={<Trans>Delete {title}?</Trans>}
      text={
        <Trans>
          The exam, its pictures and its recordings are deleted for good. This cannot be undone.
        </Trans>
      }
      keep={<Trans>Keep the exam</Trans>}
      act={<Trans>Delete the exam</Trans>}
      pending={remove.isPending}
      problem={
        status === 204 ? null : status === 409 ? (
          <Trans>Students have answered it, or a lesson on it is open. Unpublish it instead.</Trans>
        ) : (
          <Trans>Deleting failed. Reload the page.</Trans>
        )
      }
      onAct={() => remove.mutate({ id: exam.id })}
    />
  );
}
