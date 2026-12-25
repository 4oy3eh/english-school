import { useLingui } from "@lingui/react/macro";
import { Maximize2 } from "lucide-react";
import { cn } from "cn";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";

/**
 * The window of an enlarged picture: the whole screen, the picture as
 * large as it fits in its own shape, and a tap anywhere (or Escape) closes
 * it; focus goes back to what opened it.
 */
function PictureWindow({ src, alt }: { src: string; alt: string }) {
  const { t } = useLingui();
  return (
    <DialogContent
      showCloseButton={false}
      className="top-0 left-0 flex h-dvh w-full max-w-none translate-x-0 translate-y-0 rounded-none bg-background p-2 sm:max-w-none"
    >
      <DialogTitle className="sr-only">{t`The picture, enlarged`}</DialogTitle>
      <DialogClose
        aria-label={t`Close the picture`}
        className="flex size-full min-h-0 cursor-zoom-out items-center justify-center rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        <img src={src} alt={alt} className="block h-auto max-h-full w-auto max-w-full" />
      </DialogClose>
    </DialogContent>
  );
}

/**
 * An exam picture a tap enlarges to the whole screen. Only a tap or a
 * click opens it, so a finger scrolling over it scrolls the page.
 * `className` goes on the picture, `buttonClassName` on the button around
 * it. `alt` stays the picture's text in both places.
 */
export function ZoomImage({
  src,
  alt = "",
  className,
  buttonClassName,
}: {
  src: string;
  alt?: string;
  className?: string;
  buttonClassName?: string;
}) {
  const { t } = useLingui();
  return (
    <Dialog>
      <DialogTrigger
        aria-label={alt ? t`Enlarge the picture: ${alt}` : t`Enlarge the picture`}
        className={cn(
          "w-fit max-w-full cursor-zoom-in self-start rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
          buttonClassName,
        )}
      >
        <img src={src} alt={alt} className={className} />
      </DialogTrigger>
      <PictureWindow src={src} alt={alt} />
    </Dialog>
  );
}

/**
 * A small button beside a picture that is itself part of an answer (a
 * picture option of a single choice: a tap there picks it), which opens
 * the same window.
 */
export function ZoomButton({ src, alt = "" }: { src: string; alt?: string }) {
  const { t } = useLingui();
  return (
    <Dialog>
      <DialogTrigger
        aria-label={alt ? t`Enlarge the picture: ${alt}` : t`Enlarge the picture`}
        className="inline-flex size-11 shrink-0 items-center justify-center rounded-md border bg-background outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        <Maximize2 aria-hidden className="size-5" />
      </DialogTrigger>
      <PictureWindow src={src} alt={alt} />
    </Dialog>
  );
}
