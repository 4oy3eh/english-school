import { useLingui } from "@lingui/react/macro";
import { type ReactNode, useId } from "react";
import { assetUrl } from "./assets.ts";
import type { Layout } from "./layout.ts";
import { ZoomImage } from "./ZoomImage.tsx";

/**
 * The picture a part is built around: as wide as its column, at most 70 %
 * of the screen's height, in its own shape (a small picture is enlarged), held in view while the questions
 * scroll; in a narrow frame (a phone) fixed at the top, at most 45 % of
 * the screen high, the questions scrolling under it. A tap opens it full screen.
 */
function StagePicture({ examId, picture }: { examId: number; picture: string }) {
  return (
    <div className="sticky top-0 z-10 bg-background py-2 @3xl:top-24 @3xl:py-0">
      <ZoomImage
        src={assetUrl(examId, picture)}
        className="block h-auto max-h-stage-phone w-full rounded-md object-contain @3xl:max-h-stage"
        buttonClassName="w-full"
      />
    </div>
  );
}

/**
 * The options the questions share, beside them; in a narrow frame (a
 * phone) a bar fixed at the screen's foot, so the words stay in view while
 * the student answers.
 */
function PoolPanel({ children }: { children: ReactNode }) {
  const { t } = useLingui();
  const headingId = useId();
  return (
    <section
      aria-labelledby={headingId}
      className="sticky bottom-0 z-10 -mx-1 flex max-h-pool-bar flex-col gap-2 overflow-y-auto border-t bg-background px-1 py-2 @3xl:top-24 @3xl:bottom-auto @3xl:mx-0 @3xl:max-h-none @3xl:self-start @3xl:rounded-md @3xl:border @3xl:p-3"
    >
      <span id={headingId} className="text-sm font-medium text-muted-foreground">
        {t`Choose from`}
      </span>
      {children}
    </section>
  );
}

/**
 * The pictures of a writing task beside it, as large as the column allows;
 * in a narrow frame (a phone) small at the top. A tap opens one full screen.
 */
function AsidePictures({ examId, pictures }: { examId: number; pictures: string[] }) {
  return (
    <div className="flex flex-wrap gap-2 @3xl:sticky @3xl:top-24 @3xl:order-2 @3xl:flex-col @3xl:self-start">
      {pictures.map((picture) => (
        <ZoomImage
          key={picture}
          src={assetUrl(examId, picture)}
          className="block h-auto max-h-24 w-auto max-w-full rounded-md object-contain @3xl:max-h-stage @3xl:w-full"
          buttonClassName="@3xl:w-full"
        />
      ))}
    </div>
  );
}

/**
 * The stimulus and questions of a section (`children`) laid out as
 * `layout` says; `pool` is the shared options a `pool` layout shows beside
 * them. The breakpoints follow the frame's width (a container query), so
 * the teacher's narrower preview lays out as a phone does.
 */
export function SectionBody({
  examId,
  layout,
  pool,
  children,
}: {
  examId: number;
  layout: Layout;
  pool: ReactNode;
  children: ReactNode;
}) {
  const column = <div className="flex min-w-0 flex-col gap-4">{children}</div>;
  switch (layout.kind) {
    case "flow":
      return <div className="flex max-w-3xl min-w-0 flex-col gap-4">{children}</div>;
    case "stage":
      return (
        <div className="grid gap-4 @3xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] @3xl:items-start">
          <StagePicture examId={examId} picture={layout.picture} />
          {column}
        </div>
      );
    case "pool":
      return (
        <div className="grid gap-4 @3xl:grid-cols-[minmax(0,1fr)_18rem]">
          {column}
          <PoolPanel>{pool}</PoolPanel>
        </div>
      );
    case "aside":
      return (
        <div className="grid gap-4 @3xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
          <AsidePictures examId={examId} pictures={layout.pictures} />
          {column}
        </div>
      );
  }
}
