import { Trans, useLingui } from "@lingui/react/macro";
import { SelectField } from "@/components/SelectField";
import { TextField } from "@/components/TextField";
import { type ExamSummary, Level, Status } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { type BankSearch, type BankSort, validateBankSearch, yearsOf } from "./bankSearch.ts";

/** The value of a select that filters nothing. */
const ALL = "all";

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
      <SelectField
        id="bank-level"
        label={<Trans>Level</Trans>}
        items={{
          [ALL]: t`All levels`,
          ...Object.fromEntries(levels.map((level) => [level, LEVEL_NAMES[level]])),
        }}
        value={search.level ?? ALL}
        onPick={(level) => change({ level })}
      />
      <SelectField
        id="bank-year"
        label={<Trans>Year</Trans>}
        items={years}
        value={search.year === undefined ? ALL : String(search.year)}
        onPick={(year) => change({ year: year === "none" ? year : Number(year) })}
      />
      <SelectField
        id="bank-status"
        label={<Trans>Status</Trans>}
        items={{ [ALL]: t`Any status`, [Status.draft]: t`Draft`, [Status.published]: t`Published` }}
        value={search.status ?? ALL}
        onPick={(status) => change({ status })}
      />
      <SelectField
        id="bank-sort"
        label={<Trans>Sort by</Trans>}
        items={sorts}
        value={search.sort ?? "level"}
        onPick={(sort) => change({ sort })}
      />
    </div>
  );
}
