import { Trans, useLingui } from "@lingui/react/macro";
import { AudioLines, Play, TriangleAlert, Volume2 } from "lucide-react";
import { useId } from "react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { Slider } from "@/components/ui/slider";
import type { TrackView } from "../api/generated/api.ts";
import { assetUrl } from "../exam/assets.ts";
import { type ListeningPlayer, type Look, minutesSeconds } from "./listening.ts";

/**
 * The recording of a part: its state in words, the button that plays it
 * when it may, how far it got, and the volume. A locked recording has no
 * pause; an unlocked one plays in the page's own player.
 */
export function TrackPanel({
  examId,
  player,
  track,
}: {
  examId: number;
  player: ListeningPlayer;
  track: TrackView;
}) {
  const look = player.look(track);
  if (look.kind === "skipped") {
    return (
      <Alert variant="destructive">
        <TriangleAlert aria-hidden />
        <AlertDescription>
          <Trans>The recording could not be played. Tell your teacher.</Trans>
        </AlertDescription>
      </Alert>
    );
  }
  // The volume only where the recording may still play.
  const audible = look.kind === "ready" || look.kind === "playing" || look.kind === "stopped";
  return (
    <div className="flex flex-col gap-3 rounded-md border bg-muted/40 p-4">
      <TrackState examId={examId} look={look} player={player} track={track} />
      {audible ? <Volume player={player} /> : null}
    </div>
  );
}

/** The panel's words and button for where the track stands. */
function TrackState({
  examId,
  look,
  player,
  track,
}: {
  examId: number;
  look: Look;
  player: ListeningPlayer;
  track: TrackView;
}) {
  switch (look.kind) {
    case "skipped":
      return null;
    case "waiting":
      return (
        <p>
          <Trans>This recording starts after the recording before it has ended.</Trans>
        </p>
      );
    case "closed":
      return (
        <p>
          <Trans>This recording is over: a later recording has started.</Trans>
        </p>
      );
    case "done":
      return (
        <p>
          <Trans>The recording has ended.</Trans>
        </p>
      );
    case "free":
      return <FreeTrack examId={examId} player={player} track={look.track} />;
    case "playing":
      return <Playing positionMs={look.positionMs} durationMs={look.durationMs} />;
    case "stopped":
      return <Stopped look={look} onResume={() => player.resume(track)} />;
    case "ready":
      return <Ready look={look} onStart={() => player.start(track)} />;
  }
}

/** A recording that may start: once without a pause, or "2 of 2" plays left. */
function Ready({ look, onStart }: { look: Extract<Look, { kind: "ready" }>; onStart: () => void }) {
  const { left, plays } = look;
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <Button onClick={onStart}>
        <Play aria-hidden />
        {look.again ? <Trans>Play the recording again</Trans> : <Trans>Play the recording</Trans>}
      </Button>
      <p className="text-muted-foreground">
        {plays === 1 ? (
          <Trans>It plays once, without a pause.</Trans>
        ) : (
          <Trans>
            Plays left: {left} of {plays}. No pause.
          </Trans>
        )}
      </p>
    </div>
  );
}

/** A play under way: how far it got. */
function Playing({ positionMs, durationMs }: { positionMs: number; durationMs: number | null }) {
  const { t } = useLingui();
  const position = minutesSeconds(positionMs);
  const length = durationMs === null ? "" : ` / ${minutesSeconds(durationMs)}`;
  return (
    <div className="flex flex-col gap-2">
      <p className="flex items-center gap-2 font-medium">
        <AudioLines aria-hidden className="size-5" />
        <Trans>The recording is playing.</Trans>
        <span className="font-normal tabular-nums">
          {position}
          {length}
        </span>
      </p>
      <Progress
        aria-label={t`How far the recording got`}
        value={durationMs ? Math.min(100, (positionMs / durationMs) * 100) : null}
      />
    </div>
  );
}

/** A play that stopped before its end, why, and the way on. */
function Stopped({
  look,
  onResume,
}: {
  look: Extract<Look, { kind: "stopped" }>;
  onResume: () => void;
}) {
  const at = minutesSeconds(look.positionMs);
  return (
    <div className="flex flex-col gap-2">
      <output className="block">
        {look.notice === "failed" ? (
          <Trans>The recording did not load.</Trans>
        ) : look.notice === "unreachable" ? (
          <Trans>No connection to the server.</Trans>
        ) : look.notice === "blocked" ? (
          <Trans>The browser stopped the recording at {at}.</Trans>
        ) : (
          <Trans>The recording stopped at {at}.</Trans>
        )}
      </output>
      <div>
        <Button onClick={onResume}>
          <Play aria-hidden />
          <Trans>Go on with the recording</Trans>
        </Button>
      </div>
    </div>
  );
}

/** An unlocked recording in the page's own player: pause and play again freely. */
function FreeTrack({
  examId,
  player,
  track,
}: {
  examId: number;
  player: ListeningPlayer;
  track: TrackView;
}) {
  return (
    <div className="flex flex-col gap-2">
      <p>
        <Trans>You can pause this recording and play it again as often as you like.</Trans>
      </p>
      {/* oxlint-disable-next-line jsx-a11y/media-has-caption -- a listening test: captions would give the answers away */}
      <audio
        controls
        preload="metadata"
        src={assetUrl(examId, track.asset_id)}
        className="w-full"
        onPlay={() => player.freeStarted(track)}
      />
    </div>
  );
}

/** The volume of the locked recordings. */
function Volume({ player }: { player: ListeningPlayer }) {
  const label = useId();
  return (
    <div className="flex max-w-sm items-center gap-3">
      <Volume2 aria-hidden className="size-5 shrink-0" />
      <span id={label} className="shrink-0">
        <Trans>Volume</Trans>
      </span>
      <Slider
        aria-labelledby={label}
        min={0}
        max={100}
        value={[Math.round(player.volume() * 100)]}
        onValueChange={(value) => player.setVolume((Array.isArray(value) ? value[0] : value) / 100)}
      />
    </div>
  );
}

/**
 * The line over a part that is not the recording's while a recording plays
 * (the recording goes on): which part it belongs to and the way back there.
 */
export function PlayingElsewhere({
  title,
  positionMs,
  onGo,
}: {
  title: string;
  positionMs: number;
  onGo: () => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border bg-muted/40 px-4 py-2">
      <AudioLines aria-hidden className="size-5" />
      <span>
        <Trans>The recording of {title} is playing.</Trans>{" "}
        <span className="tabular-nums">{minutesSeconds(positionMs)}</span>
      </span>
      <Button variant="link" className="px-0" onClick={onGo}>
        <Trans>Go to {title}</Trans>
      </Button>
    </div>
  );
}
