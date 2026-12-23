import { Trans, useLingui } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { buttonVariants } from "@/components/ui/button";

/** The classes of a tab; the open one stands out. */
function tab(active: boolean): string {
  return cn(
    buttonVariants({ variant: active ? "secondary" : "ghost" }),
    "aria-[current=page]:font-semibold",
  );
}

/** The pages of the "Settings" section, as tabs under its title. */
export function SettingsTabs({ current }: { current: "ai" | "content" }) {
  const { t } = useLingui();
  return (
    <nav aria-label={t`Settings pages`}>
      <ul className="flex gap-1 border-b pb-2">
        <li>
          <Link
            to="/teacher/settings/ai"
            aria-current={current === "ai" ? "page" : undefined}
            className={tab(current === "ai")}
          >
            <Trans>AI</Trans>
          </Link>
        </li>
        <li>
          <Link
            to="/teacher/settings/content"
            aria-current={current === "content" ? "page" : undefined}
            className={tab(current === "content")}
          >
            <Trans context="the Settings page of the content folder">Content</Trans>
          </Link>
        </li>
      </ul>
    </nav>
  );
}
