import { useLingui } from "@lingui/react";
import { Trans } from "@lingui/react/macro";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { chooseLocale, isLocale, LOCALES, type Locale } from "./i18n.ts";

/** Each language by its own name, so anyone can find theirs. */
const NAMES: Record<Locale, string> = {
  en: "English",
  uk: "Українська",
  ru: "Русский",
};

/** Lets the user switch the interface language; the choice is saved. */
export function LanguagePicker() {
  const { i18n } = useLingui();

  const choose = (value: string | null) => {
    if (value !== null && isLocale(value)) {
      chooseLocale(value).catch((error: unknown) => {
        console.error("Could not load the language", value, error);
      });
    }
  };

  return (
    <div className="flex items-center gap-2">
      {/* Hidden on a phone to keep the header on one line; still read out. */}
      <Label htmlFor="language-picker" className="max-sm:sr-only">
        <Trans>Language</Trans>
      </Label>
      <Select items={NAMES} value={i18n.locale} onValueChange={choose}>
        <SelectTrigger id="language-picker">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {LOCALES.map((locale) => (
            <SelectItem key={locale} value={locale} lang={locale}>
              {NAMES[locale]}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}
