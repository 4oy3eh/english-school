import { Trans, useLingui } from "@lingui/react/macro";
import { Circle, CircleDot } from "lucide-react";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { AttemptTime, Exam, Person, RoomView, StudentProgress } from "../api/generated/api.ts";
import { AttemptState, GiveTimeButton } from "../assignments/GiveTime.tsx";
import { clockText, useRemaining } from "../runner/clock.ts";

/**
 * A row per student of a mock exam: online or not, where the time stands
 * (counted down on the page from the room's last snapshot), the part on
 * their screen, how many questions they answered, and "Give time".
 */
export function StudentRows({
  exam,
  room,
  receivedAt,
  testId,
}: {
  exam: Exam;
  room: RoomView;
  receivedAt: number;
  testId: number;
}) {
  const { t } = useLingui();
  const students = room.people.filter((person) => person.role === "student");
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>
            <Trans>Student</Trans>
          </TableHead>
          <TableHead>
            <Trans>Time</Trans>
          </TableHead>
          <TableHead className="hidden md:table-cell">
            <Trans>On screen</Trans>
          </TableHead>
          <TableHead>
            <Trans>Answered</Trans>
          </TableHead>
          <TableHead className="hidden sm:table-cell" aria-label={t`Give time`} />
        </TableRow>
      </TableHeader>
      <TableBody>
        {students.map((person) => (
          <StudentRow
            key={person.user_id}
            exam={exam}
            person={person}
            progress={room.progress.find((each) => each.user_id === person.user_id)}
            receivedAt={receivedAt}
            testId={testId}
            checking={room.checked_sections.length > 0}
          />
        ))}
      </TableBody>
    </Table>
  );
}

/**
 * One student's row; on a phone "Give time" goes under the name. Once the
 * class checks together (`checking`) there is no "Give time": the answers
 * are on screen, and the server refuses it.
 */
function StudentRow({
  exam,
  person,
  progress,
  receivedAt,
  testId,
  checking,
}: {
  exam: Exam;
  person: Person;
  progress: StudentProgress | undefined;
  receivedAt: number;
  testId: number;
  checking: boolean;
}) {
  const time = progress?.time ?? undefined;
  const onScreen = exam.sections.find((section) => section.id === progress?.section_id)?.title;
  const giveTime =
    time === undefined || checking ? null : (
      <GiveTimeButton testId={testId} studentId={person.user_id} username={person.username} />
    );
  return (
    <TableRow>
      <TableCell className="whitespace-normal">
        <span className="flex items-center gap-2">
          <Online online={person.online} />
          {person.username}
        </span>
        <div className="mt-2 sm:hidden">{giveTime}</div>
      </TableCell>
      <TableCell className="whitespace-normal">
        <TimeLeft time={time} receivedAt={receivedAt} />
      </TableCell>
      <TableCell className="hidden whitespace-normal md:table-cell">{onScreen ?? "–"}</TableCell>
      <TableCell className="whitespace-normal">
        <Answered exam={exam} progress={progress} />
      </TableCell>
      <TableCell className="hidden text-right sm:table-cell">{giveTime}</TableCell>
    </TableRow>
  );
}

/** A dot for whether the student is connected, with the word for screen readers. */
function Online({ online }: { online: boolean }) {
  return online ? (
    <>
      <CircleDot aria-hidden className="size-4 shrink-0 text-success" />
      <span className="sr-only">
        <Trans>online</Trans>
      </span>
    </>
  ) : (
    <>
      <Circle aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <span className="sr-only">
        <Trans>offline</Trans>
      </span>
    </>
  );
}

/** The attempt's state; a running one counts down from the room's last snapshot. */
function TimeLeft({ time, receivedAt }: { time: AttemptTime | undefined; receivedAt: number }) {
  if (time?.state === "running") {
    return <Countdown remainingMs={time.remaining_ms} receivedAt={receivedAt} />;
  }
  return <AttemptState attempt={time} />;
}

/** The time left of a running attempt, as the student's timer shows it. */
function Countdown({ remainingMs, receivedAt }: { remainingMs: number; receivedAt: number }) {
  const { i18n } = useLingui();
  const left = clockText(useRemaining({ remainingMs, at: receivedAt }), i18n.locale);
  return (
    <span className="tabular-nums">
      <Trans>answering, {left} left</Trans>
    </span>
  );
}

/** Questions answered of all, and per part where any were. */
function Answered({ exam, progress }: { exam: Exam; progress: StudentProgress | undefined }) {
  const total = exam.sections.reduce((sum, section) => sum + section.items.length, 0);
  const parts = progress?.answered ?? [];
  const answered = parts.reduce((sum, part) => sum + part.count, 0);
  return (
    <div className="flex flex-col">
      <span className="tabular-nums">
        <Trans>
          {answered} of {total}
        </Trans>
      </span>
      <ul className="hidden text-muted-foreground lg:block">
        {parts.map((part) => {
          const section = exam.sections.find((each) => each.id === part.section_id);
          const count = part.count;
          const of = section?.items.length ?? 0;
          const title = section?.title ?? "";
          return (
            <li key={part.section_id} className="tabular-nums">
              <Trans>
                {title}: {count} of {of}
              </Trans>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
