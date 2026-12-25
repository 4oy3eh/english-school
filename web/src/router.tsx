import type { QueryClient } from "@tanstack/react-query";
import {
  createRootRouteWithContext,
  createRoute,
  createRouter,
  notFound,
  redirect,
} from "@tanstack/react-router";
import { Loading } from "@/components/states/Loading";
import { validateBankSearch } from "./bank/bankSearch.ts";
import { RouteFailure } from "@/components/states/Problem";
import { AiSettingsPage } from "./pages/AiSettingsPage.tsx";
import { ContentSettingsPage } from "./pages/ContentSettingsPage.tsx";
import { ExamEditPage } from "./pages/ExamEditPage.tsx";
import { ExamPreviewPage } from "./pages/ExamPreviewPage.tsx";
import { ExamsPage } from "./pages/ExamsPage.tsx";
import { ExplanationsPage } from "./pages/ExplanationsPage.tsx";
import { LessonPage } from "./pages/LessonPage.tsx";
import { LessonsPage } from "./pages/LessonsPage.tsx";
import { LoginPage } from "./pages/LoginPage.tsx";
import { MyTestsPage } from "./pages/MyTestsPage.tsx";
import { isLinkSeason } from "./assignments/testLink.ts";
import { PickNamePage } from "./pages/PickNamePage.tsx";
import { ReportPage } from "./pages/ReportPage.tsx";
import { StudentsPage } from "./pages/StudentsPage.tsx";
import { StudyPage } from "./pages/StudyPage.tsx";
import { TeacherCardsPage } from "./pages/TeacherCardsPage.tsx";
import { EditTestPage, NewTestPage } from "./pages/TestFormPage.tsx";
import { StudentWorkPage, TestResultsPage } from "./pages/TestResultsPage.tsx";
import { TestRunPage } from "./pages/TestRunPage.tsx";
import { TestsPage } from "./pages/TestsPage.tsx";
import { AppShell } from "./shell/AppShell.tsx";
import { homeOf, requireMe } from "./shell/auth.ts";
import { BareLayout, FocusLayout, NotFound, PrintLayout, Root } from "./shell/frames.tsx";

/** What every route's `beforeLoad` gets: the client that caches the user. */
interface RouterContext {
  queryClient: QueryClient;
}

const rootRoute = createRootRouteWithContext<RouterContext>()({
  component: Root,
  notFoundComponent: NotFound,
});

/** Pages for anyone, without the sections: the login page. */
const bareRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "bare",
  component: BareLayout,
});

const loginRoute = createRoute({
  getParentRoute: () => bareRoute,
  path: "/login",
  component: LoginPage,
});

/**
 * A test's list of names by its link (`/winter-2026/a2-0900-green-apple`),
 * where a student takes theirs (step 5.1i). Static paths (`/teacher/…`,
 * `/lessons/…`) rank above it; any other first part than a season is
 * "Page not found".
 */
const pickRoute = createRoute({
  getParentRoute: () => bareRoute,
  path: "/$season/$name",
  beforeLoad: ({ params }) => {
    if (!isLinkSeason(params.season)) {
      throw notFound();
    }
  },
  component: PickNamePage,
});

/** Pages of a logged-in user, inside the shell; without a session, the login page. */
const appRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "app",
  beforeLoad: async ({ context }) => ({ me: await requireMe(context.queryClient) }),
  component: AppShell,
});

/** `/` is the first section of the user's role. */
const homeRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/",
  beforeLoad: ({ context }) => {
    throw redirect({ to: homeOf(context.me.role) });
  },
});

/** Teachers only (`/teacher/…`); anyone else goes to their own first section. */
const teacherRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/teacher",
  beforeLoad: ({ context }) => {
    if (context.me.role !== "teacher") {
      throw redirect({ to: homeOf(context.me.role) });
    }
  },
});

/** Students only; anyone else goes to their own first section. */
const studentRoute = createRoute({
  getParentRoute: () => appRoute,
  id: "student",
  beforeLoad: ({ context }) => {
    if (context.me.role !== "student") {
      throw redirect({ to: homeOf(context.me.role) });
    }
  },
});

/** `/teacher` alone is the teacher's first section. */
const teacherIndexRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/",
  beforeLoad: () => {
    throw redirect({ to: "/teacher/exams" });
  },
});

const examsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/exams",
  validateSearch: validateBankSearch,
  component: ExamsPage,
});

const examPreviewRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/exams/$examId",
  component: ExamPreviewPage,
});

const examEditRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/exams/$examId/edit",
  component: ExamEditPage,
});

const teacherTestsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/tests",
  component: TestsPage,
});

const newTestRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/tests/new",
  component: NewTestPage,
});

const editTestRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/tests/$testId",
  component: EditTestPage,
});

const testResultsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/tests/$testId/results",
  component: TestResultsPage,
});

const studentWorkRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/tests/$testId/results/$studentId",
  component: StudentWorkPage,
});

const teacherCardsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/cards",
  component: TeacherCardsPage,
});

const teacherStudentsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/students",
  component: StudentsPage,
});

const explanationsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/explanations",
  component: ExplanationsPage,
});

/** "Settings" leads to its first page, "AI". */
const settingsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/settings",
  beforeLoad: () => {
    throw redirect({ to: "/teacher/settings/ai" });
  },
});

const aiSettingsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/settings/ai",
  component: AiSettingsPage,
});

const contentSettingsRoute = createRoute({
  getParentRoute: () => teacherRoute,
  path: "/settings/content",
  component: ContentSettingsPage,
});

const studyRoute = createRoute({
  getParentRoute: () => studentRoute,
  path: "/cards",
  component: StudyPage,
});

const myTestsRoute = createRoute({
  getParentRoute: () => studentRoute,
  path: "/tests",
  component: MyTestsPage,
});

const lessonsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/lessons",
  component: LessonsPage,
});

/** A live lesson: logged-in users, the whole screen, no sections. */
const focusRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "focus",
  beforeLoad: async ({ context }) => ({ me: await requireMe(context.queryClient) }),
  component: FocusLayout,
});

const lessonRoute = createRoute({
  getParentRoute: () => focusRoute,
  path: "/lessons/$lessonId",
  component: LessonPage,
});

/**
 * A student's running test: the whole screen, no sections, the runner's
 * own bar on top; students only, anyone else goes to their own first
 * section.
 */
const testRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "test",
  beforeLoad: async ({ context }) => {
    const me = await requireMe(context.queryClient);
    if (me.role !== "student") {
      throw redirect({ to: homeOf(me.role) });
    }
    return { me };
  },
});

const testRunRoute = createRoute({
  getParentRoute: () => testRoute,
  path: "/tests/$attemptId",
  component: TestRunPage,
});

/**
 * A page to print: teachers only, no sections, the page alone on paper
 * (`/teacher/…`, so it reads as the teacher's).
 */
const printRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "print",
  beforeLoad: async ({ context }) => {
    const me = await requireMe(context.queryClient);
    if (me.role !== "teacher") {
      throw redirect({ to: homeOf(me.role) });
    }
    return { me };
  },
  component: PrintLayout,
});

const reportRoute = createRoute({
  getParentRoute: () => printRoute,
  path: "/teacher/tests/$testId/results/$studentId/report",
  component: ReportPage,
});

/** The app's routes, defined in code (no file-based routing plugin). */
export function createAppRouter(queryClient: QueryClient) {
  return createRouter({
    routeTree: rootRoute.addChildren([
      bareRoute.addChildren([loginRoute, pickRoute]),
      appRoute.addChildren([
        homeRoute,
        teacherRoute.addChildren([
          teacherIndexRoute,
          examsRoute,
          examPreviewRoute,
          examEditRoute,
          teacherTestsRoute,
          newTestRoute,
          editTestRoute,
          testResultsRoute,
          studentWorkRoute,
          teacherCardsRoute,
          teacherStudentsRoute,
          explanationsRoute,
          settingsRoute,
          aiSettingsRoute,
          contentSettingsRoute,
        ]),
        studentRoute.addChildren([studyRoute, myTestsRoute]),
        lessonsRoute,
      ]),
      focusRoute.addChildren([lessonRoute]),
      testRoute.addChildren([testRunRoute]),
      printRoute.addChildren([reportRoute]),
    ]),
    context: { queryClient },
    defaultPendingComponent: Loading,
    defaultErrorComponent: RouteFailure,
  });
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
}
