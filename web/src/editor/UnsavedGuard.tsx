import { Trans } from "@lingui/react/macro";
import { useBlocker } from "@tanstack/react-router";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { useSaveRegistry } from "./saves.ts";

/**
 * Keeps the teacher from losing changes: leaving the editor first sends
 * what is not saved yet, and only when the server does not take it asks
 * whether to stay. Closing or reloading the tab with unsaved changes gets
 * the browser's own question.
 */
export function UnsavedGuard() {
  const registry = useSaveRegistry();
  const blocker = useBlocker({
    shouldBlockFn: async () => registry.unsaved() > 0 && !(await registry.flushAll()),
    enableBeforeUnload: () => registry.unsaved() > 0,
    withResolver: true,
  });
  return (
    <AlertDialog
      open={blocker.status === "blocked"}
      onOpenChange={(open) => {
        if (!open) {
          blocker.reset?.();
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            <Trans>Leave the editor?</Trans>
          </AlertDialogTitle>
          <AlertDialogDescription>
            <Trans>
              Some changes did not reach the server. If you leave now, they are lost; if you stay,
              press “Retry” next to them.
            </Trans>
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>
            <Trans>Stay in the editor</Trans>
          </AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={() => blocker.proceed?.()}>
            <Trans>Leave without them</Trans>
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
