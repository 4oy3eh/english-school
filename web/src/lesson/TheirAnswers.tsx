import { Trans } from "@lingui/react/macro";
import { Check, X } from "lucide-react";
import type { RoomView } from "../api/generated/api.ts";

/**
 * For the teacher: every answer given to an item, marked once checked;
 * with `count`, how many got it right (a mock exam checked together).
 */
export function TheirAnswers({
  room,
  itemId,
  count = false,
}: {
  room: RoomView;
  itemId: number;
  count?: boolean;
}) {
  const given = room.answers.filter((answer) => answer.item_id === itemId);
  if (given.length === 0) {
    return null;
  }
  const right = given.filter((answer) => answer.correct === true).length;
  const total = given.length;
  return (
    <ul className="flex flex-col gap-1 rounded-md bg-muted px-3 py-2 text-xs">
      {count ? (
        <li className="font-medium">
          <Trans>
            Right: {right} of {total}
          </Trans>
        </li>
      ) : null}
      {given.map((answer) => (
        <li key={answer.user_id} className="flex items-center gap-1">
          <span>
            {answer.username}: {answer.answer}
          </span>
          {answer.correct === true ? (
            <span className="inline-flex items-center gap-1">
              <Check aria-hidden className="size-4 text-success" />
              <Trans>correct</Trans>
            </span>
          ) : null}
          {answer.correct === false ? (
            <span className="inline-flex items-center gap-1">
              <X aria-hidden className="size-4 text-destructive" />
              <Trans>wrong</Trans>
            </span>
          ) : null}
        </li>
      ))}
    </ul>
  );
}
