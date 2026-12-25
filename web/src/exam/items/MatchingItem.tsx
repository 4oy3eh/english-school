import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Struck } from "../Struck.tsx";
import { type FieldProps, ItemMeta, type KeyedOf, PromptedField, type PublicOf } from "./parts.tsx";

/**
 * A matching question: its prompt and a choice of a pool letter. A letter
 * is struck through once per question that chose it (`uses`, "Rule icy",
 * owner 2026-12-25), and can still be chosen again: the student sees it
 * was taken. `keyed` (the question with its key) adds the key and the
 * marks.
 */
export function MatchingItem({
  item,
  keys,
  uses,
  keyed,
  ...field
}: FieldProps & {
  item: PublicOf<"matching">;
  keyed: KeyedOf<"matching"> | undefined;
  keys: string[];
  uses: ReadonlyMap<string, number>;
}) {
  return (
    <PromptedField
      name={field.name}
      prompt={item.prompt}
      answer={keyed?.correct}
      after={keyed ? <ItemMeta points={keyed.points} /> : null}
    >
      <MatchSelect keys={keys} uses={uses} {...field} />
    </PromptedField>
  );
}

/** The choice of a pool letter; "–" for none. */
function MatchSelect({
  name,
  keys,
  uses,
  value,
  onChange,
  disabled,
}: FieldProps & { keys: string[]; uses: ReadonlyMap<string, number> }) {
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
        {Object.entries(items).map(([key, label]) => (
          <SelectItem key={key} value={key}>
            <Struck uses={uses.get(key) ?? 0}>{label}</Struck>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
