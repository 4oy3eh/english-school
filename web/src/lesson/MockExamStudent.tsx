import { Trans } from "@lingui/react/macro";
import { AudioLines, Hand, Hourglass } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Problem } from "@/components/states/Problem";
import { type Exam, Pace, type RoomView, useJoinAssignment } from "../api/generated/api.ts";
import { AttemptScreen } from "../runner/AttemptScreen.tsx";
import { StudentReview } from "./StudentReview.tsx";

/**
 * A student's screen of a mock exam lesson (step 5.1f): until the teacher
 * starts the test, a wait; then the student's own test, which follows the
 * part the teacher shows when they lead the parts. On site the recordings
 * play from the teacher's speaker: the screen says which one plays. When
 * the teacher stops the test, it ends at once; a student who had not
 * joined is told so. Once the teacher shows a part's answers, the class
 * checks together.
 */
export function MockExamStudent({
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
  const [attemptId, setAttemptId] = useState<number | null>(null);
  const join = useJoinAssignment({
    mutation: {
      onSuccess: (response) => {
        if (response.status === 200 || response.status === 201) {
          setAttemptId(response.data.attempt_id);
        }
      },
    },
  });
  const { mutate } = join;
  // Each snapshot of the room (the teacher's "Start now" sends one) tries
  // once to join, until the test has started; joining again is harmless.
  const triedAt = useRef<number | null>(null);
  const checking = room.checked_sections.length > 0;
  useEffect(() => {
    if (attemptId === null && !checking && !room.stopped && triedAt.current !== receivedAt) {
      triedAt.current = receivedAt;
      mutate({ id: testId });
    }
  }, [receivedAt, attemptId, checking, room.stopped, testId, mutate]);
  if (checking) {
    return <StudentReview exam={exam} room={room} />;
  }
  if (attemptId === null && room.stopped) {
    return (
      <p className="flex items-start gap-2 text-lg">
        <Hand aria-hidden className="mt-1 size-5 shrink-0" />
        <Trans>Your teacher has stopped the test. Wait for the class to check it together.</Trans>
      </p>
    );
  }
  if (attemptId === null) {
    return <Waiting failed={join.isError} status={join.data?.status} />;
  }
  const lead = room.pace === Pace.teacher ? (exam.sections[room.section_index]?.id ?? null) : null;
  return (
    <AttemptScreen
      attemptId={attemptId}
      lead={lead}
      notice={<Playing exam={exam} room={room} />}
      stopped={room.stopped}
    />
  );
}

/** Before the test starts: wait for the teacher; or why joining failed. */
function Waiting({ failed, status }: { failed: boolean; status: number | undefined }) {
  if (failed) {
    return (
      <Problem>
        <Trans>The server cannot be reached. Try again.</Trans>
      </Problem>
    );
  }
  if (status !== undefined && status !== 409) {
    return (
      <Problem>
        <Trans>This test is not open now. Ask your teacher.</Trans>
      </Problem>
    );
  }
  return (
    <p className="flex items-start gap-2 text-lg">
      <Hourglass aria-hidden className="mt-1 size-5 shrink-0" />
      <Trans>The test has not started yet. It opens here when your teacher starts it.</Trans>
    </p>
  );
}

/** Which recording plays from the teacher's speaker, while one plays. */
function Playing({ exam, room }: { exam: Exam; room: RoomView }) {
  const playing = room.tracks.find((track) => track.phase === "playing");
  if (playing === undefined) {
    return null;
  }
  const title = exam.sections.find((section) => section.id === playing.section_id)?.title ?? "";
  return (
    <p className="flex items-center gap-2 rounded-md border bg-muted/40 px-4 py-2">
      <AudioLines aria-hidden className="size-5 shrink-0" />
      <Trans>The recording of {title} is playing from your teacher's speaker.</Trans>
    </p>
  );
}
