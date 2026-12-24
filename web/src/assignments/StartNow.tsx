import { Trans } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import {
  type Assignment,
  getListAssignmentsQueryKey,
  useStartAssignment,
} from "../api/generated/api.ts";

/** Asks before "Start now": everyone's time of an on-site test starts at once. */
export function StartNowDialog({
  test,
  minutes,
  open,
  onOpenChange,
}: {
  test: Assignment;
  minutes: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const queryClient = useQueryClient();
  const start = useStartAssignment({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 204) {
          onOpenChange(false);
          await queryClient.invalidateQueries({ queryKey: getListAssignmentsQueryKey() });
        }
      },
    },
  });
  const status = start.data?.status;
  const title = test.title;
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={(next) => (start.reset(), onOpenChange(next))}
      title={<Trans>Start {title} now?</Trans>}
      text={
        <Trans>
          Everyone's time starts now: {minutes}. A student who joins later has less time.
        </Trans>
      }
      keep={<Trans>Not yet</Trans>}
      act={<Trans>Start now</Trans>}
      variant="default"
      pending={start.isPending}
      problem={
        status === 409 ? (
          <Trans>The test has started already. Reload the page.</Trans>
        ) : start.isError || (status !== undefined && status !== 204) ? (
          <Trans>The test was not started. Reload the page and try again.</Trans>
        ) : null
      }
      onAct={() => start.mutate({ id: test.id })}
    />
  );
}
