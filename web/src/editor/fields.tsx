import { Trans, useLingui } from "@lingui/react/macro";
import { Plus, X } from "lucide-react";
import { type ReactNode, useState } from "react";
import { TextField } from "@/components/TextField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { replaced, without } from "./templates.ts";

/** A text area with its label above it; it grows with its text (`field-sizing`). */
export function TextAreaField({
  id,
  label,
  value,
  onChange,
}: {
  id: string;
  label: ReactNode;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Textarea id={id} value={value} onChange={(event) => onChange(event.target.value)} />
    </div>
  );
}

/**
 * A whole number between `min` and `max`; `optional` lets it be empty
 * (`null`). What the teacher types stays in the field; only a valid number
 * reaches `onChange`.
 */
export function NumberField({
  id,
  label,
  value,
  onChange,
  min,
  max,
  optional = false,
}: {
  id: string;
  label: ReactNode;
  value: number | null | undefined;
  onChange: (value: number | null) => void;
  min: number;
  max: number;
  optional?: boolean;
}) {
  const [text, setText] = useState(value == null ? "" : String(value));
  const parsed = text.trim() === "" ? null : Number(text);
  const valid =
    parsed === null ? optional : Number.isInteger(parsed) && parsed >= min && parsed <= max;
  return (
    <TextField
      id={id}
      label={label}
      className="w-36"
      type="number"
      inputMode="numeric"
      min={min}
      max={max}
      required={!optional}
      aria-invalid={!valid}
      value={text}
      onChange={(event) => {
        const typed = event.target.value;
        setText(typed);
        const number = typed.trim() === "" ? null : Number(typed);
        if (
          number === null ? optional : Number.isInteger(number) && number >= min && number <= max
        ) {
          onChange(number);
        }
      }}
    />
  );
}

/** A checkbox with its label beside it. */
export function CheckField({
  id,
  label,
  checked,
  onChange,
}: {
  id: string;
  label: ReactNode;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className="flex items-center gap-2">
      <Checkbox id={id} checked={checked} onCheckedChange={(next) => onChange(next)} />
      <Label htmlFor={id}>{label}</Label>
    </div>
  );
}

/**
 * A list of short texts, such as the accepted answers: a field per entry
 * with a button that removes it, and one that adds an empty entry.
 * `entryLabel` names entry `n` (1-based) for screen readers; `before`
 * shows something in front of an entry, such as a colour swatch.
 */
export function TextList({
  id,
  label,
  values,
  onChange,
  entryLabel,
  addLabel,
  before,
}: {
  id: string;
  label: ReactNode;
  values: readonly string[];
  onChange: (values: string[]) => void;
  entryLabel: (number: number) => string;
  addLabel: ReactNode;
  before?: (value: string) => ReactNode;
}) {
  const { t } = useLingui();
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-2 text-sm font-medium">{label}</legend>
      {values.length === 0 ? (
        <p className="text-muted-foreground">
          <Trans>None yet.</Trans>
        </p>
      ) : null}
      <ul className="flex flex-col gap-2">
        {values.map((value, index) => {
          const name = entryLabel(index + 1);
          return (
            // Entries have no id of their own: the position is their key.
            <li key={index} className="flex items-center gap-2">
              {before?.(value)}
              <Input
                id={`${id}-${index}`}
                aria-label={name}
                value={value}
                onChange={(event) => onChange(replaced(values, index, event.target.value))}
              />
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label={t`Remove ${name}`}
                onClick={() => onChange(without(values, index))}
              >
                <X aria-hidden />
              </Button>
            </li>
          );
        })}
      </ul>
      <div>
        <Button type="button" variant="outline" onClick={() => onChange([...values, ""])}>
          <Plus aria-hidden />
          {addLabel}
        </Button>
      </div>
    </fieldset>
  );
}
