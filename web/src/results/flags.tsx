import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { cn } from "cn";
import { Shield, ShieldAlert } from "lucide-react";
import type { Finding, Severity } from "../api/generated/api.ts";
import { percentText } from "./marks.ts";

/** A flag's severity as an icon and words: "Strong signal"; the colour only repeats the word. */
export function SeverityMark({ severity }: { severity: Severity }) {
  const Icon = severity === "weak" ? Shield : ShieldAlert;
  return (
    <span className="inline-flex items-center gap-1">
      <Icon
        aria-hidden
        className={cn(
          "size-4 shrink-0",
          severity === "strong" && "text-destructive",
          severity === "medium" && "text-warning",
          severity === "weak" && "text-muted-foreground",
        )}
      />
      {severity === "strong" ? (
        <Trans>Strong signal</Trans>
      ) : severity === "medium" ? (
        <Trans>Medium signal</Trans>
      ) : (
        <Trans>Weak signal</Trans>
      )}
    </span>
  );
}

/** A rule's title. */
export function RuleTitle({ finding }: { finding: Finding }) {
  switch (finding.rule) {
    case "systematic_tab_switching":
    case "fast_answer_after_return":
      return <Trans>Answers right after coming back</Trans>;
    case "long_time_away":
      return <Trans>Time away from the test</Trans>;
    case "device_changed":
      return <Trans>Another browser</Trans>;
    case "large_paste_attempt":
      return <Trans>Pastes from outside refused</Trans>;
    case "text_appeared_without_typing":
      return <Trans>Text that came without typing</Trans>;
  }
}

/** A duration in minutes and seconds: "4 min 10 s", "40 s". */
function useDurationText(): (ms: number) => string {
  const { t } = useLingui();
  return (ms) => {
    const minutes = Math.floor(ms / 60_000);
    const seconds = Math.floor((ms % 60_000) / 1000);
    return minutes === 0 ? t`${seconds} s` : t`${minutes} min ${seconds} s`;
  };
}

/** What a rule found, in a sentence with the attempt's numbers. */
export function FindingText({
  finding,
  questionName,
}: {
  finding: Finding;
  questionName: (itemId: number) => string;
}) {
  const { i18n } = useLingui();
  const duration = useDurationText();
  switch (finding.rule) {
    case "systematic_tab_switching":
    case "fast_answer_after_return": {
      const { fast, answered } = finding;
      const share = percentText(fast, answered, i18n.locale);
      return (
        <Trans>
          {fast} of {answered} questions were first answered within 2 seconds of coming back to the
          test ({share}).
        </Trans>
      );
    }
    case "long_time_away":
      return <AwayText finding={finding} duration={duration} />;
    case "device_changed": {
      const devices = finding.devices;
      return <Trans>The test was opened in {devices} different browsers.</Trans>;
    }
    case "large_paste_attempt": {
      const largest = finding.largest_chars;
      return (
        <>
          <Plural
            value={finding.attempts}
            one="# paste from outside the test was refused."
            other="# pastes from outside the test were refused."
          />{" "}
          <Trans>The largest had {largest} characters.</Trans>
        </>
      );
    }
    case "text_appeared_without_typing":
      return <InsertText finding={finding} question={questionName(finding.item_id)} />;
  }
}

/** Time away: the total, its share, how many leaves, the longest, another window. */
function AwayText({
  finding,
  duration,
}: {
  finding: Extract<Finding, { rule: "long_time_away" }>;
  duration: (ms: number) => string;
}) {
  const { i18n } = useLingui();
  const away = duration(finding.away_ms);
  const longest = duration(finding.longest_ms);
  const share = percentText(finding.away_ms, finding.span_ms, i18n.locale);
  const other = duration(finding.other_window_ms);
  return (
    <>
      <Trans>
        Away from the test for {away} in all ({share} of the time it was open); the longest leave
        was {longest}.
      </Trans>{" "}
      <Plural value={finding.leaves} one="Left # time." other="Left # times." />
      {finding.other_window_ms >= 1000 ? (
        <>
          {" "}
          <Trans>Of it, {other} in another window while the test stayed on screen.</Trans>
        </>
      ) : null}
    </>
  );
}

/** Text that came into an answer without typing, and inputs made by a script. */
function InsertText({
  finding,
  question,
}: {
  finding: Extract<Finding, { rule: "text_appeared_without_typing" }>;
  question: string;
}) {
  const inserted = finding.inserted_chars;
  const answer = finding.answer_chars;
  return (
    <>
      <Trans>
        {inserted} characters came into {question} without typing; the answer has {answer}{" "}
        characters.
      </Trans>
      {finding.scripted > 0 ? (
        <>
          {" "}
          <Plural
            value={finding.scripted}
            one="A script made # input."
            other="A script made # inputs."
          />
        </>
      ) : null}
    </>
  );
}
