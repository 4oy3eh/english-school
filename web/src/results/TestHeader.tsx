import { Trans, useLingui } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { ChevronRight } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "cn";
import { buttonVariants } from "@/components/ui/button";

/** The classes of a link of the breadcrumb. */
const LINK = "text-primary underline-offset-4 hover:underline";

/**
 * Links here are never "active" for a page under theirs: the router would
 * otherwise mark them `aria-current="page"` there too.
 */
const EXACT = { exact: true };

/** A step of the breadcrumb before the current page. */
interface Crumb {
  /** Its words. */
  label: ReactNode;
  /** The test it leads to; none: the list of tests. */
  testId?: number;
  /** Whether it leads to the test's results rather than its form. */
  results?: boolean;
}

/** Where a test's page sits: the tests, the test, then the current page. */
export function TestBreadcrumb({ trail, current }: { trail: Crumb[]; current: ReactNode }) {
  const { t } = useLingui();
  return (
    <nav aria-label={t`Breadcrumb`}>
      <ol className="flex flex-wrap items-center gap-1 text-muted-foreground">
        <li>
          <Link to="/teacher/tests" activeOptions={EXACT} className={LINK}>
            <Trans>Tests</Trans>
          </Link>
        </li>
        {trail.map((crumb, index) => (
          <CrumbItem key={index} crumb={crumb} />
        ))}
        <li aria-hidden>
          <ChevronRight className="size-4" />
        </li>
        <li aria-current="page" className="text-foreground">
          {current}
        </li>
      </ol>
    </nav>
  );
}

/** One step of the trail, after its arrow. */
function CrumbItem({ crumb }: { crumb: Crumb }) {
  const params = { testId: String(crumb.testId) };
  return (
    <>
      <li aria-hidden>
        <ChevronRight className="size-4" />
      </li>
      <li>
        {crumb.results ? (
          <Link
            to="/teacher/tests/$testId/results"
            params={params}
            activeOptions={EXACT}
            className={LINK}
          >
            {crumb.label}
          </Link>
        ) : (
          <Link to="/teacher/tests/$testId" params={params} activeOptions={EXACT} className={LINK}>
            {crumb.label}
          </Link>
        )}
      </li>
    </>
  );
}

/** The pages of one test: its form and its results. */
export function TestTabs({ testId, current }: { testId: number; current: "test" | "results" }) {
  const { t } = useLingui();
  const params = { testId: String(testId) };
  const tab = (active: boolean) =>
    cn(
      buttonVariants({ variant: active ? "secondary" : "ghost" }),
      "aria-[current=page]:font-semibold",
    );
  return (
    <nav aria-label={t`Test pages`}>
      <ul className="flex gap-1 border-b pb-2">
        <li>
          <Link
            to="/teacher/tests/$testId"
            params={params}
            activeOptions={EXACT}
            aria-current={current === "test" ? "page" : undefined}
            className={tab(current === "test")}
          >
            <Trans>Test</Trans>
          </Link>
        </li>
        <li>
          <Link
            to="/teacher/tests/$testId/results"
            params={params}
            activeOptions={EXACT}
            aria-current={current === "results" ? "page" : undefined}
            className={tab(current === "results")}
          >
            <Trans>Results</Trans>
          </Link>
        </li>
      </ul>
    </nav>
  );
}

/**
 * The top of a saved test's pages: the breadcrumb (Tests › the test), the
 * title as the page's `h1`, and the tabs "Test" and "Results".
 */
export function TestHeader({
  testId,
  title,
  current,
}: {
  testId: number;
  title: string;
  current: "test" | "results";
}) {
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-2">
        <TestBreadcrumb trail={[]} current={title} />
        <h1 className="text-2xl font-semibold">{title}</h1>
      </div>
      <TestTabs testId={testId} current={current} />
    </div>
  );
}
