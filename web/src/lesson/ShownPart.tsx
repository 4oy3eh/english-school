import { Trans, useLingui } from "@lingui/react/macro";
import { useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { type ClientMessage, type Exam, Pace, type RoomView } from "../api/generated/api.ts";
import { type Answering, ExamSection } from "../exam/ExamSection.tsx";
import { SectionNav } from "../exam/SectionNav.tsx";
import { ListeningPlayer, type Report, SENT, usePlayer } from "../runner/listening.ts";
import { TrackPanel } from "../runner/TrackPanel.tsx";
import { TheirAnswers } from "./TheirAnswers.tsx";

/** The teacher answers nothing in a mock exam: the part is shown to be read. */
const READ_ONLY: Answering = {
  valueOf: () => "",
  onAnswer: () => undefined,
  disabled: true,
  openTasks: false,
};

/**
 * Who leads the parts, the part the teacher shows (in teacher-paced the
 * students answer only there), and that part with its recording, played
 * from the teacher's speaker by the exam's rules: the room keeps them.
 * Once everyone finished (`reviewing`), the class checks the parts
 * together: the teacher shows a part's answers and how many got each
 * question right (step 5.1g); students' names only when the teacher turns
 * them on, since the screen may be on the projector.
 */
export function ShownPart({
  exam,
  room,
  send,
  reviewing,
}: {
  exam: Exam;
  room: RoomView;
  send: (message: ClientMessage) => void;
  reviewing: boolean;
}) {
  const { t } = useLingui();
  const [names, setNames] = useState(false);
  const report: Report = (sectionId, event) => {
    send({ type: "track", section_id: sectionId, event });
    return Promise.resolve(SENT);
  };
  const player = usePlayer(() => new ListeningPlayer(report, exam.id, room.tracks), room.tracks);
  const section = exam.sections[room.section_index];
  const track = section === undefined || reviewing ? undefined : player.trackOf(section.id);
  const checked = section !== undefined && room.checked_sections.includes(section.id);
  return (
    <div className="flex flex-col gap-6">
      {reviewing ? (
        <div className="flex flex-col gap-3">
          <p className="font-medium">
            <Trans>Everyone has finished. Go through the parts and show each part's answers.</Trans>
          </p>
          <NamesSwitch names={names} onNames={setNames} />
        </div>
      ) : (
        <PaceSwitch pace={room.pace} send={send} />
      )}
      <div className="flex flex-col gap-6 md:flex-row md:items-start">
        <div className="md:w-56 md:shrink-0">
          <SectionNav
            label={t`Part shown`}
            titles={exam.sections.map((each) => ({ id: each.id, title: each.title }))}
            current={room.section_index}
            onPick={(position) => send({ type: "go_to", section_index: position })}
          />
        </div>
        {section === undefined ? null : (
          <div className="flex min-w-0 flex-1 flex-col gap-4">
            <ExamSection
              key={section.id}
              examId={exam.id}
              section={section}
              showAnswers={checked}
              answering={READ_ONLY}
              itemExtra={
                checked
                  ? (itemId) => <TheirAnswers room={room} itemId={itemId} count names={names} />
                  : undefined
              }
              renderAudio={track ? () => null : undefined}
              beforeStimulus={
                track ? <TrackPanel examId={exam.id} player={player} track={track} /> : null
              }
            />
            {reviewing && !checked ? (
              <div>
                <Button type="button" onClick={() => send({ type: "check" })}>
                  <Trans>Show this part's answers</Trans>
                </Button>
              </div>
            ) : null}
          </div>
        )}
      </div>
    </div>
  );
}

/** Whether the answers show who gave them: off until the teacher turns it on. */
function NamesSwitch({ names, onNames }: { names: boolean; onNames: (names: boolean) => void }) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1">
      <Label htmlFor={id} className="gap-3">
        <Switch id={id} checked={names} onCheckedChange={onNames} />
        <Trans>Show the students' names</Trans>
      </Label>
      <p className="text-muted-foreground">
        {names ? (
          <Trans>Everyone who sees this screen sees whose answer is whose.</Trans>
        ) : (
          <Trans>Each answer shows with how many gave it, without names.</Trans>
        )}
      </p>
    </div>
  );
}

/** Whether the teacher leads the parts or the students move on their own. */
function PaceSwitch({ pace, send }: { pace: Pace; send: (message: ClientMessage) => void }) {
  const id = useId();
  const led = pace === Pace.teacher;
  return (
    <div className="flex flex-col gap-1">
      <Label htmlFor={id} className="gap-3">
        <Switch
          id={id}
          checked={led}
          onCheckedChange={(checked) =>
            send({ type: "set_pace", pace: checked ? Pace.teacher : Pace.student })
          }
        />
        <Trans>You lead the parts</Trans>
      </Label>
      <p className="text-muted-foreground">
        {led ? (
          <Trans>Students answer only in the part you show.</Trans>
        ) : (
          <Trans>Students move between the parts on their own.</Trans>
        )}
      </p>
    </div>
  );
}
