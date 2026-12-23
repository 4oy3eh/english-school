import { useLingui } from "@lingui/react/macro";
import type { FeedbackLanguage, Length, Reason } from "../api/generated/api.ts";
import { useEditorNames } from "../editor/names.tsx";
import type { AddableType } from "../editor/templates.ts";
import { LOCALES } from "../i18n/i18n.ts";

/** The three languages of a text, `first` (the one the teacher judges in) first. */
export function languagesOf(first: FeedbackLanguage): FeedbackLanguage[] {
  return [first, ...LOCALES.filter((each) => each !== first)];
}

/** The words for the reasons of an unsatisfied mark, the lengths and the question types. */
export function useExplanationNames() {
  const { t } = useLingui();
  const { itemType } = useEditorNames();
  const reason: Record<Reason, string> = {
    wrong: t`It is wrong`,
    too_long: t`Too long`,
    too_short: t`Too short`,
    unclear: t`Hard to follow`,
    not_needed: t`Not worth explaining`,
  };
  const length: Record<Length, string> = {
    short: t`Short, up to 40 words`,
    full: t`Full, up to 100 words`,
  };
  const types: Record<string, string> = itemType;
  /** A question type's name; the server's name when the editor has none. */
  const typeName = (name: string): string => types[name as AddableType] ?? name;
  return { reason, length, typeName };
}
