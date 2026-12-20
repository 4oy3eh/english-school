import { useLingui } from "@lingui/react/macro";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import type { Item } from "../../api/generated/api.ts";
import { Answer, type FieldProps, Images } from "./parts.tsx";

/** A row to mark or leave (one variant of the generated `Item`). */
type MarkRow = Extract<Item, { item_type: "mark_toggle" }>;

/**
 * A row of a reasoning test the student marks or leaves: a checkbox with
 * the row as its label; the answer is `1` when marked and `0` when not.
 * `showAnswers` says which the key wants.
 */
export function MarkRowItem({
  examId,
  item,
  showAnswers,
  name,
  value,
  onChange,
  disabled,
}: FieldProps & { examId: number; item: MarkRow; showAnswers: boolean }) {
  const { t } = useLingui();
  return (
    <div className="flex flex-col gap-2">
      {/* Baseline: the list number lines up with the row's text. */}
      <Label className="items-baseline leading-normal font-normal">
        <Checkbox
          name={name}
          checked={value === "1"}
          disabled={disabled}
          onCheckedChange={(checked) => onChange(checked ? "1" : "0")}
        />
        <span className="whitespace-pre-wrap">{item.prompt}</span>
      </Label>
      {item.image ? <Images examId={examId} names={[item.image]} /> : null}
      {showAnswers ? <Answer text={item.correct ? t`mark it` : t`leave it unmarked`} /> : null}
    </div>
  );
}
