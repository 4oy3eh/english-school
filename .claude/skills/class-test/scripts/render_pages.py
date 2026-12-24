"""Renders PDF pages to PNG files to look at them (scanned books have no text).

Usage: python render_pages.py <pdf> <out_dir> <prefix> <page>[:<rotation>] ...

A page is its 0-based index; a rotation (90, 180, 270) turns a page printed
upside down or sideways. The files are `<out_dir>/<prefix>-<page>.png` at
110 dpi, the coordinates `crop_pages.py` takes.
"""

import sys
from pathlib import Path

import fitz  # PyMuPDF

RENDER_DPI = 110


def render(pdf: Path, out_dir: Path, prefix: str, specs: list[str]) -> None:
    """Renders each page spec of `pdf` into `out_dir`.

    Args:
        pdf: The book.
        out_dir: Where the PNG files go; it must exist.
        prefix: Start of each file name.
        specs: Pages as `<index>` or `<index>:<rotation>`.
    """
    document = fitz.open(pdf)
    for spec in specs:
        index, _, rotation = spec.partition(":")
        page = document[int(index)]
        matrix = fitz.Matrix(1, 1).prerotate(int(rotation or 0))
        pixmap = page.get_pixmap(dpi=RENDER_DPI, matrix=matrix)
        target = out_dir / f"{prefix}-{index}.png"
        pixmap.save(target)
        print(target, pixmap.width, pixmap.height)


if __name__ == "__main__":
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    render(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], sys.argv[4:])
