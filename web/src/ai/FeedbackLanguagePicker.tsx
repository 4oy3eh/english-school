import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { useId, useState } from "react";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  type FeedbackLanguage,
  getGetFeedbackLanguageQueryKey,
  useGetFeedbackLanguage,
  useSetFeedbackLanguage,
} from "../api/generated/api.ts";
import { isLocale, LANGUAGE_NAMES, LOCALES } from "../i18n/i18n.ts";

/**
 * The language the AI writes the feedback by skill in, for the school: the
 * report prints it for the parents. It saves at once; feedback written
 * before keeps its language.
 */
export function FeedbackLanguagePicker() {
  const language = useGetFeedbackLanguage();
  if (language.isPending) {
    return <Loading />;
  }
  if (language.isError) {
    return <Unreachable />;
  }
  if (language.data.status !== 200) {
    return <ServerProblem status={language.data.status} forRole="teacher" />;
  }
  return <LanguageSelect value={language.data.data.language} />;
}

/** The select, the sentence of what changed and the failure. */
function LanguageSelect({ value }: { value: FeedbackLanguage }) {
  const { t } = useLingui();
  const id = useId();
  const queryClient = useQueryClient();
  const [said, setSaid] = useState("");
  const save = useSetFeedbackLanguage({
    mutation: {
      onSuccess: async () => {
        await queryClient.invalidateQueries({ queryKey: getGetFeedbackLanguageQueryKey() });
      },
    },
  });
  const failed = save.isError || (save.data !== undefined && save.data.status !== 200);
  const choose = (next: string | null) => {
    if (next !== null && isLocale(next)) {
      const name = LANGUAGE_NAMES[next];
      setSaid(t`The AI writes the next feedback in ${name}.`);
      save.mutate({ data: { language: next } });
    }
  };
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <Label htmlFor={id}>
          <Trans>Language of the feedback</Trans>
        </Label>
        <Select
          items={LANGUAGE_NAMES}
          value={save.variables?.data.language ?? value}
          onValueChange={choose}
        >
          <SelectTrigger id={id}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {LOCALES.map((locale) => (
              <SelectItem key={locale} value={locale} lang={locale}>
                {LANGUAGE_NAMES[locale]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
      <p className="sr-only" aria-live="polite">
        {said}
      </p>
      {failed ? (
        <Problem>{t`The change was not saved. Reload the page and try again.`}</Problem>
      ) : null}
    </div>
  );
}
