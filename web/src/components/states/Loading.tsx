import { Trans } from "@lingui/react/macro";
import { LoaderCircle } from "lucide-react";

/**
 * What a page shows while its data is on the way: a turning icon (still
 * with `prefers-reduced-motion`) and the words, announced once by screen
 * readers through `<output>` (role `status`).
 */
export function Loading() {
  return (
    <output className="flex items-center gap-2 text-muted-foreground">
      <LoaderCircle aria-hidden className="size-4 animate-spin motion-reduce:animate-none" />
      <Trans>Loading…</Trans>
    </output>
  );
}
