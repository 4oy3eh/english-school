import { useLingui } from "@lingui/react/macro";
import { type ReactNode, useId } from "react";
import { cn } from "cn";
import { assetUrl } from "./assets.ts";
import type { Layout } from "./layout.ts";
import { ZoomImage } from "./ZoomImage.tsx";

/**
 * The picture a part is built around: as wide as its column, at most the
 * screen's height under the bar, in its own shape (a small picture is
 * enlarged), held in view while the questions scroll. In a narrow frame (a
 * phone) a part's picture (`pinned`) is fixed at the top, at most 45 % of
 * the screen high, the questions scrolling under it; a writing task's is
 * at full width above the task, which needs the room for the keyboard. A
 * tap opens it full screen.
 */
function StagePicture({
  examId,
  picture,
  pinned,
}: {
  examId: number;
  picture: string;
  pinned: boolean;
}) {
  return (
    <div
      className={cn(
        "@3xl:sticky @3xl:top-24 @3xl:z-10 @3xl:self-start",
        pinned && "sticky top-0 z-10 bg-background py-2 @3xl:py-0",
      )}
    >
      <ZoomImage
        src={assetUrl(examId, picture)}
        className={cn(
          "block h-auto w-full rounded-md object-contain @3xl:max-h-stage",
          pinned ? "max-h-stage-phone" : "max-h-stage",
        )}
        buttonClassName="w-full"
      />
    </div>
  );
}

/**
 * The options the questions share, beside them and held in view (scrolling
 * inside when taller than the screen); in a narrow frame (a phone) a bar
 * fixed at the screen's foot, so the options stay in view while the
 * student answers. A bar of words takes at most a third of the screen and
 * scrolls inside; a bar of `pictures` never scrolls: a hidden picture
 * would give no sign that there are more, so all of them show at once,
 * small (owner, 2026-12-25).
 */
function PoolPanel({ pictures, children }: { pictures: boolean; children: ReactNode }) {
  const { t } = useLingui();
  const headingId = useId();
  return (
    <section
      aria-labelledby={headingId}
      className={cn(
        "sticky bottom-0 z-10 -mx-1 flex flex-col gap-2 border-t bg-background px-1 py-2 @3xl:top-24 @3xl:bottom-auto @3xl:mx-0 @3xl:max-h-stage @3xl:self-start @3xl:overflow-y-auto @3xl:rounded-md @3xl:border @3xl:p-3",
        !pictures && "max-h-pool-bar overflow-y-auto",
      )}
    >
      <span id={headingId} className="text-sm font-medium text-muted-foreground">
        {t`Choose from`}
      </span>
      {children}
    </section>
  );
}

/**
 * The picture that only illustrates a part (Movers Listening Part 2, a
 * form): once at the top, at the part's full width, at most the screen's
 * height under the bar. A tap opens it full screen.
 */
function BannerPicture({ examId, picture }: { examId: number; picture: string }) {
  return (
    <ZoomImage
      src={assetUrl(examId, picture)}
      className="block h-auto max-h-stage w-full rounded-md object-contain"
      buttonClassName="w-full"
    />
  );
}

/**
 * The pictures of a story to write (A2 Key Writing Part 7): equal, side by
 * side and centred in a wide frame (at most three in a row), one under
 * another at full width on a phone. A tap opens one full screen.
 */
function StoryPictures({ examId, pictures }: { examId: number; pictures: string[] }) {
  return (
    <ul
      className={cn(
        "grid grid-cols-1 items-start justify-items-center gap-4",
        pictures.length === 2 ? "@xl:grid-cols-2" : "@xl:grid-cols-3",
      )}
    >
      {pictures.map((picture) => (
        <li key={picture} className="w-full">
          <ZoomImage
            src={assetUrl(examId, picture)}
            className="block h-auto max-h-stage w-full rounded-md object-contain"
            buttonClassName="w-full"
          />
        </li>
      ))}
    </ul>
  );
}

/**
 * The stimulus and questions of a section (`children`) laid out as
 * `layout` says; `pool` is the shared options a `pool` layout shows beside
 * them, `poolPictures` whether they are pictures. The breakpoints follow
 * the frame's width (a container query), so the teacher's narrower preview
 * lays out as a phone does.
 */
export function SectionBody({
  examId,
  layout,
  pool,
  poolPictures,
  children,
}: {
  examId: number;
  layout: Layout;
  pool: ReactNode;
  poolPictures: boolean;
  children: ReactNode;
}) {
  const column = <div className="flex min-w-0 flex-col gap-4">{children}</div>;
  switch (layout.kind) {
    case "flow":
      return <div className="flex max-w-3xl min-w-0 flex-col gap-4">{children}</div>;
    case "stage":
    case "writing":
      return (
        <div className="grid gap-4 @3xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] @3xl:items-start">
          <StagePicture examId={examId} picture={layout.picture} pinned={layout.kind === "stage"} />
          {column}
        </div>
      );
    case "pool":
      return (
        <div className="grid gap-4 @3xl:grid-cols-[minmax(0,1fr)_23rem]">
          {column}
          <PoolPanel pictures={poolPictures}>{pool}</PoolPanel>
        </div>
      );
    case "banner":
      return (
        <div className="flex min-w-0 flex-col gap-4">
          <BannerPicture examId={examId} picture={layout.picture} />
          <div className="flex max-w-3xl min-w-0 flex-col gap-4">{children}</div>
        </div>
      );
    case "story":
      return (
        <div className="flex min-w-0 flex-col gap-4">
          <StoryPictures examId={examId} pictures={layout.pictures} />
          <div className="flex max-w-3xl min-w-0 flex-col gap-4">{children}</div>
        </div>
      );
  }
}
