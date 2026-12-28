import { Trans, useLingui } from "@lingui/react/macro";
import type { RecordedEvent } from "../api/generated/api.ts";

/** How the events name what they point at. */
export interface Naming {
  /** A question by its item id: "Reading Part 1, question 3". */
  question: (itemId: number) => string;
  /** The number of a page load, from 1 in the order they came. */
  page: (page: string) => number;
  /** The number of a browser by its id, from 1 in the order they came. */
  browser: (device: string) => number;
  /** A part by its section id: "Reading Part 2". */
  part: (sectionId: number) => string;
}

/** Milliseconds as minutes and seconds: "3:05". */
function clock(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** One recorded event: its page load, when on it, and what happened. */
export function EventRow({ event, naming }: { event: RecordedEvent; naming: Naming }) {
  const page = naming.page(event.page);
  const at = clock(event.page_ms);
  return (
    <li className="flex flex-wrap gap-x-3">
      <span className="text-muted-foreground tabular-nums">
        <Trans>
          Page load {page} · {at}
        </Trans>
      </span>
      <span>
        <EventText event={event} naming={naming} />
      </span>
      {event.kind === "paste_blocked" && event.refused_text ? (
        <RefusedText text={event.refused_text} chars={event.chars ?? 0} />
      ) : null}
    </li>
  );
}

/**
 * The text of a refused paste as the student tried to paste it (kept since
 * 2026-12-28). The page sends its first 4000 code points; a cut text says
 * how much of it is shown. Both count UTF-16 units, as `chars` does.
 */
function RefusedText({ text, chars }: { text: string; chars: number }) {
  const kept = text.length;
  return (
    <figure className="flex basis-full flex-col gap-1">
      {kept < chars ? (
        <figcaption className="text-muted-foreground">
          <Trans>Its beginning, {kept} characters:</Trans>
        </figcaption>
      ) : null}
      <blockquote className="max-w-prose border-l-2 pl-3 break-words whitespace-pre-wrap">
        {text}
      </blockquote>
    </figure>
  );
}

/** What happened, in words. */
function EventText({ event, naming }: { event: RecordedEvent; naming: Naming }) {
  const chars = event.chars ?? 0;
  const question =
    event.item_id === null || event.item_id === undefined ? null : naming.question(event.item_id);
  switch (event.kind) {
    case "page_load": {
      const browser = naming.browser(event.device ?? "");
      const agent = event.user_agent ?? "";
      return (
        <>
          <Trans>Opened the test in browser {browser}</Trans>{" "}
          <span className="break-all text-muted-foreground">{agent}</span>
        </>
      );
    }
    case "hidden":
      return <Trans>Left the page: another tab or app</Trans>;
    case "visible":
      return <Trans>Came back to the page</Trans>;
    case "blur":
      return <Trans>Went to another window</Trans>;
    case "focus":
      return <Trans>Came back to the window</Trans>;
    case "answer":
      return <Trans>Answered {question}</Trans>;
    case "paste":
      return event.input_type ? (
        <Trans>The keyboard put in {chars} characters of the test's own text</Trans>
      ) : (
        <Trans>Pasted {chars} characters copied in the test</Trans>
      );
    case "paste_blocked":
      return event.input_type ? (
        <Trans>
          A keyboard's text of {chars} characters (its clipboard or dictation) was refused
        </Trans>
      ) : (
        <Trans>A paste of {chars} characters from outside was refused</Trans>
      );
    case "insert":
      return event.scripted === true ? (
        <Trans>
          A script put {chars} characters into {question}
        </Trans>
      ) : (
        <Trans>
          {chars} characters came into {question} without typing
        </Trans>
      );
    case "part":
      return <PartText event={event} naming={naming} />;
    case "open":
      return <Trans>Opened {question}</Trans>;
    case "device_info":
      return <DeviceText event={event} naming={naming} />;
    case "para":
      return <ParaText event={event} naming={naming} />;
    case "input_stats":
      return <InputStatsText event={event} question={question} />;
    case "translated":
      return <TranslatedText event={event} />;
    case "untranslated":
      return <Trans>The page is back in English</Trans>;
  }
}

/**
 * How the text of a question's field arrived since the last such event:
 * letters typed one by one, whole words and phrases at once (a phone's
 * suggestions, swipe typing, dictation), words replaced (autocorrect).
 */
function InputStatsText({ event, question }: { event: RecordedEvent; question: string | null }) {
  const stats = event.input_stats;
  const typed = stats?.typed ?? 0;
  const words = stats?.words ?? 0;
  const wordChars = stats?.word_chars ?? 0;
  const phrases = stats?.phrases ?? 0;
  const phraseChars = stats?.phrase_chars ?? 0;
  const replaced = stats?.replaced ?? 0;
  return (
    <Trans>
      How {question} was written: {typed} characters typed one by one, {words} whole words at once (
      {wordChars} characters), {phrases} phrases at once ({phraseChars} characters), {replaced}{" "}
      words replaced
    </Trans>
  );
}

/**
 * The browser started translating the page: since the app blocks it
 * (2026-12-28), the student turned it on, and the answers given until the
 * page is back in English are annulled by the integrity review.
 */
function TranslatedText({ event }: { event: RecordedEvent }) {
  const language = event.translated_to ?? null;
  const signs = event.detected_by ?? "";
  return (
    <>
      {language === null ? (
        <Trans>
          The browser translated the page: answers given while it is translated do not count
        </Trans>
      ) : (
        <Trans>
          The browser translated the page into {language}: answers given while it is translated do
          not count
        </Trans>
      )}{" "}
      <span className="text-muted-foreground">({signs})</span>
    </>
  );
}

/**
 * Paragraphs of a part's long text that stayed on screen, counted from 1
 * for the teacher (the event counts from 0).
 */
function ParaText({ event, naming }: { event: RecordedEvent; naming: Naming }) {
  const part = naming.part(event.section_id ?? 0);
  const from = (event.para_from ?? 0) + 1;
  const to = (event.para_to ?? 0) + 1;
  return from === to ? (
    <Trans>
      {part}: paragraph {from} on screen
    </Trans>
  ) : (
    <Trans>
      {part}: paragraphs {from}–{to} on screen
    </Trans>
  );
}

/** A move: the part shown, or the review. */
function PartText({ event, naming }: { event: RecordedEvent; naming: Naming }) {
  if (event.section_id === null || event.section_id === undefined) {
    return <Trans>Went to the review of the answers</Trans>;
  }
  const part = naming.part(event.section_id);
  return <Trans>Went to {part}</Trans>;
}

/** A browser's device: its screen, its pixel ratio and its model when known. */
function DeviceText({ event, naming }: { event: RecordedEvent; naming: Naming }) {
  const { i18n } = useLingui();
  const number = new Intl.NumberFormat(i18n.locale, { maximumFractionDigits: 2 });
  const browser = naming.browser(event.device ?? "");
  const width = number.format(event.screen_w ?? 0);
  const height = number.format(event.screen_h ?? 0);
  const ratio = number.format((event.dpr_pct ?? 100) / 100);
  const model = event.model;
  return model ? (
    <Trans>
      Browser {browser} runs on {model}: a screen of {width} × {height}, pixel ratio {ratio}
    </Trans>
  ) : (
    <Trans>
      Browser {browser}: a screen of {width} × {height}, pixel ratio {ratio}
    </Trans>
  );
}
