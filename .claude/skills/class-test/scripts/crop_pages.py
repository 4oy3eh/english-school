"""Crops pictures out of PDF pages at 220 dpi for an exam's assets.

Usage: python crop_pages.py <jobs.json> <out_dir>

jobs.json is a list of crops:
    [{"pdf": "…/book.pdf", "page": 58, "rot": 180,
      "box": [x0, y0, x1, y1], "name": "group-w7-pic1.png"}]
`box` is in the pixels of the 110-dpi page `render_pages.py` writes, so the
box is read off that PNG; `rot` is optional.
"""

import json
import sys
from pathlib import Path

import fitz  # PyMuPDF
from PIL import Image

CROP_DPI = 220
# The boxes are measured on 110-dpi renders.
SCALE = CROP_DPI // 110


def crop(jobs_file: Path, out_dir: Path) -> None:
    """Writes every crop of `jobs_file` into `out_dir`.

    Args:
        jobs_file: The JSON list of crops described above.
        out_dir: Where the PNG files go; it must exist.
    """
    jobs = json.loads(jobs_file.read_text(encoding="utf-8"))
    for job in jobs:
        document = fitz.open(job["pdf"])
        matrix = fitz.Matrix(1, 1).prerotate(job.get("rot", 0))
        pixmap = document[job["page"]].get_pixmap(dpi=CROP_DPI, matrix=matrix)
        page = Image.frombytes("RGB", (pixmap.width, pixmap.height), pixmap.samples)
        left, top, right, bottom = (SCALE * value for value in job["box"])
        page.crop((left, top, right, bottom)).save(out_dir / job["name"])
        print(job["name"], right - left, bottom - top)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    crop(Path(sys.argv[1]), Path(sys.argv[2]))
