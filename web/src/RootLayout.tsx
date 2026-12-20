import { Trans } from "@lingui/react/macro";
import { Outlet } from "@tanstack/react-router";
import { LanguagePicker } from "./i18n/LanguagePicker.tsx";
import { useRoleTheme } from "./theme/theme.ts";

/**
 * What every page sits in: the app's title, the language picker and the
 * theme for the user's role.
 */
export function RootLayout() {
  useRoleTheme();
  return (
    <main>
      <header className="flex flex-wrap items-center justify-between gap-4">
        <h1>
          <Trans>English School</Trans>
        </h1>
        <LanguagePicker />
      </header>
      <Outlet />
    </main>
  );
}
