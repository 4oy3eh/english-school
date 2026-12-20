import { Trans, useLingui } from "@lingui/react/macro";
import { Download, EllipsisVertical, EyeOff, Trash2 } from "lucide-react";
import { useState } from "react";
import { cn } from "cn";
import { buttonVariants } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { type ExamSummary, getExportExamUrl } from "../api/generated/api.ts";
import { DeleteDialog, UnpublishDialog } from "./ExamDialogs.tsx";

/** The dialogs the menu opens. */
const UNPUBLISH = "unpublish";
const DELETE = "delete";
type DialogName = typeof UNPUBLISH | typeof DELETE;

/**
 * The menu of one exam in the bank: export it as a `.zip`, unpublish a
 * published one, delete one no student answered. Unpublish and delete ask
 * first in a dialog.
 */
export function ExamActions({ exam }: { exam: ExamSummary }) {
  const { t } = useLingui();
  const [dialog, setDialog] = useState<DialogName | null>(null);
  const title = exam.title;
  const openChange = (which: DialogName) => (open: boolean) => setDialog(open ? which : null);
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          aria-label={t`Actions for ${title}`}
          className={cn(buttonVariants({ variant: "ghost", size: "icon" }))}
        >
          <EllipsisVertical aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent className="min-w-56">
          <DropdownMenuItem
            onClick={() => window.location.assign(getExportExamUrl(exam.id))}
            className="items-start"
          >
            <Download aria-hidden className="mt-0.5" />
            <span className="flex flex-col">
              <Trans>Export (.zip)</Trans>
              <span className="text-xs">
                <Trans>The answer key is inside</Trans>
              </span>
            </span>
          </DropdownMenuItem>
          {exam.status === "published" ? (
            <DropdownMenuItem onClick={() => setDialog(UNPUBLISH)}>
              <EyeOff aria-hidden />
              <Trans>Unpublish</Trans>
            </DropdownMenuItem>
          ) : null}
          <DropdownMenuItem
            variant="destructive"
            disabled={exam.answered}
            onClick={() => setDialog(DELETE)}
            className="items-start"
          >
            <Trash2 aria-hidden className="mt-0.5" />
            <span className="flex flex-col">
              <Trans>Delete</Trans>
              {exam.answered ? (
                <span className="text-xs">
                  <Trans>Students have answered it</Trans>
                </span>
              ) : null}
            </span>
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <UnpublishDialog
        exam={exam}
        open={dialog === UNPUBLISH}
        onOpenChange={openChange(UNPUBLISH)}
      />
      <DeleteDialog exam={exam} open={dialog === DELETE} onOpenChange={openChange(DELETE)} />
    </>
  );
}
