import { Trans, useLingui } from "@lingui/react/macro";
import { ArrowLeft, ArrowRight, AudioLines, Eraser, Flag, Highlighter } from "lucide-react";
import { useRef } from "react";
import { Button } from "@/components/ui/button";
import type { StudentSection } from "../api/generated/api.ts";
import { type Answering, ExamSection } from "../exam/ExamSection.tsx";
import { useHighlights } from "./highlights.ts";
import type { ListeningPlayer } from "./listening.ts";
import { PlayingElsewhere, TrackPanel } from "./TrackPanel.tsx";
import { type QuestionMarks, QuestionNav } from "./QuestionNav.tsx";

/** Whether a part's stimulus has text to highlight. */
function hasText(section: StudentSection): boolean {
  const { stimulus } = section;
  return (
    stimulus.kind === "passage_text" ||
    stimulus.kind === "gapped_text" ||
    (stimulus.kind === "matching_pool" && Boolean(stimulus.text))
  );
}

/** Whether a part's stimulus has a recording of its own. */
function hasRecording(section: StudentSection): boolean {
  const { stimulus } = section;
  return (
    stimulus.kind === "audio_asset" ||
    (stimulus.kind === "matching_pool" && Boolean(stimulus.audio))
  );
}

/** On site, in the place of a part's recording: it plays from the teacher's speaker. */
function SpeakerLine() {
  return (
    <p className="flex items-center gap-2 rounded-md border bg-muted/40 px-4 py-2">
      <AudioLines aria-hidden className="size-5 shrink-0" />
      <Trans>The recording plays from your teacher's speaker.</Trans>
    </p>
  );
}

/** Where the student is and where they can go from a part. */
export interface PartPlace {
  /** Every part of the test. */
  sections: StudentSection[];
  /** Index of the part shown. */
  current: number;
  /** Shows another part. */
  onPart: (index: number) => void;
  /** Shows a question of the current part. */
  onQuestion: (itemId: number) => void;
  /** Opens the review before handing in. */
  onReview: () => void;
}

/**
 * One part of a running test: the highlighting tools over a passage, the
 * part with a "Review later" flag under each question, the steps to the
 * previous and next part; the navigator beside it from `md` up, under it
 * on a phone.
 */
export function PartView({
  examId,
  attemptId,
  place,
  answering,
  marks,
  onFlag,
  player,
  onSite,
}: {
  examId: number;
  attemptId: number;
  place: PartPlace;
  answering: Answering;
  marks: QuestionMarks;
  onFlag: (itemId: number) => void;
  player: ListeningPlayer;
  onSite: boolean;
}) {
  const section = place.sections[place.current];
  const stimulus = useRef<HTMLDivElement>(null);
  if (section === undefined) {
    return null;
  }
  const track = player.trackOf(section.id);
  const panel = track ? <TrackPanel examId={examId} player={player} track={track} /> : null;
  // A part with its own recording shows the panel in the recording's place,
  // after its instructions clip; a part continuing a recording, on top.
  const ownPanel = track && hasRecording(section);
  return (
    <div className="grid gap-8 md:grid-cols-[minmax(0,1fr)_16rem]">
      <div className="flex min-w-0 flex-col gap-6">
        <ElsewhereLine player={player} place={place} />
        <ExamSection
          examId={examId}
          section={section}
          showAnswers={false}
          answering={answering}
          stimulusRef={stimulus}
          renderAudio={
            onSite && hasRecording(section)
              ? () => <SpeakerLine />
              : ownPanel
                ? () => panel
                : undefined
          }
          beforeStimulus={
            <>
              {ownPanel ? null : panel}
              {hasText(section) ? (
                <HighlightTools
                  key={section.id}
                  container={stimulus}
                  attemptId={attemptId}
                  sectionId={section.id}
                />
              ) : null}
            </>
          }
          itemExtra={(itemId) => (
            <FlagButton flagged={marks.flags.has(itemId)} onToggle={() => onFlag(itemId)} />
          )}
        />
        <PartSteps place={place} />
      </div>
      <aside className="md:sticky md:top-24 md:self-start">
        <QuestionNav
          sections={place.sections}
          current={place.current}
          marks={marks}
          onPart={place.onPart}
          onQuestion={place.onQuestion}
        />
      </aside>
    </div>
  );
}

/** While a recording plays and its part is not shown: which part it is, and the way there. */
function ElsewhereLine({ player, place }: { player: ListeningPlayer; place: PartPlace }) {
  const playing = player.playingTrack();
  const shown = place.sections[place.current];
  if (!playing || !shown || playing.section_ids.includes(shown.id)) {
    return null;
  }
  const index = place.sections.findIndex((section) => section.id === playing.section_id);
  const title = place.sections[index]?.title ?? "";
  const look = player.look(playing);
  return (
    <PlayingElsewhere
      title={title}
      positionMs={look.kind === "playing" ? look.positionMs : 0}
      onGo={() => place.onPart(index)}
    />
  );
}

/** "Review later" under a question: pressed while the question is flagged. */
function FlagButton({ flagged, onToggle }: { flagged: boolean; onToggle: () => void }) {
  return (
    <Button
      variant="ghost"
      aria-pressed={flagged}
      onClick={onToggle}
      className="self-start aria-pressed:bg-secondary"
    >
      <Flag aria-hidden className={flagged ? "fill-current" : undefined} />
      <Trans>Review later</Trans>
    </Button>
  );
}

/** "Highlight" for the text selected in the passage and "Clear the highlights". */
function HighlightTools({
  container,
  attemptId,
  sectionId,
}: {
  container: React.RefObject<HTMLDivElement | null>;
  attemptId: number;
  sectionId: number;
}) {
  const { t } = useLingui();
  const tools = useHighlights(container, attemptId, sectionId);
  if (!tools.supported) {
    return null;
  }
  return (
    <div role="toolbar" aria-label={t`Highlighting`} className="flex flex-wrap items-center gap-2">
      <Button
        variant="outline"
        disabled={!tools.canHighlight}
        // Keeps the selection on a mouse press, so the button highlights it.
        onMouseDown={(event) => event.preventDefault()}
        onClick={tools.highlight}
      >
        <Highlighter aria-hidden />
        <Trans>Highlight the selected text</Trans>
      </Button>
      {tools.count > 0 ? (
        <Button variant="ghost" onClick={tools.clear}>
          <Eraser aria-hidden />
          <Trans>Clear the highlights</Trans>
        </Button>
      ) : null}
    </div>
  );
}

/** The previous part, and the next part or, after the last, the review. */
function PartSteps({ place }: { place: PartPlace }) {
  const { current, sections, onPart, onReview } = place;
  const last = current === sections.length - 1;
  return (
    <div className="flex flex-wrap justify-between gap-2">
      {current > 0 ? (
        <Button variant="outline" onClick={() => onPart(current - 1)}>
          <ArrowLeft aria-hidden />
          <Trans>Previous part</Trans>
        </Button>
      ) : (
        <span />
      )}
      {last ? (
        <Button onClick={onReview}>
          <Trans>Review and hand in</Trans>
          <ArrowRight aria-hidden />
        </Button>
      ) : (
        <Button onClick={() => onPart(current + 1)}>
          <Trans>Next part</Trans>
          <ArrowRight aria-hidden />
        </Button>
      )}
    </div>
  );
}
