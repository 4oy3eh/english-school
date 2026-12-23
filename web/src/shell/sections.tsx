import { Trans } from "@lingui/react/macro";
import {
  BookOpen,
  ClipboardList,
  Contact,
  GraduationCap,
  Layers,
  Lightbulb,
  type LucideIcon,
  Settings,
  Users,
} from "lucide-react";
import type { ReactNode } from "react";
import type { Role } from "../api/generated/api.ts";

/** One entry of the main navigation. */
export interface Section {
  /** The section's first page; its pages are the paths under it. */
  to:
    | "/teacher/exams"
    | "/teacher/tests"
    | "/teacher/cards"
    | "/teacher/students"
    | "/teacher/explanations"
    | "/teacher/settings"
    | "/cards"
    | "/tests"
    | "/lessons";
  /** The section's name, the same words as its page's `h1`. */
  label: ReactNode;
  /** Its icon, next to the name. */
  icon: LucideIcon;
  /**
   * On a phone it sits in the account menu, not in the bottom bar: the bar
   * holds three to five destinations
   * (<https://developer.android.com/develop/ui/compose/components/navigation-bar>).
   */
  inAccountMenuOnPhone?: true;
}

/**
 * The sections a role sees, in order; the first is the role's home. Only
 * sections that have a screen are listed (the full map is in
 * docs/DESIGN.md, "Navigation").
 */
export function sectionsOf(role: Role): Section[] {
  if (role === "teacher") {
    return [
      { to: "/teacher/exams", label: <Trans>Exams</Trans>, icon: GraduationCap },
      { to: "/teacher/tests", label: <Trans>Tests</Trans>, icon: ClipboardList },
      { to: "/lessons", label: <Trans>Lessons</Trans>, icon: Users },
      { to: "/teacher/cards", label: <Trans>Flashcards</Trans>, icon: Layers },
      { to: "/teacher/students", label: <Trans>Students</Trans>, icon: Contact },
      {
        to: "/teacher/explanations",
        label: <Trans>Explanations</Trans>,
        icon: Lightbulb,
        inAccountMenuOnPhone: true,
      },
      {
        to: "/teacher/settings",
        label: <Trans>Settings</Trans>,
        icon: Settings,
        inAccountMenuOnPhone: true,
      },
    ];
  }
  return [
    { to: "/cards", label: <Trans>Flashcards</Trans>, icon: Layers },
    { to: "/tests", label: <Trans>My tests</Trans>, icon: ClipboardList },
    { to: "/lessons", label: <Trans>Lessons</Trans>, icon: BookOpen },
  ];
}

/** Whether a path is the section's page or one under it. */
export function isInSection(pathname: string, section: Section): boolean {
  return pathname === section.to || pathname.startsWith(`${section.to}/`);
}
