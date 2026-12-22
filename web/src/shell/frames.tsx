import { Trans } from "@lingui/react/macro";
import { Link, Outlet } from "@tanstack/react-router";
import { ArrowLeft } from "lucide-react";
import type { ReactNode } from "react";
import { LanguagePicker } from "../i18n/LanguagePicker.tsx";
import { useRoleTheme } from "../theme/theme.ts";

/** The classes of a plain text link. */
const TEXT_LINK = "text-primary underline-offset-4 hover:underline";

/** Under every route: the theme for the user's role, then the route. */
export function Root() {
  useRoleTheme();
  return (
    <div className="min-h-svh bg-background text-foreground">
      <Outlet />
    </div>
  );
}

/** A frame with no sections: the app's name, the language and the page. */
function BareFrame({ children }: { children: ReactNode }) {
  return (
    <>
      <header className="border-b">
        <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-2 px-4 py-2">
          <Link to="/" className="font-semibold">
            <Trans>English School</Trans>
          </Link>
          <LanguagePicker />
        </div>
      </header>
      <main className="mx-auto max-w-5xl px-4 py-6">{children}</main>
    </>
  );
}

/** The frame of pages for anyone, logged in or not (the login page). */
export function BareLayout() {
  return (
    <BareFrame>
      <Outlet />
    </BareFrame>
  );
}

/** The page for an address that leads nowhere. */
export function NotFound() {
  return (
    <BareFrame>
      <div className="flex flex-col gap-4">
        <h1 className="text-2xl font-semibold">
          <Trans>Page not found</Trans>
        </h1>
        <p>
          <Trans>This address leads nowhere.</Trans>{" "}
          <Link to="/" className={TEXT_LINK}>
            <Trans>Go to the start page</Trans>
          </Link>
        </p>
      </div>
    </BareFrame>
  );
}

/**
 * The frame of a live lesson: no sections, so the room has the whole
 * screen (on a phone the bottom bar would take its space); a way back to
 * the lessons and the language.
 */
export function FocusLayout() {
  return (
    <>
      <header className="border-b">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-2 px-4 py-2">
          <Link to="/lessons" className={`inline-flex items-center gap-1 ${TEXT_LINK}`}>
            <ArrowLeft aria-hidden className="size-4" />
            <Trans>Leave the lesson</Trans>
          </Link>
          <LanguagePicker />
        </div>
      </header>
      <main className="mx-auto max-w-6xl px-4 py-6">
        <Outlet />
      </main>
    </>
  );
}

/**
 * The frame of a page to print: no header, the page in a column the width
 * of A4; on paper the page's margins come from `@page` (`index.css`).
 */
export function PrintLayout() {
  return (
    <main className="mx-auto max-w-3xl px-4 py-6 print:max-w-none print:p-0">
      <Outlet />
    </main>
  );
}
