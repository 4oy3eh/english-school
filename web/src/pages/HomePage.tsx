import { useQueryClient } from "@tanstack/react-query";
import { Link, Navigate, useNavigate } from "@tanstack/react-router";
import { getMeQueryKey, useLogout, useMe } from "../api/generated/api.ts";

/**
 * The logged-in user, links to their pages and a logout button;
 * without a session, the login page.
 */
export function HomePage() {
  const me = useMe();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const logout = useLogout({
    mutation: {
      onSuccess: async () => {
        queryClient.removeQueries({ queryKey: getMeQueryKey() });
        await navigate({ to: "/login" });
      },
    },
  });

  if (me.isPending) {
    return <p>Loading…</p>;
  }
  if (me.isError) {
    return <p role="alert">The server cannot be reached. Reload the page.</p>;
  }
  if (me.data.status !== 200) {
    // Not only 401: the client also resolves with a status the document does
    // not list (500), so the check is at run time, not by the type.
    return me.data.status === 401 ? (
      <Navigate to="/login" />
    ) : (
      <p role="alert">The server failed. Reload the page.</p>
    );
  }

  const { username, role } = me.data.data;
  return (
    <section>
      <p>
        Logged in as {username} ({role}).
      </p>
      <p>
        {role === "teacher" ? (
          <>
            <Link to="/teacher/cards">Make flashcards</Link> ·{" "}
            <Link to="/teacher/exams">Exams</Link>
          </>
        ) : (
          <Link to="/cards">Study flashcards</Link>
        )}{" "}
        · <Link to="/lessons">Lessons</Link>
      </p>
      <button type="button" onClick={() => logout.mutate()} disabled={logout.isPending}>
        Log out
      </button>
    </section>
  );
}
