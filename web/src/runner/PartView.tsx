import { Trans, useLingui } from "@lingui/react/macro";
import { ArrowLeft, ArrowRight, AudioLines, Eraser, Flag, Highlighter } from "lucide-react";
import { useRef } from "react";
import { Button } from "@/components/ui/button";
import type { StudentSection } from "../api/generated/api.ts";
import { type Answering, ExamSection } from "../exam/ExamSection.tsx";
import type { OnRead } from "./behaviour.ts";
import { useHighlights } from "./highlights.ts";
import type { ListeningPlayer } from "./listening.ts";
import { useReading } from "./reading.ts";
import { PlayingElsewhere, TrackPanel } from "./TrackPanel.tsx";
import { FootStrip, PartNav } from "../exam/PartNav.tsx";
import type { QuestionMarks } from "../exam/QuestionButtons.tsx";
import { useScreens } from "../exam/useScreens.ts";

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
 * One screen of a running test: a part, or a part and the next one when
 * that one prints the same text for a second task (`screens.ts`). Over it
 * the strip of parts and the current part's questions, under it the steps
 * to the previous and next part and the strip again. Each part has the
 * highlighting tools over its passage and a "Review later" flag under
 * each question; `onRead` hears which paragraphs of a part's long text
 * stay on screen.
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
  onRead,
}: {
  examId: number;
  attemptId: number;
  place: PartPlace;
  answering: Answering;
  marks: QuestionMarks;
  onFlag: (itemId: number) => void;
  player: ListeningPlayer;
  onSite: boolean;
  onRead: OnRead;
}) {
  const screens = useScreens(place.sections, place.current);
  if (screens.parts.length === 0) {
    return null;
  }
  const toScreen = (index: number) => place.onPart(screens.firstPart(index));
  return (
    <div className="flex flex-col gap-6">
      <PartNav screens={screens} marks={marks} onScreen={toScreen} onQuestion={place.onQuestion} />
      <ElsewhereLine player={player} place={place} />
      {screens.parts.map((section) => (
        <PartSection
          key={section.id}
          examId={examId}
          attemptId={attemptId}
          section={section}
          answering={answering}
          marks={marks}
          onFlag={onFlag}
          player={player}
          onSite={onSite}
          onRead={onRead}
        />
      ))}
      <PartSteps
        shown={screens.shown}
        last={screens.last}
        onScreen={toScreen}
        onReview={place.onReview}
      />
      <FootStrip screens={screens} marks={marks} onScreen={toScreen} />
    </div>
  );
}

/**
 * A part on the screen: its recording's panel, the highlighting tools over
 * its text, the part with "Review later" under each question. On site a
 * part's recording is a line, "The recording plays from your teacher's
 * speaker". The paragraphs of its text on screen go to `onRead`.
 */
function PartSection({
  examId,
  attemptId,
  section,
  answering,
  marks,
  onFlag,
  player,
  onSite,
  onRead,
}: {
  examId: number;
  attemptId: number;
  section: StudentSection;
  answering: Answering;
  marks: QuestionMarks;
  onFlag: (itemId: number) => void;
  player: ListeningPlayer;
  onSite: boolean;
  onRead: OnRead;
}) {
  const stimulus = useRef<HTMLDivElement>(null);
  useReading(stimulus, (range, pageMs) => onRead(section.id, range, pageMs));
  const track = player.trackOf(section.id);
  const panel = track ? <TrackPanel examId={examId} player={player} track={track} /> : null;
  // A part with its own recording shows the panel in the recording's place,
  // after its instructions clip; a part continuing a recording, on top.
  const ownPanel = track && hasRecording(section);
  return (
    <ExamSection
      examId={examId}
      section={section}
      showAnswers={false}
      answering={answering}
      stimulusRef={stimulus}
      renderAudio={
        onSite && hasRecording(section) ? () => <SpeakerLine /> : ownPanel ? () => panel : undefined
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

/** The previous screen, and the next screen or, after the last, the review. */
function PartSteps({
  shown,
  last,
  onScreen,
  onReview,
}: {
  shown: number;
  last: number;
  onScreen: (index: number) => void;
  onReview: () => void;
}) {
  return (
    <div className="flex flex-wrap justify-between gap-2">
      {shown > 0 ? (
        <Button variant="outline" onClick={() => onScreen(shown - 1)}>
          <ArrowLeft aria-hidden />
          <Trans>Previous part</Trans>
        </Button>
      ) : (
        <span />
      )}
      {shown === last ? (
        <Button onClick={onReview}>
          <Trans>Review and hand in</Trans>
          <ArrowRight aria-hidden />
        </Button>
      ) : (
        <Button onClick={() => onScreen(shown + 1)}>
          <Trans>Next part</Trans>
          <ArrowRight aria-hidden />
        </Button>
      )}
    </div>
  );
}
