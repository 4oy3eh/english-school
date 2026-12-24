import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Play, Square } from "lucide-react";
import { useEffect, useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { Problem } from "@/components/states/Problem";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  type Assignment,
  type Exam,
  type RoomView,
  getListAssignmentsQueryKey,
  useListAssignments,
  useStopTest,
} from "../api/generated/api.ts";
import { canStartNow } from "../assignments/onSite.ts";
import { StartNowDialog } from "../assignments/StartNow.tsx";
import { momentText } from "../assignments/times.ts";
import { minutesText } from "../exam/papers.ts";
import { EndLesson } from "./EndLesson.tsx";
import { ShownPart } from "./ShownPart.tsx";
import { StudentRows } from "./StudentRows.tsx";
import type { LessonRoom } from "./useLessonRoom.ts";

/**
 * Whether the mock exam is over for everyone who sat it: someone finished
 * and nobody answers or waits to start minutes given (the server checks
 * the same before a part's answers are shown).
 */
function everyoneFinished(room: RoomView): boolean {
  const times = room.progress.flatMap((row) => (row.time ? [row.time] : []));
  return times.length > 0 && times.every((time) => time.state === "finished");
}

/** How often the start's "not yet" is read again against the clock. */
const NOW_EVERY_MS = 1000;

/** The device's clock in milliseconds, read again every second. */
function useNow(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), NOW_EVERY_MS);
    return () => clearInterval(timer);
  }, []);
  return now;
}

/**
 * The teacher's screen of a mock exam lesson (step 5.1e): the test's start
 * and stop, a row per student, who leads the parts, the part shown and the
 * recordings, played from the teacher's speaker.
 */
export function MockExamTeacher({
  exam,
  room,
  live,
  testId,
}: {
  exam: Exam;
  room: RoomView;
  live: LessonRoom;
  testId: number;
}) {
  const tests = useListAssignments();
  const test =
    tests.data?.status === 200 ? tests.data.data.find((each) => each.id === testId) : undefined;
  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-semibold">{exam.title}</h1>
        <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-muted-foreground">
          <Trans>Mock exam: each student answers alone, with the exam's time.</Trans>
          {live.status === "reconnecting" ? (
            <Badge variant="outline" className="text-foreground">
              <Trans>Reconnecting…</Trans>
            </Badge>
          ) : null}
        </p>
      </div>
      <TestControls test={test} onEnd={() => live.send({ type: "end" })} />
      {live.refusal ? (
        <Problem>
          <span className="flex flex-wrap items-center gap-2">
            {live.refusal}
            <Button type="button" variant="outline" size="sm" onClick={live.clearRefusal}>
              <Trans>OK</Trans>
            </Button>
          </span>
        </Problem>
      ) : null}
      <StudentRows exam={exam} room={room} receivedAt={live.receivedAt} testId={testId} />
      <ShownPart exam={exam} room={room} send={live.send} reviewing={everyoneFinished(room)} />
    </div>
  );
}

/**
 * When the test starts or started, "Start now" while it has not, "Stop the
 * exam" once it has, and "End the lesson".
 */
function TestControls({ test, onEnd }: { test: Assignment | undefined; onEnd: () => void }) {
  const { i18n } = useLingui();
  const now = useNow();
  const [starting, setStarting] = useState(false);
  if (test === undefined) {
    return <EndLesson onEnd={onEnd} />;
  }
  const waiting = canStartNow(test, now);
  const start = test.starts_at == null ? null : momentText(new Date(test.starts_at), i18n.locale);
  const minutes = minutesText(test.minutes ?? test.exam_minutes, i18n.locale);
  return (
    <div className="flex flex-col gap-3">
      <p>
        {start === null ? (
          <Trans>The test waits for you: the students see it once you start it.</Trans>
        ) : waiting ? (
          <Trans>The test starts at {start}.</Trans>
        ) : (
          <Trans>
            The test started at {start}. Time: {minutes}.
          </Trans>
        )}
      </p>
      <div className="flex flex-wrap gap-2">
        {waiting ? (
          <Button type="button" onClick={() => setStarting(true)}>
            <Play aria-hidden />
            <Trans>Start now</Trans>
          </Button>
        ) : (
          <StopExam testId={test.id} />
        )}
        <EndLesson onEnd={onEnd} />
      </div>
      <StartNowDialog test={test} minutes={minutes} open={starting} onOpenChange={setStarting} />
    </div>
  );
}

/**
 * "Stop the exam", asked first: every running attempt is handed in with
 * its answers, as if its student handed it in; how many shows after.
 */
function StopExam({ testId }: { testId: number }) {
  const queryClient = useQueryClient();
  const [asking, setAsking] = useState(false);
  const stop = useStopTest({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 200) {
          setAsking(false);
          await queryClient.invalidateQueries({ queryKey: getListAssignmentsQueryKey() });
        }
      },
    },
  });
  const handedIn = stop.data?.status === 200 ? stop.data.data.handed_in : null;
  const failed = stop.isError || (stop.data !== undefined && stop.data.status !== 200);
  return (
    <>
      <Button type="button" variant="outline" onClick={() => setAsking(true)}>
        <Square aria-hidden />
        <Trans>Stop the exam</Trans>
      </Button>
      {handedIn === null ? null : (
        <output className="self-center">
          <Trans>Handed in: {handedIn}.</Trans>
        </output>
      )}
      <ConfirmDialog
        open={asking}
        onOpenChange={(open) => (stop.reset(), setAsking(open))}
        title={<Trans>Stop the exam for everyone?</Trans>}
        text={<Trans>Every running test is handed in with the answers given so far.</Trans>}
        keep={<Trans>Keep going</Trans>}
        act={<Trans>Stop the exam</Trans>}
        pending={stop.isPending}
        problem={failed ? <Trans>The exam was not stopped. Try again.</Trans> : null}
        onAct={() => stop.mutate({ id: testId })}
      />
    </>
  );
}
