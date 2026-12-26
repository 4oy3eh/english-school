import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { ArrowDown, ArrowUp, CircleCheck, CircleOff, Clock, Info, Wrench } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { Problem } from "@/components/states/Problem";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import {
  type ProviderState,
  getGetProvidersQueryKey,
  getSetProvidersMutationKey,
  useSetProviders,
} from "../api/generated/api.ts";
import { API_SETUP, PROVIDER_TITLES, agoText, moved, settingsOf } from "./providers.ts";

/**
 * The providers in the teacher's order, each with its switch, its state in
 * words and "Move up" and "Move down". A change shows at once and is sent
 * as the whole new order; the changes go one after the other, so the last
 * one is what the server keeps.
 */
export function ProviderList({ providers }: { providers: ProviderState[] }) {
  const { t } = useLingui();
  const queryClient = useQueryClient();
  const queryKey = getGetProvidersQueryKey();
  const mutationKey = getSetProvidersMutationKey();
  const [said, setSaid] = useState("");
  const save = useSetProviders({
    mutation: {
      mutationKey,
      scope: { id: "ai-providers" },
      // Once the last change is in, the list is read again from the server.
      onSettled: async () => {
        if (queryClient.isMutating({ mutationKey }) <= 1) {
          await queryClient.invalidateQueries({ queryKey });
        }
      },
    },
  });
  const change = async (next: ProviderState[], words: string) => {
    await queryClient.cancelQueries({ queryKey });
    queryClient.setQueryData(queryKey, { data: next, status: 200, headers: new Headers() });
    setSaid(words);
    save.mutate({ data: settingsOf(next) });
  };
  const failed = save.isError || (save.data !== undefined && save.data.status !== 200);
  return (
    <div className="flex flex-col gap-4">
      {providers.some((provider) => provider.enabled && provider.ready) ? null : <TasksWait />}
      <ol className="divide-y rounded-lg border">
        {providers.map((provider, index) => (
          <ProviderRow
            key={provider.name}
            provider={provider}
            place={index + 1}
            last={index === providers.length - 1}
            onMove={(by) => {
              const title = PROVIDER_TITLES[provider.name];
              const place = index + by + 1;
              void change(moved(providers, index, index + by), t`${title} is number ${place} now.`);
            }}
            onSwitch={(enabled) => {
              const title = PROVIDER_TITLES[provider.name];
              const next = providers.map((each) =>
                each.name === provider.name ? { ...each, enabled } : each,
              );
              void change(next, enabled ? t`${title} is on.` : t`${title} is off.`);
            }}
          />
        ))}
      </ol>
      <p className="sr-only" aria-live="polite">
        {said}
      </p>
      {failed ? (
        <Problem>{t`The change was not saved. Reload the page and try again.`}</Problem>
      ) : null}
    </div>
  );
}

/** One provider: its place, name and state, its switch, up and down. */
function ProviderRow({
  provider,
  place,
  last,
  onMove,
  onSwitch,
}: {
  provider: ProviderState;
  place: number;
  last: boolean;
  onMove: (by: -1 | 1) => void;
  onSwitch: (enabled: boolean) => void;
}) {
  const { t } = useLingui();
  const nameId = useId();
  const statusId = useId();
  const title = PROVIDER_TITLES[provider.name];
  return (
    <li className="flex flex-wrap items-start gap-x-4 gap-y-2 p-4">
      <span aria-hidden className="w-4 text-muted-foreground tabular-nums">
        {place}
      </span>
      <div className="flex min-w-0 flex-1 basis-60 flex-col gap-1">
        <span id={nameId} className="font-medium">
          {title}
        </span>
        <div id={statusId} className="flex flex-col gap-1">
          <ProviderStatus provider={provider} />
        </div>
      </div>
      <div className="flex items-center gap-2">
        <Switch
          aria-labelledby={nameId}
          aria-describedby={provider.configured ? undefined : statusId}
          checked={provider.enabled}
          disabled={!provider.configured}
          onCheckedChange={onSwitch}
        />
        <Button
          type="button"
          variant="ghost"
          size="icon"
          aria-label={t`Move ${title} up`}
          disabled={place === 1}
          onClick={() => onMove(-1)}
        >
          <ArrowUp aria-hidden />
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          aria-label={t`Move ${title} down`}
          disabled={last}
          onClick={() => onMove(1)}
        >
          <ArrowDown aria-hidden />
        </Button>
      </div>
    </li>
  );
}

/** A provider's state: an icon and words, then what to do when it waits. */
function ProviderStatus({ provider }: { provider: ProviderState }) {
  const { i18n } = useLingui();
  if (provider.name !== "claude_code" && !provider.configured) {
    return <ApiNotSetUp setup={API_SETUP[provider.name]} />;
  }
  if (!provider.enabled) {
    return (
      <Status icon={<CircleOff aria-hidden className="size-4 shrink-0 text-muted-foreground" />}>
        <Trans>Off: it gets no tasks.</Trans>
      </Status>
    );
  }
  if (provider.name !== "claude_code") {
    return provider.ready ? (
      <Status icon={<CircleCheck aria-hidden className="size-4 shrink-0 text-success" />}>
        <Trans>Ready.</Trans>
      </Status>
    ) : (
      <ApiNotSetUp setup={API_SETUP[provider.name]} />
    );
  }
  const seen = provider.seen_seconds_ago;
  const ago = seen === null || seen === undefined ? null : agoText(seen, i18n.locale);
  if (provider.ready) {
    return (
      <Status icon={<CircleCheck aria-hidden className="size-4 shrink-0 text-success" />}>
        <Trans>Ready: the skill asked for work {ago}.</Trans>
      </Status>
    );
  }
  return (
    <>
      <Status icon={<Clock aria-hidden className="size-4 shrink-0 text-warning" />}>
        {ago === null ? (
          <Trans>Waiting for the skill: it has not asked for work yet.</Trans>
        ) : (
          <Trans>Waiting for the skill: it last asked for work {ago}.</Trans>
        )}
      </Status>
      <p className="text-muted-foreground">
        <Trans>
          In Claude Code, open this project's folder and run <code>/ai-worker</code>.
        </Trans>
      </p>
    </>
  );
}

/**
 * An API provider without its key or model in the server's environment: it
 * is off and cannot be turned on until both are set.
 */
function ApiNotSetUp({ setup: [key, model] }: { setup: [string, string] }) {
  return (
    <>
      <Status icon={<Wrench aria-hidden className="size-4 shrink-0 text-warning" />}>
        <Trans>Off: the server has no key or model for it, so it cannot be turned on.</Trans>
      </Status>
      <p className="text-muted-foreground">
        <Trans>
          Set <code>{key}</code> and <code>{model}</code> in the server's environment, then restart
          it.
        </Trans>
      </p>
    </>
  );
}

/** An icon and a sentence on one line. */
function Status({ icon, children }: { icon: ReactNode; children: ReactNode }) {
  return (
    <p className="flex items-center gap-2">
      {icon}
      <span>{children}</span>
    </p>
  );
}

/** Shown while no provider is both on and ready: the tasks wait. */
function TasksWait() {
  return (
    <Alert role="note">
      <Info aria-hidden />
      <AlertTitle>
        <Trans>AI tasks wait</Trans>
      </AlertTitle>
      <AlertDescription>
        <Trans>No provider is on and ready. Tasks wait until one is.</Trans>
      </AlertDescription>
    </Alert>
  );
}
