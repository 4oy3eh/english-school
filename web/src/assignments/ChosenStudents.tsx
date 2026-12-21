import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { AttemptTime, Student } from "../api/generated/api.ts";
import { MAX_MINUTES, validMinutes } from "./draft.ts";
import { AttemptState, GiveTimeButton } from "./GiveTime.tsx";

/**
 * The chosen students, each with the extra minutes they get on top of the
 * test's (a student who needs more time), where their attempt stands, and
 * a button that takes them out; a student who started stays with their
 * extra minutes and gets "Give time" (a saved test only: `testId`).
 */
export function ChosenStudents({
  testId,
  students,
  chosen,
  attempts,
  onExtra,
  onRemove,
}: {
  testId: number | null;
  students: Student[];
  chosen: ReadonlyMap<number, string>;
  attempts: ReadonlyMap<number, AttemptTime>;
  onExtra: (id: number, text: string) => void;
  onRemove: (id: number) => void;
}) {
  const usernames = new Map(students.map((student) => [student.id, student.username]));
  const count = chosen.size;
  return (
    <section aria-labelledby="chosen-heading" className="flex flex-col gap-2">
      <h2 id="chosen-heading" className="font-medium">
        <Plural
          value={count}
          _0="No students chosen"
          one="# student chosen"
          other="# students chosen"
        />
      </h2>
      {count === 0 ? null : (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>
                <Trans>Student</Trans>
              </TableHead>
              <TableHead>
                <Trans>Extra minutes</Trans>
              </TableHead>
              <TableHead>
                <Trans>Attempt</Trans>
              </TableHead>
              <TableHead>
                <Trans>Take out</Trans>
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {[...chosen].map(([id, extra]) => (
              <ChosenRow
                key={id}
                testId={testId}
                studentId={id}
                username={usernames.get(id) ?? String(id)}
                extra={extra}
                attempt={attempts.get(id)}
                onExtra={(text) => onExtra(id, text)}
                onRemove={() => onRemove(id)}
              />
            ))}
          </TableBody>
        </Table>
      )}
    </section>
  );
}

/**
 * One chosen student: the name, the extra minutes, where the attempt
 * stands with "Give time" once started, "take out".
 */
function ChosenRow({
  testId,
  studentId,
  username,
  extra,
  attempt,
  onExtra,
  onRemove,
}: {
  testId: number | null;
  studentId: number;
  username: string;
  extra: string;
  attempt: AttemptTime | undefined;
  onExtra: (text: string) => void;
  onRemove: () => void;
}) {
  const { t } = useLingui();
  const started = attempt !== undefined;
  return (
    <TableRow>
      <TableCell className="whitespace-normal">
        <span className="font-medium">{username}</span>
      </TableCell>
      <TableCell>
        <Input
          aria-label={t`Extra minutes for ${username}`}
          className="w-24"
          type="number"
          inputMode="numeric"
          min={0}
          max={MAX_MINUTES}
          aria-invalid={!validMinutes(extra, 0)}
          value={extra}
          disabled={started}
          onChange={(event) => onExtra(event.target.value)}
        />
      </TableCell>
      <TableCell className="whitespace-normal">
        <div className="flex flex-wrap items-center gap-2">
          <AttemptState attempt={attempt} />
          {started && testId !== null ? (
            <GiveTimeButton testId={testId} studentId={studentId} username={username} />
          ) : null}
        </div>
      </TableCell>
      <TableCell>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          aria-label={t`Take ${username} out of the test`}
          disabled={started}
          onClick={onRemove}
        >
          <X aria-hidden />
        </Button>
      </TableCell>
    </TableRow>
  );
}
