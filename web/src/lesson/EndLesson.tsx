import { Trans } from "@lingui/react/macro";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { buttonVariants } from "@/components/ui/button";

/**
 * "End the lesson", asked again in a dialog first: ending closes the room
 * for everyone and cannot be undone.
 */
export function EndLesson({ onEnd }: { onEnd: () => void }) {
  return (
    <AlertDialog>
      <AlertDialogTrigger className={buttonVariants({ variant: "destructive" })}>
        <Trans>End the lesson</Trans>
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            <Trans>End the lesson for everyone?</Trans>
          </AlertDialogTitle>
          <AlertDialogDescription>
            <Trans>The room closes for every student. It cannot be opened again.</Trans>
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>
            <Trans>Keep the lesson</Trans>
          </AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={onEnd}>
            <Trans>End the lesson</Trans>
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
