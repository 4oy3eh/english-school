import { Trans, useLingui } from "@lingui/react/macro";
import type { ReactNode } from "react";
import { TextField } from "@/components/TextField";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { type ExamSummary, Level, Status } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { type BankSearch, type BankSort, validateBankSearch, yearsOf } from "./bankSearch.ts";

/** The value of a select that filters nothing. */
const ALL = "all";

/** A labelled select of `items` (value → label), in the filter row. */
function FilterSelect({
  id,
  label,
  items,
  value,
  onPick,
}: {
  id: string;
  label: ReactNode;
  items: Record<string, string>;
  value: string;
  onPick: (value: string) => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Select
        items={items}
        value={value}
        onValueChange={(picked: string | null) => onPick(picked ?? ALL)}
      >
        <SelectTrigger id={id} className="min-w-36">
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

/**
 * The bank's search field, its filters by level, year and status, and the
 * sort. Only the levels and years the bank has are offered.
 */
export function BankFilters({
  exams,
  search,
  onChange,
}: {
  exams: ExamSummary[];
  search: BankSearch;
  onChange: (next: BankSearch) => void;
}) {
  const { t } = useLingui();
  const change = (patch: Record<string, unknown>) =>
    onChange(validateBankSearch({ ...search, ...patch }));
  const levels = Object.values(Level).filter((level) => exams.some((exam) => exam.level === level));
  const years: Record<string, string> = { [ALL]: t`All years` };
  for (const year of yearsOf(exams)) {
    years[String(year)] = String(year);
  }
  if (exams.some((exam) => exam.year == null)) {
    years.none = t`No year`;
  }
  const sorts: Record<BankSort, string> = {
    level: t`Level`,
    year: t`Year, newest first`,
    title: t`Title`,
  };
  return (
    <div className="flex flex-wrap items-end gap-3">
      <TextField
        id="bank-search"
        type="search"
        label={<Trans>Search by title</Trans>}
        className="w-full sm:w-64"
        value={search.q ?? ""}
        onChange={(event) => change({ q: event.target.value })}
      />
      <FilterSelect
        id="bank-level"
        label={<Trans>Level</Trans>}
        items={{
          [ALL]: t`All levels`,
          ...Object.fromEntries(levels.map((level) => [level, LEVEL_NAMES[level]])),
        }}
        value={search.level ?? ALL}
        onPick={(level) => change({ level })}
      />
      <FilterSelect
        id="bank-year"
        label={<Trans>Year</Trans>}
        items={years}
        value={search.year === undefined ? ALL : String(search.year)}
        onPick={(year) => change({ year: year === "none" ? year : Number(year) })}
      />
      <FilterSelect
        id="bank-status"
        label={<Trans>Status</Trans>}
        items={{ [ALL]: t`Any status`, [Status.draft]: t`Draft`, [Status.published]: t`Published` }}
        value={search.status ?? ALL}
        onPick={(status) => change({ status })}
      />
      <FilterSelect
        id="bank-sort"
        label={<Trans>Sort by</Trans>}
        items={sorts}
        value={search.sort ?? "level"}
        onPick={(sort) => change({ sort })}
      />
    </div>
  );
}
