import { Trans } from "@lingui/react/macro";
import { Check, CircleAlert, Clock } from "lucide-react";
import { useId } from "react";
import { Button } from "@/components/ui/button";

/** One entry of the section list. */
export interface SectionEntry {
  /** The section's id. */
  id: number;
  /** The section's title (exam content, never translated). */
  title: string;
  /** Whether the section was checked (a lesson); marked with an icon and a word. */
  checked?: boolean;
  /** The group it is listed under, such as its paper (exam content). */
  group?: string;
  /** Whether it has something to fix (the editor); marked with an icon and words. */
  flagged?: boolean;
  /** Whether a task in it waits for the teacher's marks (a student's work); an icon and words. */
  toMark?: boolean;
}

/** Props of the section list. */
interface SectionNavProps {
  /** The name of the list, read out. */
  label: string;
  /** The sections in exam order. */
  titles: SectionEntry[];
  /** Index of the current section. */
  current: number;
  /** Called with the index of the picked section. */
  onPick: (index: number) => void;
  /** Whether picking is off (someone else has control). */
  disabled?: boolean;
}

/** Runs of consecutive sections with the same group, keeping each one's index. */
function groupsOf(titles: SectionEntry[]) {
  const groups: { name: string; entries: { entry: SectionEntry; position: number }[] }[] = [];
  titles.forEach((entry, position) => {
    const last = groups.at(-1);
    if (last !== undefined && last.name === entry.group) {
      last.entries.push({ entry, position });
    } else {
      groups.push({ name: entry.group ?? "", entries: [{ entry, position }] });
    }
  });
  return groups;
}

/** The buttons of some sections, the current one marked. */
function SectionList({
  entries,
  current,
  onPick,
  disabled,
  labelledBy,
}: Omit<SectionNavProps, "label" | "titles" | "disabled"> & {
  entries: { entry: SectionEntry; position: number }[];
  disabled: boolean;
  labelledBy?: string;
}) {
  return (
    <ol className="flex flex-wrap gap-2 md:flex-col" aria-labelledby={labelledBy}>
      {entries.map(({ entry, position }) => (
        <li key={entry.id}>
          <Button
            type="button"
            variant={position === current ? "secondary" : "ghost"}
            disabled={disabled}
            aria-current={position === current ? "true" : undefined}
            onClick={() => onPick(position)}
            className="h-auto w-full justify-start py-1.5 text-left whitespace-normal aria-[current=true]:font-semibold"
          >
            {entry.title}
            {entry.flagged ? (
              <span className="ml-auto inline-flex items-center gap-1 text-xs font-normal">
                <CircleAlert aria-hidden className="text-destructive" />
                <Trans>to fix</Trans>
              </span>
            ) : null}
            {entry.toMark ? (
              <span className="ml-auto inline-flex items-center gap-1 text-xs font-normal">
                <Clock aria-hidden className="text-warning" />
                <Trans>to mark</Trans>
              </span>
            ) : null}
            {entry.checked ? (
              <span className="ml-auto inline-flex items-center gap-1 text-xs font-normal">
                <Check aria-hidden className="text-success" />
                <Trans>checked</Trans>
              </span>
            ) : null}
          </Button>
        </li>
      ))}
    </ol>
  );
}

/**
 * The sections of an exam as buttons, the current one marked: a row that
 * wraps on a phone, a column beside the section from `md` up. Sections
 * with a group (their paper) are listed under its name.
 */
export function SectionNav({ label, titles, current, onPick, disabled = false }: SectionNavProps) {
  const id = useId();
  if (!titles.some((entry) => entry.group !== undefined)) {
    const entries = titles.map((entry, position) => ({ entry, position }));
    return (
      <nav aria-label={label}>
        <SectionList entries={entries} current={current} onPick={onPick} disabled={disabled} />
      </nav>
    );
  }
  return (
    <nav aria-label={label} className="flex flex-col gap-3">
      {groupsOf(titles).map((group, index) => (
        <div key={`${group.name}-${index}`} className="flex flex-col gap-1">
          <p id={`${id}-${index}`} className="px-2.5 text-xs font-medium text-muted-foreground">
            {group.name}
          </p>
          <SectionList
            entries={group.entries}
            current={current}
            onPick={onPick}
            disabled={disabled}
            labelledBy={`${id}-${index}`}
          />
        </div>
      ))}
    </nav>
  );
}
