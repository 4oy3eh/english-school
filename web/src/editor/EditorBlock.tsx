import { Trans } from "@lingui/react/macro";
import { Check, CircleAlert, LoaderCircle } from "lucide-react";
import type { FocusEvent, ReactNode } from "react";
import { Button } from "@/components/ui/button";
import type { Autosave } from "./saves.ts";

/**
 * Where a block's changes stand, always in words with an icon: "Saving…"
 * while they are on the way, "Saved" once the server has them, "Not
 * saved" with "Retry" when it did not take them.
 */
function SaveState({ save }: { save: Autosave }) {
  switch (save.status) {
    case "pending":
    case "saving":
      return (
        <output className="flex items-center gap-1 text-muted-foreground">
          <LoaderCircle aria-hidden className="size-4 motion-safe:animate-spin" />
          <Trans>Saving…</Trans>
        </output>
      );
    case "failed":
      return (
        <div role="alert" className="flex flex-wrap items-center gap-2">
          <CircleAlert aria-hidden className="size-4 text-destructive" />
          <Trans>Not saved: the server did not take the change.</Trans>
          <Button type="button" variant="outline" size="sm" onClick={() => void save.flush()}>
            <Trans>Retry</Trans>
          </Button>
        </div>
      );
    case "saved":
      return save.savedOnce ? (
        <output className="flex items-center gap-1 text-muted-foreground">
          <Check aria-hidden className="size-4 text-success" />
          <Trans>Saved</Trans>
        </output>
      ) : null;
  }
}

/**
 * The fields of one thing the editor saves (the exam's title, a section,
 * a question) with their save state under them. Leaving the block with
 * focus saves it at once.
 */
export function EditorBlock({ save, children }: { save: Autosave; children: ReactNode }) {
  const left = (event: FocusEvent<HTMLDivElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget)) {
      void save.flush();
    }
  };
  return (
    <div className="flex flex-col gap-4" onBlur={left}>
      {children}
      <div className="min-h-6">
        <SaveState save={save} />
      </div>
    </div>
  );
}
