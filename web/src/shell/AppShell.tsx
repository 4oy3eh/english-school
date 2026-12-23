import { Trans, useLingui } from "@lingui/react/macro";
import { Link, Outlet, useLocation, useRouteContext } from "@tanstack/react-router";
import { cn } from "cn";
import type { Me } from "../api/generated/api.ts";
import { LanguagePicker } from "../i18n/LanguagePicker.tsx";
import { NetworkButton } from "../network/NetworkButton.tsx";
import { AccountMenu } from "./AccountMenu.tsx";
import { type Section, isInSection, sectionsOf } from "./sections.tsx";

/** The app's name, a link to the user's home. */
function AppName() {
  return (
    <Link to="/" className="font-semibold">
      <Trans>English School</Trans>
    </Link>
  );
}

/**
 * The sections as a column on the left, from the `md` width up, with the
 * language and the account at its foot. It never collapses: three to six
 * sections fit, and phones get the bottom bar instead. A teacher's foot
 * starts with the classroom network switch. The column's colour
 * and border run the whole page down; its content stays on screen while the
 * page scrolls.
 */
function SideNav({ me, sections }: { me: Me; sections: Section[] }) {
  const { t } = useLingui();
  const { pathname } = useLocation();
  return (
    <aside className="hidden w-64 shrink-0 border-r bg-sidebar text-sidebar-foreground md:block">
      <div className="sticky top-0 flex h-svh flex-col gap-4 p-3">
        <div className="px-2 py-1">
          <AppName />
        </div>
        <nav aria-label={t`Main`} className="flex-1">
          <ul className="flex flex-col gap-1">
            {sections.map((section) => {
              const active = isInSection(pathname, section);
              return (
                <li key={section.to}>
                  <Link
                    to={section.to}
                    aria-current={active ? "page" : undefined}
                    className={cn(
                      "flex items-center gap-2 rounded-md px-2 py-2 hover:bg-sidebar-accent focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                      active && "bg-sidebar-accent font-medium text-sidebar-accent-foreground",
                    )}
                  >
                    <section.icon aria-hidden className="size-4 shrink-0" />
                    {section.label}
                  </Link>
                </li>
              );
            })}
          </ul>
        </nav>
        <div className="flex flex-col gap-2">
          {me.role === "teacher" ? <NetworkButton /> : null}
          <LanguagePicker />
          <AccountMenu me={me} />
        </div>
      </div>
    </aside>
  );
}

/**
 * The app's name, the classroom network (a teacher's), the language and the
 * account in one row, on a phone.
 */
function PhoneHeader({ me, sections }: { me: Me; sections: Section[] }) {
  return (
    <header className="flex items-center justify-between gap-2 border-b px-4 py-2 md:hidden">
      <AppName />
      <div className="flex min-w-0 items-center gap-2">
        {me.role === "teacher" ? <NetworkButton /> : null}
        <LanguagePicker />
        <AccountMenu
          me={me}
          sections={sections.filter((section) => section.inAccountMenuOnPhone)}
        />
      </div>
    </header>
  );
}

/**
 * The sections as tabs fixed to the bottom of a phone's screen, in thumb
 * reach; those that sit in the account menu on a phone are left out.
 */
function BottomNav({ sections }: { sections: Section[] }) {
  const { t } = useLingui();
  const { pathname } = useLocation();
  return (
    <nav
      aria-label={t`Main`}
      className="fixed inset-x-0 bottom-0 z-10 flex border-t bg-background md:hidden"
    >
      {sections
        .filter((section) => !section.inAccountMenuOnPhone)
        .map((section) => {
          const active = isInSection(pathname, section);
          return (
            <Link
              key={section.to}
              to={section.to}
              aria-current={active ? "page" : undefined}
              className={cn(
                "flex min-h-11 flex-1 flex-col items-center justify-center gap-1 py-2 text-xs",
                active ? "font-medium text-primary" : "text-muted-foreground",
              )}
            >
              <section.icon aria-hidden className="size-5" />
              {section.label}
            </Link>
          );
        })}
    </nav>
  );
}

/**
 * The frame of every page of a logged-in user: the sections of their role
 * (a sidebar on wide screens, a bottom bar on phones), the language, their
 * account, and the page.
 */
export function AppShell() {
  const { me } = useRouteContext({ from: "/app" });
  const sections = sectionsOf(me.role);
  return (
    <div className="flex min-h-svh">
      <SideNav me={me} sections={sections} />
      <div className="flex min-w-0 flex-1 flex-col">
        <PhoneHeader me={me} sections={sections} />
        {/* Room at the bottom on a phone, so the bar never covers the page's end. */}
        <main className="mx-auto w-full max-w-5xl flex-1 px-4 pt-6 pb-24 md:pb-6">
          <Outlet />
        </main>
        <BottomNav sections={sections} />
      </div>
    </div>
  );
}
