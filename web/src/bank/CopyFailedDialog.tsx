import { Trans } from "@lingui/react/macro";
import { buttonVariants } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { CopyAsDraft } from "./useCopyAsDraft.ts";

/** Says that a copy was not made and what to do. */
export function CopyFailedDialog({ copy }: { copy: CopyAsDraft }) {
  return (
    <Dialog open={copy.failed} onOpenChange={(open) => (open ? null : copy.dismiss())}>
      <DialogContent showCloseButton={false} className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>
            <Trans>The copy was not made</Trans>
          </DialogTitle>
          <DialogDescription>
            <Trans>Reload the page and copy the exam again.</Trans>
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <DialogClose className={buttonVariants({ variant: "outline" })}>
            <Trans>Close</Trans>
          </DialogClose>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
