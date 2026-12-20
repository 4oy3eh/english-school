import { useEffect } from "react";
import { type Role, useMe } from "../api/generated/api.ts";

/** The two looks of the app, one token set (docs/DESIGN.md, src/index.css). */
type Theme = "teacher" | "student";

/**
 * The theme for a role: compact for teachers, large for students and for
 * anyone not logged in (the login page may be opened on a phone).
 */
function themeForRole(role: Role | undefined): Theme {
  return role === "teacher" ? "teacher" : "student";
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
      document.documentElement.dataset.theme = themeForRole(role);
    }
  }, [settled, role]);
}
