import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { cn } from "cn";
import { Problem } from "@/components/states/Problem";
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
import { type Assignment, getListAssignmentsQueryKey, useNewLink } from "../api/generated/api.ts";

/** Draws new words for the test's link; the list is read again, so the dialog shows the new one. */
function useRenewLink(onDone: () => void) {
  const queryClient = useQueryClient();
  return useNewLink({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 200) {
          await queryClient.invalidateQueries({ queryKey: getListAssignmentsQueryKey() });
          onDone();
        }
      },
    },
  });
}

/**
 * The link the teacher sends to a test's students: they pick their name
 * and make up a password (step 5.1i). It reads well but cannot be guessed
 * (`winter-2026/a2-0900-green-apple`); "New link" draws new words when it
 * reached the wrong people. The address shows in a field to copy by hand
 * too: the clipboard needs a secure page, which the classroom address over
 * plain HTTP is not.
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
  const renew = useRenewLink(() => setCopied(false));
  // The address of the test's list of names on this server.
  const link = test.link == null ? "" : new URL(`/${test.link}`, window.location.origin).href;
  // `isSecureContext` is false on a plain-HTTP classroom address, where the
  // clipboard API is absent.
  const canCopy = window.isSecureContext && link !== "";
  const copy = async () => {
    await navigator.clipboard.writeText(link);
    setCopied(true);
  };
  const renewFailed = renew.isError || (renew.data !== undefined && renew.data.status !== 200);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setCopied(false);
        renew.reset();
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
        <p className="text-sm text-muted-foreground">
          <Trans>
            If the link reached the wrong people, make a new one: the old link stops working. The
            name in it changes in the test's form.
          </Trans>
        </p>
        {renewFailed ? (
          <Problem>
            <Trans>The new link was not made. Reload the page and try again.</Trans>
          </Problem>
        ) : null}
        <DialogFooter>
          <DialogClose className={cn(buttonVariants({ variant: "outline" }))}>
            <Trans>Close</Trans>
          </DialogClose>
          <Button
            variant="outline"
            disabled={renew.isPending}
            onClick={() => renew.mutate({ id: test.id })}
          >
            <Trans>New link</Trans>
          </Button>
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
