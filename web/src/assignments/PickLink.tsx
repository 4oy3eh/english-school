import { Trans, useLingui } from "@lingui/react/macro";
import { useState } from "react";
import { cn } from "cn";
import { Button, buttonVariants } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { Assignment } from "../api/generated/api.ts";

/**
 * The link the teacher sends to a test's students: they pick their name
 * and make up a password (step 5.1i). The address shows in a field to copy
 * by hand too: the clipboard needs a secure page, which the classroom
 * address over plain HTTP is not.
 */
export function PickLinkDialog({
  test,
  open,
  onOpenChange,
}: {
  test: Assignment;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useLingui();
  const [copied, setCopied] = useState(false);
  // The address of the test's list of names on this server.
  const path = `/pick/${test.id}`;
  const link = new URL(path, window.location.origin).href;
  // `isSecureContext` is false on a plain-HTTP classroom address, where the
  // clipboard API is absent.
  const canCopy = window.isSecureContext;
  const copy = async () => {
    await navigator.clipboard.writeText(link);
    setCopied(true);
  };
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setCopied(false);
        onOpenChange(next);
      }}
    >
      <DialogContent showCloseButton={false} className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            <Trans>Students' link</Trans>
          </DialogTitle>
          <DialogDescription>
            <Trans>
              Send it to the test's students. Each picks their name and makes up a password; the
              link works while the test is open.
            </Trans>
          </DialogDescription>
        </DialogHeader>
        <Input
          readOnly
          value={link}
          aria-label={t`Link`}
          onFocus={(event) => event.target.select()}
        />
        <DialogFooter>
          <DialogClose className={cn(buttonVariants({ variant: "outline" }))}>
            <Trans>Close</Trans>
          </DialogClose>
          {canCopy ? (
            <Button onClick={() => void copy()}>
              {copied ? <Trans>Copied</Trans> : <Trans>Copy the link</Trans>}
            </Button>
          ) : null}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
