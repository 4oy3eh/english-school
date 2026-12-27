import type { ReactNode } from "react";
import { Problem } from "@/components/states/Problem";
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

/**
 * A question before a step that cannot be undone or affects others
 * (docs/DESIGN.md): the outcomes as the buttons (`keep` closes it, `act`
 * takes the step, red unless `variant` is `default`), and what went wrong
 * inside the dialog.
 */
export function ConfirmDialog({
  open,
  onOpenChange,
  title,
  text,
  keep,
  act,
  variant = "destructive",
  pending,
  problem,
  onAct,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: ReactNode;
  text: ReactNode;
  keep: ReactNode;
  act: ReactNode;
  variant?: "destructive" | "default";
  pending: boolean;
  problem: ReactNode;
  onAct: () => void;
}) {
  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          <AlertDialogDescription>{text}</AlertDialogDescription>
        </AlertDialogHeader>
        {problem === null ? null : <Problem>{problem}</Problem>}
        {/* Two long outcomes (Russian, Ukrainian) wrap instead of leaving the dialog. */}
        <AlertDialogFooter className="sm:flex-wrap">
          <AlertDialogCancel>{keep}</AlertDialogCancel>
          <AlertDialogAction variant={variant} disabled={pending} onClick={onAct}>
            {act}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
