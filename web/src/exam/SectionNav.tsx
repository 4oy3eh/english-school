import { Trans } from "@lingui/react/macro";
import { Check } from "lucide-react";
import { Button } from "@/components/ui/button";

/** One entry of the section list. */
export interface SectionEntry {
  /** The section's id. */
  id: number;
  /** The section's title (exam content, never translated). */
  title: string;
  /** Whether the section was checked (a lesson); marked with an icon and a word. */
  checked?: boolean;
}

/**
 * The sections of an exam as buttons, the current one marked: a row that
 * wraps on a phone, a column beside the section from `md` up.
 */
export function SectionNav({
  label,
  titles,
  current,
  onPick,
  disabled = false,
}: {
  label: string;
  titles: SectionEntry[];
  current: number;
  onPick: (index: number) => void;
  disabled?: boolean;
}) {
  return (
    <nav aria-label={label}>
      <ol className="flex flex-wrap gap-2 md:flex-col">
        {titles.map((each, position) => (
          <li key={each.id}>
            <Button
              type="button"
              variant={position === current ? "secondary" : "ghost"}
              disabled={disabled}
              aria-current={position === current ? "true" : undefined}
              onClick={() => onPick(position)}
              className="h-auto w-full justify-start py-1.5 text-left whitespace-normal aria-[current=true]:font-semibold"
            >
              {each.title}
              {each.checked ? (
                <span className="ml-auto inline-flex items-center gap-1 text-xs font-normal">
                  <Check aria-hidden className="text-success" />
                  <Trans>checked</Trans>
                </span>
              ) : null}
            </Button>
          </li>
        ))}
      </ol>
    </nav>
  );
}
