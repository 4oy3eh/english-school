import { Trans } from "@lingui/react/macro";
import { Lightbulb, TriangleAlert } from "lucide-react";
import type { ItemExplanation } from "../api/generated/api.ts";

/**
 * An item's approved explanation in the exam's preview, in the language it
 * is shown in (English from B2 up, else the school's); a stale one says
 * that its question changed. Nothing without one.
 */
export function ApprovedExplanation({ explanation }: { explanation: ItemExplanation | undefined }) {
  if (!explanation) {
    return null;
  }
  return (
    <div className="flex flex-col gap-1 rounded-md bg-muted p-3">
      <p className="flex items-center gap-2 font-medium">
        <Lightbulb aria-hidden className="size-4 shrink-0" />
        <Trans>Explanation (approved)</Trans>
      </p>
      <p lang={explanation.language} className="whitespace-pre-line">
        {explanation.text}
      </p>
      {explanation.stale ? (
        <p className="flex items-center gap-2">
          <TriangleAlert aria-hidden className="size-4 shrink-0 text-warning" />
          <Trans>
            The question changed after this text was approved. Check that it still fits.
          </Trans>
        </p>
      ) : null}
    </div>
  );
}
