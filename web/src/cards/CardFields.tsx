import { Trans } from "@lingui/react/macro";
import type { KeyboardEvent, ReactNode, Ref } from "react";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

/** What one card block shows and does. */
interface CardFieldsProps {
  /** Start of the inputs' ids, unique on the page. */
  idPrefix: string;
  /** Read before each label by screen readers: "Card 3", "New card". */
  name: ReactNode;
  /** The word. */
  front: string;
  /** The translation. */
  back: string;
  /** The word was typed. */
  onFront: (front: string) => void;
  /** The translation was typed. */
  onBack: (back: string) => void;
  /** The word's input. */
  frontRef?: Ref<HTMLInputElement>;
  /** The translation's input. */
  backRef?: Ref<HTMLInputElement>;
  /** Enter in the word: by default nothing, the form decides. */
  onFrontEnter?: () => void;
  /** Enter in the translation. */
  onBackEnter?: () => void;
  /** Focus left one of the fields. */
  onBlur?: () => void;
  /** Focus the word when the block appears (card entry's keyboard flow). */
  focusWord?: boolean;
}

/**
 * One card as a block: the word, under it the translation, each with a
 * small label under its field. The same on a phone and a desktop.
 */
export function CardFields(props: CardFieldsProps) {
  const { idPrefix, name, front, back, onFront, onBack, onBlur } = props;
  return (
    <div className="flex flex-1 flex-col gap-2">
      <Field id={`${idPrefix}-front`} name={name} label={<Trans>Word</Trans>}>
        <Input
          id={`${idPrefix}-front`}
          ref={props.frontRef}
          value={front}
          enterKeyHint="next"
          onChange={(event) => onFront(event.target.value)}
          onKeyDown={onEnter(props.onFrontEnter)}
          onBlur={onBlur}
          // oxlint-disable-next-line jsx-a11y/no-autofocus -- keyboard flow of card entry: word, Tab, translation, Enter, and the next word
          autoFocus={props.focusWord}
        />
      </Field>
      <Field id={`${idPrefix}-back`} name={name} label={<Trans>Translation</Trans>}>
        <Input
          id={`${idPrefix}-back`}
          ref={props.backRef}
          value={back}
          enterKeyHint="done"
          onChange={(event) => onBack(event.target.value)}
          onKeyDown={onEnter(props.onBackEnter)}
          onBlur={onBlur}
        />
      </Field>
    </div>
  );
}

/** An input with its small label under it; the card's name is read first. */
function Field({
  id,
  name,
  label,
  children,
}: {
  id: string;
  name: ReactNode;
  label: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-1">
      {children}
      <Label htmlFor={id} className="text-xs font-normal text-muted-foreground">
        <span className="sr-only">{name}, </span>
        {label}
      </Label>
    </div>
  );
}

/** A key handler that runs `action` on Enter instead of the default. */
function onEnter(action: (() => void) | undefined) {
  return (event: KeyboardEvent<HTMLInputElement>) => {
    if (action && event.key === "Enter" && !event.nativeEvent.isComposing) {
      event.preventDefault();
      action();
    }
  };
}
