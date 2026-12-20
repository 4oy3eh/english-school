import { useEffect, useState } from "react";
import type { Size } from "./usePen.ts";

/** The size of the picture at `src` once it loaded, or `"failed"`. */
export function useNaturalSize(src: string): Size | "failed" | undefined {
  const [size, setSize] = useState<Size | "failed">();
  useEffect(() => {
    const image = new Image();
    image.addEventListener("load", () =>
      setSize({ w: image.naturalWidth, h: image.naturalHeight }),
    );
    image.addEventListener("error", () => setSize("failed"));
    image.src = src;
  }, [src]);
  return size;
}

/**
 * The largest box of `aspect` (width / height) that fits an element: pass
 * the returned callback as the element's `ref`. It follows the element's
 * size, so the picture fits a phone turned either way.
 */
export function useFit(aspect: number | undefined) {
  const [area, setArea] = useState<HTMLElement | null>(null);
  const [box, setBox] = useState<{ width: number; height: number }>();
  useEffect(() => {
    if (!area || !aspect) {
      return undefined;
    }
    const observer = new ResizeObserver(([entry]) => {
      if (entry) {
        const { width, height } = entry.contentRect;
        const fitted = Math.min(width, height * aspect);
        setBox({ width: fitted, height: fitted / aspect });
      }
    });
    observer.observe(area);
    return () => observer.disconnect();
  }, [area, aspect]);
  return [setArea, box] as const;
}
