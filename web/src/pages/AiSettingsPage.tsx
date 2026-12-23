import { Trans, useLingui } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { Loading } from "@/components/states/Loading";
import { ServerProblem, Unreachable } from "@/components/states/Problem";
import { buttonVariants } from "@/components/ui/button";
import { useGetProviders } from "../api/generated/api.ts";
import { FeedbackLanguagePicker } from "../ai/FeedbackLanguagePicker.tsx";
import { ProviderList } from "../ai/ProviderList.tsx";

/** The pages of the "Settings" section, as tabs under its title. */
function SettingsTabs() {
  const { t } = useLingui();
  return (
    <nav aria-label={t`Settings pages`}>
      <ul className="flex gap-1 border-b pb-2">
        <li>
          <Link
            to="/teacher/settings/ai"
            aria-current="page"
            className={cn(buttonVariants({ variant: "secondary" }), "font-semibold")}
          >
            <Trans>AI</Trans>
          </Link>
        </li>
      </ul>
    </nav>
  );
}

/** The AI providers: the list once it is read, or why it is not. */
function Providers() {
  const providers = useGetProviders();
  if (providers.isPending) {
    return <Loading />;
  }
  if (providers.isError) {
    return <Unreachable />;
  }
  if (providers.data.status !== 200) {
    return <ServerProblem status={providers.data.status} forRole="teacher" />;
  }
  return <ProviderList providers={providers.data.data} />;
}

/**
 * The teacher's "Settings" section, its "AI" page: which AI providers do
 * the app's AI tasks, in which order, and whether each is ready; and the
 * language of the feedback by skill.
 */
export function AiSettingsPage() {
  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <div className="flex flex-col gap-3">
        <h1 className="text-2xl font-semibold">
          <Trans>Settings</Trans>
        </h1>
        <SettingsTabs />
      </div>
      <section aria-labelledby="providers-heading" className="flex flex-col gap-4">
        <div className="flex flex-col gap-1">
          <h2 id="providers-heading" className="text-xl font-semibold">
            <Trans>AI providers</Trans>
          </h2>
          <p className="text-muted-foreground">
            <Trans>
              An AI task goes to the first provider that is on and ready, and to the next one if it
              fails.
            </Trans>
          </p>
        </div>
        <Providers />
      </section>
      <section aria-labelledby="feedback-language-heading" className="flex flex-col gap-4">
        <div className="flex flex-col gap-1">
          <h2 id="feedback-language-heading" className="text-xl font-semibold">
            <Trans>Feedback by skill</Trans>
          </h2>
          <p className="text-muted-foreground">
            <Trans>
              The AI writes the feedback on a marked work in this language. The report prints it for
              the student and the parents, so choose the language they read.
            </Trans>
          </p>
          <p className="text-muted-foreground">
            <Trans>
              Explanations of questions below B2 are shown in this language too; from B2 up, in
              English.
            </Trans>
          </p>
        </div>
        <FeedbackLanguagePicker />
      </section>
    </div>
  );
}
