# i18n

The interface languages (Lingui): English is the source text in the code,
Ukrainian and Russian come from the PO catalogs in `src/locales/`. Exam
content is never translated (`docs/DESIGN.md`).

| Item             | Where                | What it does                                                                                                              |
| ---------------- | -------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| `LOCALES`        | `i18n.ts`            | The languages: `en`, `uk`, `ru`; `Locale` is one of them.                                                                 |
| `LANGUAGE_NAMES` | `i18n.ts`            | Each language by its own name, for `LanguagePicker` and the feedback's language in Settings › AI.                         |
| `initialLocale`  | `i18n.ts`            | The language to start with: the saved choice, else the first of the browser's languages we have, else English.            |
| `activateLocale` | `i18n.ts`            | Loads a catalog, switches the interface to it and sets `<html lang>`; `main.tsx` calls it before the first render.        |
| `chooseLocale`   | `i18n.ts`            | The same, and saves the choice in `localStorage`.                                                                         |
| `shortDate`      | `dates.ts`           | A date as "12 Dec" / "12 груд." / "12 дек." through `Intl` in the interface language; the year only when not this year's. |
| `longDate`       | `dates.ts`           | A full date as "22 December 2026" / "22 грудня 2026 р." / "22 декабря 2026 г.", for the printed report.                   |
| `LanguagePicker` | `LanguagePicker.tsx` | The select in the root layout; each language is named in itself.                                                          |
| `*.po` module    | `po.d.ts`            | The type of a catalog import, which the Lingui Vite plugin compiles.                                                      |

Strings are wrapped with the macros (`<Trans>` from `@lingui/react/macro`,
`` t`…` `` from `useLingui()`); then `pnpm run i18n:extract` adds them to
the catalogs, where the Ukrainian and Russian `msgstr` are filled in. The
gate fails while a catalog is out of date (`i18n-sync`) or a translation is
empty (`i18n-missing`).
