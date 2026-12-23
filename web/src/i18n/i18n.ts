import { i18n, type Messages } from "@lingui/core";

/** The interface languages; English is the source text in the code. */
export const LOCALES = ["en", "uk", "ru"] as const;

/** One of the interface languages. */
export type Locale = (typeof LOCALES)[number];

/** Each language by its own name, so anyone can find theirs. */
export const LANGUAGE_NAMES: Record<Locale, string> = {
  en: "English",
  uk: "Українська",
  ru: "Русский",
};

/** Where the user's choice is kept between visits. */
const STORAGE_KEY = "language";

/** Each language's catalog, compiled from its PO file by the Lingui Vite plugin. */
const catalogs: Record<Locale, () => Promise<{ messages: Messages }>> = {
  en: () => import("../locales/en.po"),
  uk: () => import("../locales/uk.po"),
  ru: () => import("../locales/ru.po"),
};

/** Whether a string names one of the interface languages. */
export function isLocale(value: string): value is Locale {
  return (LOCALES as readonly string[]).includes(value);
}

/**
 * The language to start with: the saved choice, else the first of the
 * browser's languages we have, else English.
 */
export function initialLocale(): Locale {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved !== null && isLocale(saved)) {
    return saved;
  }
  for (const tag of navigator.languages) {
    const base = tag.split("-")[0]?.toLowerCase() ?? "";
    if (isLocale(base)) {
      return base;
    }
  }
  return "en";
}

/** Loads a language's catalog, switches the interface to it and sets `<html lang>`. */
export async function activateLocale(locale: Locale): Promise<void> {
  const { messages } = await catalogs[locale]();
  i18n.loadAndActivate({ locale, messages });
  document.documentElement.lang = locale;
}

/** Switches to the language the user picked and keeps it for the next visits. */
export async function chooseLocale(locale: Locale): Promise<void> {
  await activateLocale(locale);
  localStorage.setItem(STORAGE_KEY, locale);
}
