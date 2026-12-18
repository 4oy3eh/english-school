import { createRootRoute, createRoute, createRouter, Outlet } from "@tanstack/react-router";
import { ExamPreviewPage } from "./pages/ExamPreviewPage.tsx";
import { ExamsPage } from "./pages/ExamsPage.tsx";
import { HomePage } from "./pages/HomePage.tsx";
import { LessonPage } from "./pages/LessonPage.tsx";
import { LessonsPage } from "./pages/LessonsPage.tsx";
import { LoginPage } from "./pages/LoginPage.tsx";
import { StudyPage } from "./pages/StudyPage.tsx";
import { TeacherCardsPage } from "./pages/TeacherCardsPage.tsx";

const rootRoute = createRootRoute({
  component: () => (
    <main>
      <h1>English School</h1>
      <Outlet />
    </main>
  ),
});

const homeRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  component: HomePage,
});

const loginRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/login",
  component: LoginPage,
});

const studyRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/cards",
  component: StudyPage,
});

const teacherCardsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/teacher/cards",
  component: TeacherCardsPage,
});

const examsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/teacher/exams",
  component: ExamsPage,
});

const examPreviewRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/teacher/exams/$examId",
  component: ExamPreviewPage,
});

const lessonsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/lessons",
  component: LessonsPage,
});

const lessonRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/lessons/$lessonId",
  component: LessonPage,
});

/** The app's routes, defined in code (no file-based routing plugin). */
export const router = createRouter({
  routeTree: rootRoute.addChildren([
    homeRoute,
    loginRoute,
    studyRoute,
    teacherCardsRoute,
    examsRoute,
    examPreviewRoute,
    lessonsRoute,
    lessonRoute,
  ]),
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
