import type { QueryClient } from "@tanstack/react-query";
import { redirect } from "@tanstack/react-router";
import { type Me, type Role, getMeQueryOptions } from "../api/generated/api.ts";

/**
 * How long the logged-in user, once fetched, is trusted without asking the
 * server again on the next page. Logging in invalidates it and logging out
 * removes it, so this only saves requests while moving between pages.
 */
const ME_FRESH_MS = 30_000;

/** The first section of a role: where `/` leads, and a page of the other role. */
export function homeOf(role: Role): "/teacher/exams" | "/cards" {
  return role === "teacher" ? "/teacher/exams" : "/cards";
}

/**
 * The logged-in user, for a route's `beforeLoad`. Without a session it
 * throws a redirect to the login page; a status the document does not list
 * (500) throws an error, which the route's error component shows.
 */
export async function requireMe(queryClient: QueryClient): Promise<Me> {
  const response = await queryClient.fetchQuery({
    ...getMeQueryOptions(),
    staleTime: ME_FRESH_MS,
  });
  // Widened on purpose: the client also resolves with unlisted statuses.
  const status: number = response.status;
  if (response.status === 200) {
    return response.data;
  }
  if (status === 401) {
    throw redirect({ to: "/login" });
  }
  throw new Error(`GET /api/me answered ${status}`);
}
