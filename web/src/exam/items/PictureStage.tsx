import type { CSSProperties, ReactNode } from "react";
import { cn } from "cn";
import { ERASER, INK, type Picture, pathOf } from "./strokes.ts";

/** Width of a colouring brush, a share of the picture's width. */
const BRUSH = 0.045;

/** Width of a drawing pen, a share of the picture's width. */
const PEN = 0.006;

/** The look of a stroke: pen and eraser from the theme, a palette colour as given. */
function strokeLook(colour: string): { className?: string; style?: CSSProperties } {
  if (colour === INK) {
    return { className: "stroke-foreground" };
  }
  if (colour === ERASER) {
    return { className: "stroke-background" };
  }
  // The importer lets only colour names and `#` hex through.
  return { style: { stroke: colour } };
}

/** The strokes of `picture`, stretched over the box of their parent. */
function StrokesLayer({ picture }: { picture: Picture }) {
  const coloured = picture.strokes.some((stroke) => stroke.colour !== INK);
  const width = picture.w * (coloured ? BRUSH : PEN);
  return (
    <svg
      aria-hidden
      data-strokes
      viewBox={`0 0 ${picture.w} ${picture.h}`}
      preserveAspectRatio="none"
      className="absolute inset-0 size-full"
    >
      {picture.strokes.map((stroke, index) => (
        <path
          key={index}
          d={pathOf(stroke.points)}
          fill="none"
          strokeWidth={width}
          strokeLinecap="round"
          strokeLinejoin="round"
          {...strokeLook(stroke.colour)}
        />
      ))}
    </svg>
  );
}

/**
 * A picture with what is drawn on it. The strokes lie under the picture,
 * which is multiplied over them: its white lets the colour through, its
 * lines stay on top, as in a colouring book. `children` go over both (the
 * answer key); `style` sizes the box, otherwise the picture's classes do.
 */
export function PictureStage({
  src,
  picture,
  imageClassName,
  style,
  children,
}: {
  src: string;
  picture: Picture | undefined;
  imageClassName?: string;
  style?: CSSProperties;
  children?: ReactNode;
}) {
  return (
    <div className="relative w-fit max-w-full bg-background" style={style}>
      {picture ? <StrokesLayer picture={picture} /> : null}
      <img
        src={src}
        alt=""
        draggable={false}
        className={cn("relative block mix-blend-multiply select-none", imageClassName)}
      />
      {children}
    </div>
  );
}
