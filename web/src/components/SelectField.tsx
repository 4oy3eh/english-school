import type { ReactNode } from "react";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

/**
 * A select of `items` (value → the words shown) with its visible label
 * above it. `onPick` gets the chosen value.
 */
export function SelectField({
  id,
  label,
  items,
  value,
  onPick,
  disabled = false,
  className,
}: {
  id: string;
  label: ReactNode;
  items: Record<string, string>;
  value: string;
  onPick: (value: string) => void;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Select
        items={items}
        value={value}
        disabled={disabled}
        onValueChange={(picked: string | null) => {
          if (picked !== null) {
            onPick(picked);
          }
        }}
      >
        <SelectTrigger id={id} className={className ?? "min-w-36"}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {Object.entries(items).map(([key, name]) => (
            <SelectItem key={key} value={key}>
              {name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}
