/**
 * Whether the browser translated the runner page (owner, 2026-12-28). The
 * app asks every translator not to translate its pages (`index.html`), so
 * a test that is translated anyway was translated because the student made
 * it so; the integrity review annuls the answers given meanwhile. No
 * browser tells a page about a translation, so it is read from what the
 * translators leave (`docs/DECISIONS.md`, "Page translation"):
 *
 * - `class`: Chrome puts `translated-ltr` or `translated-rtl` on `<html>`
 *   a few hundred milliseconds before it changes any text;
 * - `lang`: Chrome, Safari and Firefox (since 123) rewrite `<html lang>` to
 *   the target language; the app's own value is its interface language;
 * - `font`: Edge (Microsoft Translator) wraps the text it translated in
 *   `<font _msttexthash …>`, Chrome and the Google Translate extension in
 *   `<font style="vertical-align: inherit;">`;
 * - `sentinel`: a hidden English sentence of the page whose text changed,
 *   for any other translator that replaces the page's text.
 */
import { i18n } from "@lingui/core";
import type { Recorded } from "./recorder.ts";

/** What showed a translation, as the event names it. */
type Sign = "class" | "lang" | "font" | "sentinel";

/** The signs in the order the event lists them. */
const SIGNS: readonly Sign[] = ["class", "lang", "font", "sentinel"];

/** The classes Chrome puts on `<html>` while the page is translated. */
const TRANSLATED_CLASSES = ["translated-ltr", "translated-rtl"];

/** The `<font>` wrappers translators put around the text they translated. */
const TRANSLATOR_FONT =
  'font[_msttexthash], font[_msthash], font[_mstmutation], font[style*="vertical-align: inherit"]';

/** The hidden sentence a translator would change. */
const SENTINEL_TEXT = "Read the text and answer the questions.";

/** A language tag as the server takes it. */
const LANGUAGE_TAG = /^[A-Za-z0-9-]{1,35}$/;

/**
 * How long after the first sign the event is recorded, with the time of
 * that sign: Chrome writes the language a moment after its class.
 */
const SETTLE_MS = 1000;

/** The signs of a translation now. */
function signsNow(sentinel: HTMLElement): Set<Sign> {
  const html = document.documentElement;
  const found = new Set<Sign>();
  if (TRANSLATED_CLASSES.some((name) => html.classList.contains(name))) {
    found.add("class");
  }
  if (html.lang !== "" && html.lang !== i18n.locale) {
    found.add("lang");
  }
  if (document.querySelector(TRANSLATOR_FONT) !== null) {
    found.add("font");
  }
  if (sentinel.textContent !== SENTINEL_TEXT) {
    found.add("sentinel");
  }
  return found;
}

/** The hidden English sentence, added to the page's body. */
function addSentinel(): HTMLElement {
  const sentinel = document.createElement("span");
  sentinel.textContent = SENTINEL_TEXT;
  sentinel.setAttribute("aria-hidden", "true");
  sentinel.dataset.translationSentinel = "";
  // Hidden by clipping, not `display: none`: a translator may skip what
  // is not rendered.
  Object.assign(sentinel.style, {
    position: "absolute",
    width: "1px",
    height: "1px",
    overflow: "hidden",
    clipPath: "inset(50%)",
    whiteSpace: "nowrap",
  });
  document.body.append(sentinel);
  return sentinel;
}

/** A translation seen and not recorded yet. */
interface Pending {
  /** When its first sign came, on the page's clock. */
  at: number;
  /** Every sign seen since. */
  signs: Set<Sign>;
  /** The language the translator wrote, when it did. */
  lang: string | undefined;
  /** The timer that records it. */
  timer: ReturnType<typeof setTimeout>;
}

/**
 * Watches the page for a translation while the runner is mounted: records
 * `translated` (its signs, and the language when the translator wrote one)
 * when one starts and `untranslated` when every sign is gone. Returns what
 * stops watching.
 */
export function watchTranslation(record: (what: Recorded, pageMs?: number) => void): () => void {
  const sentinel = addSentinel();
  let translated = false;
  let pending: Pending | undefined;
  const flush = () => {
    if (pending !== undefined) {
      clearTimeout(pending.timer);
      const detected = SIGNS.filter((sign) => pending?.signs.has(sign)).join(",");
      record(
        { kind: "translated", detected_by: detected, translated_to: pending.lang },
        pending.at,
      );
      pending = undefined;
    }
  };
  const check = () => {
    const signs = signsNow(sentinel);
    const lang = document.documentElement.lang;
    const written = signs.has("lang") && LANGUAGE_TAG.test(lang) ? lang : undefined;
    if (signs.size > 0 && !translated) {
      translated = true;
      pending = {
        at: Math.round(performance.now()),
        signs,
        lang: written,
        timer: setTimeout(flush, SETTLE_MS),
      };
    } else if (signs.size > 0 && pending !== undefined) {
      signs.forEach((sign) => pending?.signs.add(sign));
      pending.lang = written ?? pending.lang;
    } else if (signs.size === 0 && translated) {
      flush();
      translated = false;
      record({ kind: "untranslated" });
    }
  };
  const observer = new MutationObserver(check);
  observer.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["class", "lang"],
  });
  observer.observe(document.body, { childList: true, subtree: true });
  observer.observe(sentinel, { characterData: true, childList: true, subtree: true });
  check();
  return () => {
    observer.disconnect();
    flush();
    sentinel.remove();
  };
}
