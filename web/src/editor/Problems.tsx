import { Trans } from "@lingui/react/macro";
import { CircleAlert } from "lucide-react";
import type { Problem } from "../api/generated/api.ts";

/**
 * What stops the draft from being published, where it is: an icon and
 * words, then the server's reason in English (a detail for whoever fixes
 * the content, as an import's refusal).
 */
export function ProblemList({ problems }: { problems: readonly Problem[] }) {
  if (problems.length === 0) {
    return null;
  }
  return (
    <div className="flex flex-col gap-1 rounded-lg border border-destructive/40 p-3">
      <p className="flex items-center gap-2 font-medium">
        <CircleAlert aria-hidden className="size-4 text-destructive" />
        <Trans>To fix before publishing:</Trans>
      </p>
      <ul className="list-disc pl-6">
        {problems.map((problem) => (
          <li key={problem.reason}>{problem.reason}</li>
        ))}
      </ul>
    </div>
  );
}
