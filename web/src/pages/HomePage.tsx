import { Trans } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Link, Navigate, useNavigate } from "@tanstack/react-router";
import { BookOpen, GraduationCap, Layers, LogOut, Users } from "lucide-react";
import { cn } from "cn";
import { Button, buttonVariants } from "@/components/ui/button";
import { type Role, getMeQueryKey, useLogout, useMe } from "../api/generated/api.ts";
import { Loading, Problem, Unreachable } from "./ServerProblem.tsx";

/** The classes of a big link to one of the user's pages. */
const PAGE_LINK = cn(buttonVariants({ variant: "outline", size: "lg" }), "justify-start");

/** The teacher's pages, or the student's. */
function PageLinks({ isTeacher }: { isTeacher: boolean }) {
  return (
    <nav className="grid gap-2 sm:grid-cols-3">
      {isTeacher ? (
        <>
          <Link to="/teacher/cards" className={PAGE_LINK}>
            <Layers aria-hidden />
            <Trans>Make flashcards</Trans>
          </Link>
          <Link to="/teacher/exams" className={PAGE_LINK}>
            <GraduationCap aria-hidden />
            <Trans>Exams</Trans>
          </Link>
        </>
      ) : (
        <Link to="/cards" className={PAGE_LINK}>
          <Layers aria-hidden />
          <Trans>Study flashcards</Trans>
        </Link>
      )}
      <Link to="/lessons" className={PAGE_LINK}>
        {isTeacher ? <Users aria-hidden /> : <BookOpen aria-hidden />}
        <Trans>Lessons</Trans>
      </Link>
    </nav>
  );
}

/** Logs out and goes to the login page. */
function LogoutButton() {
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
  return (
    <Button
      type="button"
      variant="outline"
      onClick={() => logout.mutate()}
      disabled={logout.isPending}
    >
      <LogOut aria-hidden />
      <Trans>Log out</Trans>
    </Button>
  );
}

/** The page's heading: who is logged in and with which role. */
function Greeting({ username, role }: { username: string; role: Role }) {
  return (
    <div className="flex flex-col gap-1">
      <h1 className="text-2xl font-semibold">
        <Trans>Hello, {username}</Trans>
      </h1>
      <p className="text-muted-foreground">
        {role === "teacher" ? (
          <Trans>Logged in as a teacher.</Trans>
        ) : (
          <Trans>Logged in as a student.</Trans>
        )}
      </p>
    </div>
  );
}

/**
 * The logged-in user, links to their pages and a logout button;
 * without a session, the login page.
 */
export function HomePage() {
  const me = useMe();

  if (me.isPending) {
    return <Loading />;
  }
  if (me.isError) {
    return <Unreachable />;
  }
  if (me.data.status !== 200) {
    // Not only 401: the client also resolves with a status the document does
    // not list (500), so the check is at run time, not by the type.
    return me.data.status === 401 ? (
      <Navigate to="/login" />
    ) : (
      <Problem>
        <Trans>The server failed. Reload the page.</Trans>
      </Problem>
    );
  }

  const { username, role } = me.data.data;
  return (
    <div className="flex flex-col gap-6">
      <Greeting username={username} role={role} />
      <PageLinks isTeacher={role === "teacher"} />
      <div>
        <LogoutButton />
      </div>
    </div>
  );
}
