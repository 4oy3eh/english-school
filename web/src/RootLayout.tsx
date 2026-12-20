import { Outlet } from "@tanstack/react-router";
import { useRoleTheme } from "./theme/theme.ts";

/** What every page sits in: the app's title and the theme for the user's role. */
export function RootLayout() {
  useRoleTheme();
  return (
    <main>
      <h1>English School</h1>
      <Outlet />
    </main>
  );
}
