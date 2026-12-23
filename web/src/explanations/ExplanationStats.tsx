import { Trans, useLingui } from "@lingui/react/macro";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { Stats } from "../api/generated/api.ts";
import { marksText, percentText } from "../results/marks.ts";
import { useExplanationNames } from "./names.ts";

/**
 * What the teacher's marks so far show: the satisfied share, then per
 * length asked for (with the median words of the drafts and of the
 * approved texts), per question type and per reason.
 */
export function ExplanationStats({ stats }: { stats: Stats }) {
  const { i18n } = useLingui();
  const share = (satisfied: number, reviewed: number) =>
    `${satisfied} / ${reviewed} · ${percentText(satisfied, reviewed, i18n.locale)}`;
  if (stats.reviewed === 0) {
    return (
      <p className="text-muted-foreground">
        <Trans>No draft is checked yet. The counts appear after the first one.</Trans>
      </p>
    );
  }
  const { satisfied, reviewed } = stats;
  return (
    <div className="flex flex-col gap-4">
      <p>
        <Trans>
          Satisfied with {satisfied} of {reviewed} drafts as they were (
          {percentText(satisfied, reviewed, i18n.locale)}).
        </Trans>
      </p>
      <LengthTable stats={stats} share={share} />
      <TypeTable stats={stats} share={share} />
      <Reasons stats={stats} />
    </div>
  );
}

/** Words as the table shows them: the median, or a dash without one. */
function wordsText(words: number | null | undefined, locale: string): string {
  return words === null || words === undefined ? "—" : marksText(words, locale);
}

/** Per length asked for: checked, satisfied, the median words. */
function LengthTable({
  stats,
  share,
}: {
  stats: Stats;
  share: (satisfied: number, reviewed: number) => string;
}) {
  const { t, i18n } = useLingui();
  const names = useExplanationNames();
  return (
    <Table>
      <caption className="sr-only">{t`By the length asked for`}</caption>
      <TableHeader>
        <TableRow>
          <TableHead>{t`Length asked for`}</TableHead>
          <TableHead>{t`Satisfied / checked`}</TableHead>
          <TableHead>{t`Words of the drafts (median)`}</TableHead>
          <TableHead>{t`Words approved (median)`}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {stats.lengths.map((each) => (
          <TableRow key={each.length}>
            <TableCell className="whitespace-normal">{names.length[each.length]}</TableCell>
            <TableCell>{share(each.satisfied, each.reviewed)}</TableCell>
            <TableCell>{wordsText(each.draft_words, i18n.locale)}</TableCell>
            <TableCell>{wordsText(each.approved_words, i18n.locale)}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/** Per question type: checked and satisfied. */
function TypeTable({
  stats,
  share,
}: {
  stats: Stats;
  share: (satisfied: number, reviewed: number) => string;
}) {
  const { t } = useLingui();
  const names = useExplanationNames();
  return (
    <Table>
      <caption className="sr-only">{t`By the question type`}</caption>
      <TableHeader>
        <TableRow>
          <TableHead>{t`Question type`}</TableHead>
          <TableHead>{t`Satisfied / checked`}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {stats.types.map((each) => (
          <TableRow key={each.item_type}>
            <TableCell className="whitespace-normal">{names.typeName(each.item_type)}</TableCell>
            <TableCell>{share(each.satisfied, each.reviewed)}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/** Why the unsatisfied drafts were not good enough, the reasons given. */
function Reasons({ stats }: { stats: Stats }) {
  const names = useExplanationNames();
  const given = stats.reasons.filter((each) => each.count > 0);
  if (given.length === 0) {
    return null;
  }
  return (
    <div className="flex flex-col gap-1">
      <h3 className="font-semibold">
        <Trans>Why not satisfied</Trans>
      </h3>
      <ul className="flex flex-col gap-1">
        {given.map((each) => (
          <li key={each.reason}>
            {names.reason[each.reason]}: {each.count}
          </li>
        ))}
      </ul>
    </div>
  );
}
