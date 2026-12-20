import { Trans } from "@lingui/react/macro";
import { Pencil } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { IMAGE, assetUrl } from "../assets.ts";
import { DrawDialog } from "./DrawDialog.tsx";
import type { FieldProps } from "./parts.tsx";
import { PictureStage } from "./PictureStage.tsx";
import { answerOf, parsePicture } from "./strokes.ts";

/**
 * The answer of a colouring or a drawing on the page: a button with the
 * picture and what is drawn so far, which opens the drawing window; "Done"
 * there gives the answer. On a phone the page scrolls freely over it.
 */
export function PictureAnswer({
  examId,
  assetId,
  prompt,
  palette,
  value,
  onChange,
  disabled,
}: FieldProps & { examId: number; assetId: string; prompt: string; palette?: string[] }) {
  const [open, setOpen] = useState(false);
  const src = assetUrl(examId, assetId);
  const picture = parsePicture(value);
  const drawn = Boolean(picture?.strokes.length);
  return (
    <>
      <Button
        variant="ghost"
        disabled={disabled}
        onClick={() => setOpen(true)}
        className="h-auto w-fit max-w-full flex-col items-start gap-2 p-1"
      >
        <PictureStage src={src} picture={picture} imageClassName={IMAGE} />
        <span className="inline-flex min-h-11 items-center gap-2 font-medium text-primary">
          <Pencil aria-hidden className="size-4" />
          {palette ? <ColourLabel drawn={drawn} /> : <DrawLabel drawn={drawn} />}
        </span>
      </Button>
      {open ? (
        <DrawDialog
          title={prompt}
          src={src}
          initial={picture}
          palette={palette}
          onCancel={() => setOpen(false)}
          onDone={(done) => {
            setOpen(false);
            onChange(answerOf(done, palette !== undefined));
          }}
        />
      ) : null}
    </>
  );
}

/** The words of a colouring's button. */
function ColourLabel({ drawn }: { drawn: boolean }) {
  return drawn ? <Trans>Change your colouring</Trans> : <Trans>Colour the picture</Trans>;
}

/** The words of a drawing's button. */
function DrawLabel({ drawn }: { drawn: boolean }) {
  return drawn ? <Trans>Change your drawing</Trans> : <Trans>Draw on the picture</Trans>;
}
