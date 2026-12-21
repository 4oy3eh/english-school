import { type ChangeEvent, type ReactNode, useRef } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

/**
 * A button that opens the browser's file chooser, which stays hidden: its
 * words follow the browser's language, not the app's.
 */
export function PickButton({
  icon,
  label,
  accept,
  multiple = false,
  folder = false,
  onPick,
}: {
  icon: ReactNode;
  label: ReactNode;
  accept?: string;
  multiple?: boolean;
  folder?: boolean;
  onPick: (files: File[]) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const pick = (event: ChangeEvent<HTMLInputElement>) => {
    onPick([...(event.target.files ?? [])]);
    // Cleared, so the same files can be chosen again after a fix.
    event.target.value = "";
  };
  return (
    <>
      <Button type="button" variant="outline" onClick={() => input.current?.click()}>
        {icon}
        {label}
      </Button>
      <Input
        ref={(element) => {
          input.current = element;
          if (element !== null) {
            element.webkitdirectory = folder;
          }
        }}
        type="file"
        className="hidden"
        accept={accept}
        multiple={multiple}
        onChange={pick}
      />
    </>
  );
}
