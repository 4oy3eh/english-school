import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty";

/** What a list shows when it has nothing yet: an icon, a short title, what to do next. */
export function EmptyState({
  icon: Icon,
  title,
  next,
}: {
  icon: LucideIcon;
  title: ReactNode;
  next: ReactNode;
}) {
  return (
    <Empty className="border">
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <Icon aria-hidden />
        </EmptyMedia>
        <EmptyTitle>{title}</EmptyTitle>
        <EmptyDescription>{next}</EmptyDescription>
      </EmptyHeader>
    </Empty>
  );
}
