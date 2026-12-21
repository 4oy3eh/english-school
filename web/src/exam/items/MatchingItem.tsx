import { useLingui } from "@lingui/react/macro";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { type FieldProps, ItemMeta, type KeyedOf, PromptedField, type PublicOf } from "./parts.tsx";

/**
 * A matching question: its prompt and a choice of a pool letter. Letters
 * in `used` (taken by another question of a pool whose options fit once)
 * are greyed out and cannot be chosen. `keyed` (the question with its
 * key) adds the key and the marks.
 */
export function MatchingItem({
  item,
  keys,
  used,
  keyed,
  ...field
}: FieldProps & {
  item: PublicOf<"matching">;
  keyed: KeyedOf<"matching"> | undefined;
  keys: string[];
  used: string[];
}) {
  return (
    <PromptedField
      name={field.name}
      prompt={item.prompt}
      answer={keyed?.correct}
      after={keyed ? <ItemMeta points={keyed.points} /> : null}
    >
      <MatchSelect keys={keys} used={used} {...field} />
    </PromptedField>
  );
}

/** The choice of a pool letter; "–" for none. */
function MatchSelect({
  name,
  keys,
  used,
  value,
  onChange,
  disabled,
}: FieldProps & { keys: string[]; used: string[] }) {
  const { t } = useLingui();
  const items: Record<string, string> = { "": "–" };
  for (const key of keys) {
    items[key] = key;
  }
  return (
    <Select
      name={name}
      items={items}
      disabled={disabled}
      value={value}
      onValueChange={(chosen) => onChange(chosen ?? "")}
    >
      <SelectTrigger id={name} className="w-24">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {Object.entries(items).map(([key, label]) => {
          const taken = key !== value && used.includes(key);
          return (
            <SelectItem key={key} value={key} disabled={taken}>
              {label}
              {taken ? <span className="sr-only">{t`used`}</span> : null}
            </SelectItem>
          );
        })}
      </SelectContent>
    </Select>
  );
}
