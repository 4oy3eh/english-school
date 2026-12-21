import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { ArrowLeft, Check, CloudOff, Eye, EyeOff, LoaderCircle, Timer, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { RED_FROM_MS, WARNINGS_MS, clockText } from "./clock.ts";
import type { SaveState } from "./saver.ts";

/** The classes of a plain text link. */
const TEXT_LINK = "text-primary underline-offset-4 hover:underline";

/**
 * The bar on top of a running test: the way back to "My tests" (the time
 * keeps running), the test's title, the time left, whether the answers
 * are saved, and "Review and hand in" (not on the review itself). Sticky
 * from `md` up; on a phone it would take a quarter of the screen, so it
 * scrolls away there (the warnings still show under it).
 */
export function RunnerBar({
  title,
  remainingMs,
  saveState,
  onReview,
}: {
  title: string;
  remainingMs: number;
  saveState: SaveState;
  onReview: (() => void) | undefined;
}) {
  return (
    <header className="z-10 border-b bg-background md:sticky md:top-0">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2">
        <Link to="/tests" className={`inline-flex items-center gap-1 ${TEXT_LINK}`}>
          <ArrowLeft aria-hidden className="size-4" />
          <Trans>My tests</Trans>
        </Link>
        <h1 className="min-w-0 flex-1 text-xl font-semibold break-words">{title}</h1>
        <TimeLeft remainingMs={remainingMs} />
        <SaveStatus state={saveState} />
        {onReview ? (
          <Button onClick={onReview}>
            <Trans>Review and hand in</Trans>
          </Button>
        ) : null}
      </div>
      <TimeWarning remainingMs={remainingMs} />
    </header>
  );
}

/** The time left, which the student may hide; red in the last minute. */
function TimeLeft({ remainingMs }: { remainingMs: number }) {
  const { i18n } = useLingui();
  const [hidden, setHidden] = useState(false);
  const text = clockText(remainingMs, i18n.locale);
  return (
    <div className="flex items-center gap-1">
      {hidden ? null : (
        <p
          className={cn(
            "flex items-center gap-1 font-semibold tabular-nums",
            remainingMs <= RED_FROM_MS && "text-destructive",
          )}
        >
          <Timer aria-hidden className="size-5" />
          <Trans>Time left: {text}</Trans>
        </p>
      )}
      <Button variant="ghost" aria-pressed={hidden} onClick={() => setHidden(!hidden)}>
        {hidden ? <Eye aria-hidden /> : <EyeOff aria-hidden />}
        {hidden ? <Trans>Show the time</Trans> : <Trans>Hide the time</Trans>}
      </Button>
    </div>
  );
}

/** Whether the answers reached the server, in words with an icon. */
function SaveStatus({ state }: { state: SaveState }) {
  return (
    <p aria-live="polite" className="flex items-center gap-1 text-muted-foreground">
      {state === "saved" ? (
        <>
          <Check aria-hidden className="size-5 text-success" />
          <Trans>Saved</Trans>
        </>
      ) : null}
      {state === "saving" ? (
        <>
          <LoaderCircle aria-hidden className="size-5 motion-safe:animate-spin" />
          <Trans>Saving…</Trans>
        </>
      ) : null}
      {state === "failed" ? (
        <>
          <CloudOff aria-hidden className="size-5 text-destructive" />
          <span className="text-foreground">
            <Trans>Not saved. Trying again…</Trans>
          </span>
        </>
      ) : null}
    </p>
  );
}

/**
 * "10 minutes left" and "2 minutes left", each once, until the student
 * closes it; shown with the timer hidden too. A page opened with less time
 * left shows only the latest warning passed.
 */
function TimeWarning({ remainingMs }: { remainingMs: number }) {
  const [shown, setShown] = useState<number | null>(null);
  const passed = useRef<number | null>(null);
  useEffect(() => {
    const latest = WARNINGS_MS.filter((at) => remainingMs <= at).at(-1);
    if (latest !== undefined && latest !== passed.current && remainingMs > 0) {
      passed.current = latest;
      setShown(latest);
    }
  }, [remainingMs]);
  if (shown === null) {
    return null;
  }
  const minutes = shown / 60_000;
  return (
    <div className="mx-auto max-w-6xl px-4 pb-2">
      <Alert className="border-warning/60">
        <Timer aria-hidden className="text-warning" />
        <AlertDescription className="flex flex-wrap items-center justify-between gap-2 text-foreground">
          <span>
            <Plural value={minutes} one="# minute left." other="# minutes left." />
          </span>
          <Button variant="ghost" onClick={() => setShown(null)}>
            <X aria-hidden />
            <Trans>Close</Trans>
          </Button>
        </AlertDescription>
      </Alert>
    </div>
  );
}
