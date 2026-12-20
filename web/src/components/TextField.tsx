import { cn } from "cn";
import type { ComponentProps, ReactNode } from "react";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

/**
 * A text field with its visible label above it (docs/DESIGN.md: a label on
 * every control, never a placeholder instead). `className` styles the
 * wrapper (its width in a row); every other prop goes to the input, `ref`
 * included.
 */
export function TextField({
  id,
  label,
  className,
  ...inputProps
}: ComponentProps<typeof Input> & { id: string; label: ReactNode }) {
  return (
    <div className={cn("flex flex-col gap-2", className)}>
      <Label htmlFor={id}>{label}</Label>
      <Input id={id} {...inputProps} />
    </div>
  );
}
