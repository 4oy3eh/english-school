import { Trans, useLingui } from "@lingui/react/macro";
import { cn } from "cn";
import { Bot } from "lucide-react";
import type { ClaudeFlag, Confidence, Sign } from "../api/generated/api.ts";
import { shortDate } from "../i18n/dates.ts";

/**
 * The flags of Claude's own integrity review (step 4a of `docs/MCP.md`),
 * strongest first: each with how sure Claude is, the sign, its part, the
 * evidence in Claude's words and when it was raised. Nothing when Claude
 * raised none. Advisory, like the rules' signals.
 */
export function ClaudeFlags({ flags }: { flags: ClaudeFlag[] }) {
  if (flags.length === 0) {
    return null;
  }
  return (
    <section aria-labelledby="claude-review" className="flex flex-col gap-2">
      <h3 id="claude-review" className="font-medium">
        <Trans>Claude's review</Trans>
      </h3>
      <ul className="flex flex-col gap-3">
        {flags.map((flag) => (
          <ClaudeFlagItem key={flag.id} flag={flag} />
        ))}
      </ul>
    </section>
  );
}

/** One flag of Claude's: how sure, the sign and its part, the evidence, who and when. */
function ClaudeFlagItem({ flag }: { flag: ClaudeFlag }) {
  const { i18n } = useLingui();
  const model = flag.model_id;
  const when = shortDate(new Date(flag.at), i18n.locale);
  return (
    <li className="flex flex-col gap-1 rounded-lg bg-muted p-3">
      <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <ConfidenceMark confidence={flag.confidence} />
        <span className="font-medium">
          <SignTitle sign={flag.sign} />
        </span>
        {flag.part ? <span className="text-muted-foreground">{flag.part}</span> : null}
      </span>
      <p className="whitespace-pre-line">{flag.evidence}</p>
      <p className="text-sm text-muted-foreground">
        {flag.during_test ? (
          <Trans>
            Raised by {model} on {when}, during the test: the others had not finished, so the
            comparison with them is weaker.
          </Trans>
        ) : (
          <Trans>
            Raised by {model} on {when}.
          </Trans>
        )}
      </p>
    </li>
  );
}

/** How sure Claude is, as an icon and words: "Claude: high confidence"; the colour only repeats the word. */
export function ConfidenceMark({ confidence }: { confidence: Confidence }) {
  return (
    <span className="inline-flex items-center gap-1">
      <Bot
        aria-hidden
        className={cn(
          "size-4 shrink-0",
          confidence === "high" && "text-destructive",
          confidence === "medium" && "text-warning",
          confidence === "low" && "text-muted-foreground",
        )}
      />
      {confidence === "high" ? (
        <Trans>Claude: high confidence</Trans>
      ) : confidence === "medium" ? (
        <Trans>Claude: medium confidence</Trans>
      ) : (
        <Trans>Claude: low confidence</Trans>
      )}
    </span>
  );
}

/** A sign's title. */
function SignTitle({ sign }: { sign: Sign }) {
  switch (sign) {
    case "blocked_paste_after_return":
      return <Trans>A refused paste right after coming back</Trans>;
    case "second_device":
      return <Trans>A second device</Trans>;
    case "answers_known_before_return":
      return <Trans>Answers known before coming back</Trans>;
    case "scripted_input":
      return <Trans>Text typed by a script</Trans>;
    case "silence_then_burst":
      return <Trans>A long silence, then a burst of answers</Trans>;
    case "even_typing":
      return <Trans>Writing typed too evenly</Trans>;
    case "level_mismatch":
      return <Trans>A level unlike the student's other work</Trans>;
    case "long_even_inserts":
      return <Trans>Text added in long pieces, never revised</Trans>;
    case "deleted_foreign_text":
      return <Trans>Deleted text from elsewhere</Trans>;
    case "pace_inversion":
      return <Trans>Slow on short questions, fast on long texts</Trans>;
    case "faster_than_native":
      return <Trans>Read faster than a native speaker</Trans>;
    case "text_before_reading":
      return <Trans>Answered before the text could be read</Trans>;
    case "answers_without_text":
      return <Trans>Answers about text never on screen</Trans>;
    case "prompt_injection":
      return <Trans>Instructions to an AI in an answer</Trans>;
    case "other":
      return <Trans>Another sign</Trans>;
  }
}
