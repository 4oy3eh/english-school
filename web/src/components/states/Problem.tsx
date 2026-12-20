import { Trans } from "@lingui/react/macro";
import { Navigate } from "@tanstack/react-router";
import { CircleAlert } from "lucide-react";
import type { ReactNode } from "react";
import { Alert, AlertDescription } from "@/components/ui/alert";

/** Who a page is for, named in the notice for the wrong role. */
type Audience = "teacher" | "student" | "user" | "lesson";

/**
 * A failure notice: a red icon and border, the words in the text colour
 * (red text would be under the student theme's 7:1 for body text).
 * `role="alert"` comes from `Alert`.
 */
export function Problem({ children }: { children: ReactNode }) {
  return (
    <Alert className="border-destructive/40 text-destructive">
      <CircleAlert aria-hidden />
      <AlertDescription className="text-foreground">{children}</AlertDescription>
    </Alert>
  );
}

/** What a page shows when the request did not reach the server. */
export function Unreachable() {
  return (
    <Problem>
      <Trans>The server cannot be reached. Reload the page.</Trans>
    </Problem>
  );
}

/**
 * What a route shows when loading it threw: the request did not reach the
 * server (`fetch` rejects with a `TypeError`), or the server failed.
 */
export function RouteFailure({ error }: { error: unknown }) {
  if (error instanceof TypeError) {
    return <Unreachable />;
  }
  return (
    <Problem>
      <Trans>The server failed. Reload the page.</Trans>
    </Problem>
  );
}

/** The notice for a user whose role may not open the page. */
function WrongRole({ forAudience }: { forAudience: Audience }) {
  switch (forAudience) {
    case "teacher":
      return <Trans>This page is for teachers.</Trans>;
    case "student":
      return <Trans>This page is for students.</Trans>;
    case "user":
      return <Trans>This page is for users.</Trans>;
    case "lesson":
      return <Trans>This page is for members of this lesson.</Trans>;
  }
}

/**
 * What to show for a response that is not a success: the login page without
 * a session (401), a notice for the wrong role (403), otherwise a failure.
 * The client also resolves with statuses the document does not list (500),
 * so callers pass the status as a plain number.
 */
export function ServerProblem({ status, forRole }: { status: number; forRole: Audience }) {
  if (status === 401) {
    return <Navigate to="/login" />;
  }
  return (
    <Problem>
      {status === 403 ? (
        <WrongRole forAudience={forRole} />
      ) : (
        <Trans>The server failed. Reload the page.</Trans>
      )}
    </Problem>
  );
}
