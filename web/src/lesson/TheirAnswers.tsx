import { Trans } from "@lingui/react/macro";
import { Check, X } from "lucide-react";
import type { AnswerView, RoomView } from "../api/generated/api.ts";

/**
 * For the teacher: every answer given to an item, marked once checked;
 * with `count`, how many got it right (a mock exam checked together).
 * Without `names` (the teacher's screen may be on the projector) each
 * answer shows once with how many gave it, and nobody's name.
 */
export function TheirAnswers({
  room,
  itemId,
  count = false,
  names = true,
}: {
  room: RoomView;
  itemId: number;
  count?: boolean;
  names?: boolean;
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
      {names
        ? given.map((answer) => (
            <li key={answer.user_id} className="flex items-center gap-1">
              <span>
                {answer.username}: {answer.answer}
              </span>
              <Mark correct={answer.correct} />
            </li>
          ))
        : byAnswer(given).map(({ answer, correct, times }) => (
            <li key={answer} className="flex items-center gap-1">
              <span>
                {answer} <Trans>× {times}</Trans>
              </span>
              <Mark correct={correct} />
            </li>
          ))}
    </ul>
  );
}

/** Each distinct answer once, with how many gave it; the most given first. */
function byAnswer(given: AnswerView[]) {
  const seen = new Map<string, { answer: string; correct: boolean | null; times: number }>();
  for (const each of given) {
    const known = seen.get(each.answer);
    if (known === undefined) {
      seen.set(each.answer, { answer: each.answer, correct: each.correct ?? null, times: 1 });
    } else {
      known.times += 1;
    }
  }
  return [...seen.values()].toSorted((first, second) => second.times - first.times);
}

/** "correct" or "wrong" with its icon, once the answer is marked. */
function Mark({ correct }: { correct: boolean | null | undefined }) {
  if (correct === true) {
    return (
      <span className="inline-flex items-center gap-1">
        <Check aria-hidden className="size-4 text-success" />
        <Trans>correct</Trans>
      </span>
    );
  }
  if (correct === false) {
    return (
      <span className="inline-flex items-center gap-1">
        <X aria-hidden className="size-4 text-destructive" />
        <Trans>wrong</Trans>
      </span>
    );
  }
  return null;
}
