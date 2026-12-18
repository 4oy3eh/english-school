import { Navigate } from "@tanstack/react-router";

/**
 * What to show for a response that is not a success: the login page without
 * a session (401), a notice for the wrong role (403), otherwise a failure.
 * The client also resolves with statuses the document does not list (500),
 * so callers pass the status as a plain number.
 */
export function ServerProblem({ status, forRole }: { status: number; forRole: string }) {
  if (status === 401) {
    return <Navigate to="/login" />;
  }
  if (status === 403) {
    return <p role="alert">This page is for {forRole}s.</p>;
  }
  return <p role="alert">The server failed. Reload the page.</p>;
}
