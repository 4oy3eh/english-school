import { Trans } from "@lingui/react/macro";
import { Link, Outlet } from "@tanstack/react-router";
import { LanguagePicker } from "./i18n/LanguagePicker.tsx";
import { useRoleTheme } from "./theme/theme.ts";

/**
 * What every page sits in: the app's name (a link home), the language
 * picker and the theme for the user's role. Each page has its own `h1`.
 */
export function RootLayout() {
  useRoleTheme();
  return (
    <div className="min-h-svh bg-background text-foreground">
      <header className="border-b">
        <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-2 px-4 py-2">
          <Link to="/" className="font-semibold">
            <Trans>English School</Trans>
          </Link>
          <LanguagePicker />
        </div>
      </header>
      <main className="mx-auto max-w-5xl px-4 py-6">
        <Outlet />
      </main>
    </div>
  );
}
