import { Trans, useLingui } from "@lingui/react/macro";
import { Check, Eraser, Trash2, Undo2 } from "lucide-react";
import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { PictureStage } from "./PictureStage.tsx";
import { ERASER, INK, type Picture, type Stroke } from "./strokes.ts";
import { type Size, usePen } from "./usePen.ts";
import { useFit, useNaturalSize } from "./usePictureBox.ts";

/**
 * The theme of the window and its question: only students draw, and the
 * teacher's preview shows the student's view. The windows open in a
 * portal, outside the preview's student frame, so they carry it themselves.
 */
const STUDENT_THEME = "student";

/**
 * The full-screen window where a student draws or colours a picture, so a
 * finger on the picture never scrolls the page (the old version's lesson):
 * the tools, the picture as large as the screen allows, "Close" and
 * "Done". Closing with changes asks first. With a `palette` it colours
 * (a brush per colour and an eraser), without one it draws with a pen.
 */
export function DrawDialog({
  title,
  src,
  initial,
  palette,
  onDone,
  onCancel,
}: {
  title: string;
  src: string;
  initial: Picture | undefined;
  palette?: string[];
  onDone: (picture: Picture) => void;
  onCancel: () => void;
}) {
  const drawing = useDrawing(src, initial, palette);
  const { size, strokes, pen } = drawing;
  const close = () => (drawing.changed ? drawing.setAsking(true) : onCancel());
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : close())}>
      <DialogContent
        data-theme={STUDENT_THEME}
        showCloseButton={false}
        className="top-0 left-0 flex h-dvh w-full max-w-none translate-x-0 translate-y-0 flex-col gap-3 rounded-none p-3 text-base sm:max-w-none"
      >
        <DialogTitle className="text-base leading-normal font-normal whitespace-pre-wrap">
          {title}
        </DialogTitle>
        <Tools
          palette={palette}
          colour={drawing.colour}
          onColour={drawing.setColour}
          canUndo={strokes.length > 0}
          onUndo={() => drawing.change((before) => before.slice(0, -1))}
          onClear={() => drawing.change(() => [])}
        />
        <DrawingArea src={src} size={size} failed={drawing.failed} strokes={strokes} pen={pen} />
        <output className="min-h-6 text-muted-foreground">{pen.note}</output>
        <div className="flex justify-end gap-2">
          <Button variant="outline" onClick={close}>
            <Trans>Close</Trans>
          </Button>
          <Button
            disabled={!size}
            onClick={() => size && onDone({ w: size.w, h: size.h, strokes })}
          >
            <Trans>Done</Trans>
          </Button>
        </div>
      </DialogContent>
      <DiscardQuestion
        open={drawing.asking}
        onKeep={() => drawing.setAsking(false)}
        onDiscard={onCancel}
      />
    </Dialog>
  );
}

/**
 * The state of the drawing window: the strokes, whether they changed, the
 * colour in hand, the picture's size (the answer's own when something is
 * drawn, so old strokes keep their place) and the pen.
 */
function useDrawing(src: string, initial: Picture | undefined, palette: string[] | undefined) {
  const natural = useNaturalSize(src);
  const [strokes, setStrokes] = useState<Stroke[]>(initial?.strokes ?? []);
  const [changed, setChanged] = useState(false);
  const [asking, setAsking] = useState(false);
  const [colour, setColour] = useState(palette?.[0] ?? INK);
  const failed = natural === "failed";
  const size: Size | undefined = initial?.strokes.length ? initial : failed ? undefined : natural;
  const draw = (update: (before: Stroke[]) => Stroke[]) => {
    setChanged(true);
    setStrokes(update);
  };
  const pen = usePen(size, colour, strokes, draw);
  const change = (update: (before: Stroke[]) => Stroke[]) => {
    pen.clearNote();
    draw(update);
  };
  return { size, failed, strokes, changed, asking, setAsking, colour, setColour, pen, change };
}

/** The picture as large as the window allows, taking the pen. */
function DrawingArea({
  src,
  size,
  failed,
  strokes,
  pen,
}: {
  src: string;
  size: Size | undefined;
  failed: boolean;
  strokes: Stroke[];
  pen: ReturnType<typeof usePen>;
}) {
  const [observe, box] = useFit(size && size.w / size.h);
  return (
    <div ref={observe} className="flex min-h-0 flex-1 items-center justify-center">
      {failed ? (
        <p>
          <Trans>The picture did not load. Close this window and try again.</Trans>
        </p>
      ) : null}
      {size && box ? (
        <div
          className="cursor-crosshair touch-none rounded-md ring-1 ring-border"
          {...pen.handlers}
        >
          <PictureStage
            src={src}
            picture={{ ...size, strokes }}
            imageClassName="size-full"
            style={{ width: box.width, height: box.height }}
          />
        </div>
      ) : null}
    </div>
  );
}

/** The colours with the eraser (colouring only), then "Undo" and "Clear". */
function Tools({
  palette,
  colour,
  onColour,
  canUndo,
  onUndo,
  onClear,
}: {
  palette: string[] | undefined;
  colour: string;
  onColour: (colour: string) => void;
  canUndo: boolean;
  onUndo: () => void;
  onClear: () => void;
}) {
  return (
    <div className="flex flex-wrap gap-2">
      {palette ? <Brushes palette={palette} colour={colour} onColour={onColour} /> : null}
      <Button variant="outline" disabled={!canUndo} onClick={onUndo}>
        <Undo2 aria-hidden />
        <Trans>Undo</Trans>
      </Button>
      <Button variant="outline" disabled={!canUndo} onClick={onClear}>
        <Trash2 aria-hidden />
        <Trans>Clear</Trans>
      </Button>
    </div>
  );
}

/**
 * A button per colour of the palette and the eraser; the chosen one is
 * pressed, framed and ticked, never shown by colour alone. A colour given
 * as `#` hex is called by its place in the palette.
 */
function Brushes({
  palette,
  colour,
  onColour,
}: {
  palette: string[];
  colour: string;
  onColour: (colour: string) => void;
}) {
  const { t } = useLingui();
  const nameOf = (colour: string, place: number) =>
    colour.startsWith("#") ? t`Colour ${place}` : colour;
  const brush = (value: string) => ({
    variant: "outline" as const,
    className: "aria-pressed:border-primary aria-pressed:ring-3 aria-pressed:ring-primary/40",
    "aria-pressed": value === colour,
    onClick: () => onColour(value),
  });
  const tick = (value: string) =>
    value === colour ? <Check aria-hidden className="text-primary" /> : null;
  return (
    <>
      {palette.map((each, index) => (
        <Button key={each} {...brush(each)}>
          {tick(each)}
          <span
            aria-hidden
            className="size-4 rounded-full ring-1 ring-border"
            style={{ background: each }}
          />
          {nameOf(each, index + 1)}
        </Button>
      ))}
      <Button {...brush(ERASER)}>
        {tick(ERASER) ?? <Eraser aria-hidden />}
        <Trans>Eraser</Trans>
      </Button>
    </>
  );
}

/** "Close without your changes?" before a window with changes closes. */
function DiscardQuestion({
  open,
  onKeep,
  onDiscard,
}: {
  open: boolean;
  onKeep: () => void;
  onDiscard: () => void;
}) {
  return (
    <AlertDialog open={open} onOpenChange={(next) => (next ? undefined : onKeep())}>
      <AlertDialogContent data-theme={STUDENT_THEME}>
        <AlertDialogHeader>
          <AlertDialogTitle>
            <Trans>Close without your changes?</Trans>
          </AlertDialogTitle>
          <AlertDialogDescription>
            <Trans>What you drew since you opened the picture is lost.</Trans>
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>
            <Trans>Keep drawing</Trans>
          </AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={onDiscard}>
            <Trans>Close without them</Trans>
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
