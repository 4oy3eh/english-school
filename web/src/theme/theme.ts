import { useEffect } from "react";
import { type Role, useMe } from "../api/generated/api.ts";

/** The two looks of the app, one token set (docs/DESIGN.md, src/index.css). */
type Theme = "teacher" | "student";

/** Where the last theme is kept, so the next visit starts with it. */
const STORAGE_KEY = "theme";

/**
 * The theme for a role: compact for teachers, large for students and for
 * anyone not logged in (the login page may be opened on a phone).
 */
function themeForRole(role: Role | undefined): Theme {
  return role === "teacher" ? "teacher" : "student";
}

/** Sets the theme on `<html>` and remembers it for the next visit. */
function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
  localStorage.setItem(STORAGE_KEY, theme);
}

/**
 * Sets `data-theme` on `<html>` before the first render: the theme of the
 * last visit, else `student` (the larger one is the safer guess for an
 * unknown visitor, and the login page is student-themed). Without it, a
 * student's phone would show the compact theme until the role arrives.
 */
export function applySavedTheme(): void {
  const saved = localStorage.getItem(STORAGE_KEY);
  document.documentElement.dataset.theme = saved === "teacher" ? "teacher" : "student";
}

/**
 * Sets `data-theme` on `<html>` from the logged-in user's role, once the
 * server has answered; until then the page keeps the theme it has.
 */
export function useRoleTheme(): void {
  const me = useMe();
  const settled = !me.isPending;
  const role = me.data?.status === 200 ? me.data.data.role : undefined;

  useEffect(() => {
    if (settled) {
      applyTheme(themeForRole(role));
    }
  }, [settled, role]);
}
