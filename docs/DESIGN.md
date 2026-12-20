# Design system

Read this before any UI work. Screens are built from the components in
`web/src/components/ui` (shadcn/ui on Base UI, Tailwind v4) and the tokens
below. A screen that needs something this file does not cover gets the
rule added here in the same PR.

## Who uses which screen

| User | Device | Screens | What matters |
|---|---|---|---|
| Teacher | Laptop or desktop, 1280–1920 px, mouse and keyboard | Exam bank, preview, editor, results, card entry, the teacher's side of a lesson | Density: much on one screen, few clicks, keyboard flows (card entry: word, Tab, translation, Enter). Shows the student's view while setting up. |
| Student | Phone first (360–430 px), also a school PC; children from about 7 (Starters, Movers) | Flashcards, exams, the student's side of a lesson | One task per screen, large touch targets, high contrast, short plain text. Never a timer in flashcards; no speed pressure anywhere outside an exam. |
| Class | Projector or shared screen (step 5.2) | The class screen of a lesson | Readable from the back of the room; never the answer key or names. |

The login page uses the student theme: anyone may open it on a phone.

## Themes

One token set, two themes, chosen by `data-theme` on `<html>` (or on an
inner element: the exam preview shows the student's view in a
`data-theme="student"` frame):

- **`teacher`**: the base, compact (`base-nova` preset). Body text 14 px,
  controls 32–36 px high.
- **`student`**: everything larger through the same tokens: `--spacing`,
  `--text-*` and `--radius` are overridden, so `p-2` or `text-sm` scales
  with the theme. Body text 18 px; every control at least 44 px high (a
  floor in `index.css`; `min-h-11` would be 55 px there), at least 8 px
  apart. Contrast at least 7:1 for body text
  (WCAG AAA), 4.5:1 for the rest.

A page never picks sizes per theme itself; it uses the tokens and lets the
theme scale them. The theme follows the user's role; light only for now
(no dark theme until someone asks).

## Tokens

All in `web/src/index.css`; nothing outside it holds a raw colour, size or
font.

- **Colours:** neutral greys plus one accent, teal (`--primary`). Semantic
  tokens only: `background`, `foreground`, `muted`, `primary`, `destructive`,
  `success` (a correct answer), `warning`, `border`, `ring`. Correct and
  wrong are never shown by colour alone: always with an icon or a word too.
- **Type:** Geist (variable, self-hosted, Cyrillic included), one family.
  Weights 400, 500 and 600 only. Scale: `text-xs` to `text-2xl`; a page has
  one `h1`, headings never skip a level.
- **Spacing:** the Tailwind scale on `--spacing`; no arbitrary values
  (`p-[13px]`).
- **Radius:** `--radius` and its steps; no per-component radius.
- **Motion:** short (150–200 ms), only for state changes; none with
  `prefers-reduced-motion`.

## Language

- Every interface string goes through Lingui (`<Trans>`, `` t`…` ``) in
  English; the catalogs carry Ukrainian and Russian. Plurals with ICU
  `plural`, never by hand.
- Exam content (texts, questions, options, keys) is never translated.
- Dates and numbers through `Intl` with the chosen language.
- Plain, short words; say what to do next ("Reload the page"), not what
  went wrong inside.

## Banned defaults

The usual signs of a generated UI, and of an unfriendly one:

- Purple or indigo gradients, gradient text, glass effects, glowing
  shadows, decorative blobs.
- Cards inside cards; a card around every block; shadows on everything.
- Everything centred; a hero section on a working screen.
- Emoji as icons (icons come from `lucide-react`); all-caps labels.
- Native `alert()`, `confirm()` or `prompt()`: in-app dialogs only.
- Raw `<button>`, `<input>` or `<select>` on a page where a component
  exists.
- Leaderboards, speed scores or countdowns for students outside an exam.
- Placeholder text instead of a label.

## Accessibility

WCAG 2.2 AA everywhere, AAA contrast for students' body text. Every
control has a label, focus is always visible, everything works by keyboard.
Checked by oxlint `jsx-a11y` and by Playwright with axe at 375 and 1440 px
(`mise run check`), and by the `ui-review` skill. The same Playwright run
scans each rendered page with Impeccable's detector (the banned defaults
above, tiny text, cramped padding, small touch targets).

## Browsers

Tailwind v4 needs Chrome 111+, Safari 16.4+ (iOS 16.4) and Firefox 128+;
older phones get broken styling (the owner accepted this on 2026-12-20).
Avoid features newer than those (`field-sizing`, `@starting-style`).

## Screens copied from real products

- The exam runner copies the Cambridge digital exam screen (timer on top,
  review ticks, a question navigator), not an invention (`PLAN.md`
  step 3.2).
- The lesson's two screens follow Pear Deck and Nearpod (`PLAN.md`
  step 5.2).
