import { Trans, useLingui } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { ChevronRight } from "lucide-react";
import { cn } from "cn";
import { Badge } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button";
import type { Exam } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "./levels.ts";

/** Where the exam sits: the exam bank, then this exam. */
function ExamBreadcrumb({ title }: { title: string }) {
  const { t } = useLingui();
  return (
    <nav aria-label={t`Breadcrumb`}>
      <ol className="flex flex-wrap items-center gap-1 text-muted-foreground">
        <li>
          <Link to="/teacher/exams" className="text-primary underline-offset-4 hover:underline">
            <Trans>Exams</Trans>
          </Link>
        </li>
        <li aria-hidden>
          <ChevronRight className="size-4" />
        </li>
        <li aria-current="page" className="text-foreground">
          {title}
        </li>
      </ol>
    </nav>
  );
}

/** The pages of one exam: what students see, and the editor. */
function ExamTabs({ examId, current }: { examId: number; current: "preview" | "edit" }) {
  const { t } = useLingui();
  const params = { examId: String(examId) };
  const tab = (active: boolean) =>
    cn(
      buttonVariants({ variant: active ? "secondary" : "ghost" }),
      "aria-[current=page]:font-semibold",
    );
  return (
    <nav aria-label={t`Exam pages`}>
      <ul className="flex gap-1 border-b pb-2">
        <li>
          <Link
            to="/teacher/exams/$examId"
            params={params}
            aria-current={current === "preview" ? "page" : undefined}
            className={tab(current === "preview")}
          >
            <Trans>Preview</Trans>
          </Link>
        </li>
        <li>
          <Link
            to="/teacher/exams/$examId/edit"
            params={params}
            aria-current={current === "edit" ? "page" : undefined}
            className={tab(current === "edit")}
          >
            <Trans>Edit</Trans>
          </Link>
        </li>
      </ul>
    </nav>
  );
}

/**
 * The top of an exam's pages: the breadcrumb, the title (the page's `h1`),
 * the level and year, and the tabs of its pages.
 */
export function ExamHeader({ exam, current }: { exam: Exam; current: "preview" | "edit" }) {
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-2">
        <ExamBreadcrumb title={exam.title} />
        <h1 className="text-2xl font-semibold">{exam.title}</h1>
        <div className="flex flex-wrap gap-2">
          <Badge variant="outline">{LEVEL_NAMES[exam.level]}</Badge>
          {exam.year == null ? null : <Badge variant="outline">{exam.year}</Badge>}
        </div>
      </div>
      <ExamTabs examId={exam.id} current={current} />
    </div>
  );
}
