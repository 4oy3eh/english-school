import { Trans } from "@lingui/react/macro";
import { type FormEvent, useId, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { Textarea } from "@/components/ui/textarea";
import {
  type FeedbackLanguage,
  Reason,
  type ExplanationMark,
  type Texts,
} from "../api/generated/api.ts";
import { LANGUAGE_NAMES } from "../i18n/i18n.ts";
import { languagesOf, useExplanationNames } from "./names.ts";

/** Most characters of the comment and of each text (the server's limit). */
const TEXT_LIMIT = 2000;

/** The reasons in the order the form lists them. */
const REASONS: Reason[] = Object.values(Reason);

/**
 * The form of an unsatisfied mark: why (required), what is wrong in the
 * teacher's words (required: the reason alone does not say what to
 * change), and the texts to correct, starting from the AI's. "Approve my
 * correction" sends the texts; "Do not use it" sends none.
 */
export function MarkForm({
  texts,
  first,
  onSend,
  onCancel,
}: {
  texts: Texts;
  first: FeedbackLanguage;
  onSend: (request: ExplanationMark) => void;
  onCancel: () => void;
}) {
  const names = useExplanationNames();
  const [reason, setReason] = useState<Reason | null>(null);
  const [missing, setMissing] = useState(false);
  const [comment, setComment] = useState("");
  const [corrected, setCorrected] = useState(texts);
  const reasonId = useId();
  const missingId = useId();
  const commentId = useId();
  const approveButton = useRef<HTMLButtonElement>(null);
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (reason === null) {
      setMissing(true);
      return;
    }
    const approve = (event.nativeEvent as SubmitEvent).submitter === approveButton.current;
    onSend({ satisfied: false, reason, comment, texts: approve ? corrected : null });
  };
  return (
    <form className="flex flex-col gap-4" onSubmit={submit}>
      <div className="flex flex-col gap-2">
        <p id={reasonId} className="font-medium">
          <Trans>Why are you not satisfied?</Trans>
        </p>
        <RadioGroup
          aria-labelledby={reasonId}
          aria-describedby={missing ? missingId : undefined}
          value={reason}
          onValueChange={(chosen) => {
            setReason(REASONS.find((each) => each === chosen) ?? null);
            setMissing(false);
          }}
        >
          {REASONS.map((each) => (
            <Label key={each} className="leading-normal font-normal">
              <RadioGroupItem value={each} />
              {names.reason[each]}
            </Label>
          ))}
        </RadioGroup>
        {missing ? (
          <p id={missingId} className="text-destructive">
            <Trans>Choose why.</Trans>
          </p>
        ) : null}
      </div>
      <div className="flex flex-col gap-1">
        <Label htmlFor={commentId}>
          <Trans>What is wrong, in your words</Trans>
        </Label>
        <Textarea
          id={commentId}
          value={comment}
          required
          maxLength={TEXT_LIMIT}
          onChange={(event) => setComment(event.target.value)}
        />
      </div>
      <Correction texts={corrected} first={first} onChange={setCorrected} />
      <div className="flex flex-wrap gap-2">
        <Button type="submit" ref={approveButton}>
          <Trans>Approve my correction</Trans>
        </Button>
        <Button type="submit" variant="outline">
          <Trans>Do not use it</Trans>
        </Button>
        <Button type="button" variant="ghost" onClick={onCancel}>
          <Trans>Cancel</Trans>
        </Button>
      </div>
    </form>
  );
}

/** The three texts to correct, the language the teacher judges in first. */
function Correction({
  texts,
  first,
  onChange,
}: {
  texts: Texts;
  first: FeedbackLanguage;
  onChange: (texts: Texts) => void;
}) {
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-1 font-medium">
        <Trans>Your correction (used only with “Approve my correction”)</Trans>
      </legend>
      {languagesOf(first).map((language) => (
        <CorrectionField
          key={language}
          language={language}
          value={texts[language]}
          onChange={(value) => onChange({ ...texts, [language]: value })}
        />
      ))}
    </fieldset>
  );
}

/** One language's text to correct. */
function CorrectionField({
  language,
  value,
  onChange,
}: {
  language: FeedbackLanguage;
  value: string;
  onChange: (value: string) => void;
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1">
      <Label htmlFor={id}>{LANGUAGE_NAMES[language]}</Label>
      <Textarea
        id={id}
        lang={language}
        value={value}
        required
        maxLength={TEXT_LIMIT}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  );
}
