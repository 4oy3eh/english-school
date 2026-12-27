import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { ChevronDown, ChevronUp, Info, ShieldCheck } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { Loading } from "@/components/states/Loading";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import {
  type EventRef,
  type Flag,
  type RecordedEvent,
  type Section,
  useGetBehaviour,
} from "../api/generated/api.ts";
import { EventRow, type Naming } from "./BehaviourEvent.tsx";
import { ClaudeFlags } from "./ClaudeFlags.tsx";
import { FindingText, RuleTitle, SeverityMark } from "./flags.tsx";
import { isView } from "./views.ts";

/**
 * How the student behaved during the test: the flags of Claude's review,
 * then the flags the rules raised, strongest first, each with its numbers
 * and the events it rests on, and everything the runner page recorded.
 * Advisory: a flag never changes the marks.
 */
export function Behaviour({
  testId,
  studentId,
  sections,
}: {
  testId: number;
  studentId: number;
  sections: Section[];
}) {
  const behaviour = useGetBehaviour(testId, studentId);
  let body: ReactNode;
  if (behaviour.isPending) {
    body = <Loading />;
  } else if (behaviour.data?.status !== 200) {
    body = (
      <Problem>
        <Trans>The behaviour did not load. Reload the page.</Trans>
      </Problem>
    );
  } else {
    const { flags, claude_flags, events } = behaviour.data.data;
    body = (
      <>
        <ClaudeFlags flags={claude_flags} />
        <Findings flags={flags} events={events} sections={sections} />
      </>
    );
  }
  return (
    <section aria-labelledby="behaviour" className="flex max-w-3xl flex-col gap-3">
      <h2 id="behaviour" className="text-lg font-semibold">
        <Trans>Behaviour</Trans>
      </h2>
      {body}
    </section>
  );
}

/** The flags, or that nothing was found, then everything recorded. */
function Findings({
  flags,
  events,
  sections,
}: {
  flags: Flag[];
  events: RecordedEvent[];
  sections: Section[];
}) {
  const naming = useNaming(sections, events);
  if (events.length === 0) {
    return (
      <p className="flex items-center gap-2 text-muted-foreground">
        <Info aria-hidden className="size-4 shrink-0" />
        <Trans>Nothing was recorded during this test.</Trans>
      </p>
    );
  }
  return (
    <>
      {flags.length === 0 ? (
        <p className="flex items-center gap-2">
          <ShieldCheck aria-hidden className="size-4 shrink-0 text-success" />
          <Trans>Nothing unusual was recorded.</Trans>
        </p>
      ) : (
        <ul className="flex flex-col gap-3">
          {flags.map((flag) => (
            <FlagItem key={flagKey(flag)} flag={flag} events={events} naming={naming} />
          ))}
        </ul>
      )}
      <Toggle
        label={
          <Plural
            value={events.length}
            one="Everything recorded (# event)"
            other="Everything recorded (# events)"
          />
        }
        events={events}
        naming={naming}
      />
      <p className="text-sm text-muted-foreground">
        <Trans>
          A signal is a reason to look at the events, not a proof. It never changes the marks.
        </Trans>
      </p>
    </>
  );
}

/** One flag: its severity and title, the sentence, and its events. */
function FlagItem({
  flag,
  events,
  naming,
}: {
  flag: Flag;
  events: RecordedEvent[];
  naming: Naming;
}) {
  const ground = events.filter((event) => flag.events.some((ref) => same(ref, event)));
  return (
    <li className="flex flex-col gap-1 rounded-lg bg-muted p-3">
      <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <SeverityMark severity={flag.severity} />
        <span className="font-medium">
          <RuleTitle finding={flag.finding} />
        </span>
      </span>
      <p>
        <FindingText finding={flag.finding} questionName={naming.question} />
      </p>
      <Toggle label={<Trans>Its events</Trans>} events={ground} naming={naming} />
    </li>
  );
}

/** A flag's key: its rule, and its item for a rule raised per item. */
function flagKey(flag: Flag): string {
  const finding = flag.finding;
  return finding.rule === "text_appeared_without_typing"
    ? `${finding.rule}:${finding.item_id}`
    : finding.rule;
}

/** Whether `ref` points at `event`. */
function same(ref: EventRef, event: RecordedEvent): boolean {
  return ref.page === event.page && ref.seq === event.seq;
}

/**
 * A button that shows or hides a list of `events`. Moves between parts,
 * questions opened and paragraphs on screen are many: they show only after
 * a switch.
 */
function Toggle({
  label,
  events,
  naming,
}: {
  label: ReactNode;
  events: RecordedEvent[];
  naming: Naming;
}) {
  const [open, setOpen] = useState(false);
  const [withViews, setWithViews] = useState(false);
  const Icon = open ? ChevronUp : ChevronDown;
  const views = events.filter(isView).length;
  const shown = withViews ? events : events.filter((event) => !isView(event));
  return (
    <div className="flex flex-col gap-2">
      <Button
        variant="outline"
        size="sm"
        className="self-start"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Icon aria-hidden />
        {label}
      </Button>
      {open && views > 0 ? (
        <ViewsSwitch count={views} checked={withViews} onChange={setWithViews} />
      ) : null}
      {open ? (
        <ol className="flex flex-col gap-1 text-sm">
          {shown.map((event) => (
            <EventRow key={`${event.page}:${event.seq}`} event={event} naming={naming} />
          ))}
        </ol>
      ) : null}
    </div>
  );
}

/** The switch that shows the moves between parts, the questions opened and the paragraphs on screen in a list. */
function ViewsSwitch({
  count,
  checked,
  onChange,
}: {
  count: number;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  const labelId = useId();
  return (
    <div className="flex items-center gap-2 text-sm">
      <Switch aria-labelledby={labelId} checked={checked} onCheckedChange={onChange} />
      <span id={labelId}>
        <Plural
          value={count}
          one="Show moves between parts, questions opened and paragraphs on screen (# event)"
          other="Show moves between parts, questions opened and paragraphs on screen (# events)"
        />
      </span>
    </div>
  );
}

/** Names of the questions of `sections`; numbers of the page loads and browsers of `events`. */
function useNaming(sections: Section[], events: RecordedEvent[]): Naming {
  const { t } = useLingui();
  const questions = new Map<number, string>();
  for (const section of sections) {
    section.items.forEach((item, index) => {
      const number = index + 1;
      const title = section.title;
      questions.set(item.id, t`${title}, question ${number}`);
    });
  }
  const parts = new Map(sections.map((section) => [section.id, section.title]));
  const pages = numbered(events.map((event) => event.page));
  const browsers = numbered(events.flatMap((event) => (event.device ? [event.device] : [])));
  return {
    question: (itemId) => questions.get(itemId) ?? t`a question`,
    part: (sectionId) => parts.get(sectionId) ?? t`a part`,
    page: (page) => pages.get(page) ?? 0,
    browser: (device) => browsers.get(device) ?? 0,
  };
}

/** Each distinct value of `values` with its number from 1, in the order they first come. */
function numbered(values: string[]): Map<string, number> {
  const numbers = new Map<string, number>();
  for (const value of values) {
    if (!numbers.has(value)) {
      numbers.set(value, numbers.size + 1);
    }
  }
  return numbers;
}
