"""Build one self-contained HTML review page per student from Markdown bodies.

Run: python -I build.py <manifest.json> <output dir>

The manifest names the exam (a key of `scale.EXAMS`: "c1-advanced" or
"b2-first"), the line above each name and the students:

    {
      "exam": "c1-advanced",
      "eyebrow": "Разбор теста C1 Advanced · группа ... · месяц год",
      "students": [
        {"slug": "first-last", "work": "work_12.json", "body": "first-last.md"}
      ]
    }

`work` is the saved answer of the MCP tool `student_work` (raw JSON, or the
"HTTP 200; {json}" line of a JSON-RPC call); `body` is the Markdown of the
page, with `{{scores}}` where the result table goes. Relative paths are read
from the manifest's folder. The Geist font comes from the repository's
`web/node_modules` (`mise run setup`); `GEIST_FONT_DIR` points elsewhere, for
a worktree without them. A student with anything annulled gets no page
(SKILL.md, section 0), so every paper counts.
"""

import base64
import html
import json
import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
FONT_DIR = Path(
    os.environ.get("GEIST_FONT_DIR", REPO / "web" / "node_modules" / "@fontsource-variable" / "geist" / "files")
)
sys.path.insert(0, str(HERE))

from scale import EXAMS, average, level, to_scale  # noqa: E402

try:
    import markdown
except ModuleNotFoundError:
    sys.exit(
        "Python-Markdown is missing. Install it into the scratchpad and point PYTHONPATH at it:\n"
        "  pip install --target <scratchpad>/pylib markdown\n"
        "  PYTHONPATH=<scratchpad>/pylib python build.py <manifest> <out>\n"
        "(python -I ignores PYTHONPATH: run without -I.)"
    )

PAPERS = [
    ("reading", "Reading"),
    ("use_of_english", "Use of English"),
    ("writing", "Writing"),
    ("listening", "Listening"),
]
UNICODE_RANGES = {
    "latin": "U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+2000-206F,U+20AC,U+2122,U+2190-2199,U+2212",
    "cyrillic": "U+0301,U+0400-045F,U+0490-0491,U+04B0-04B1,U+2116",
}
LIST_ITEM = re.compile(r"^(\s*(?:>\s?)*)\s*(?:[-*]|\d+\.)\s")


def load_work(path: Path) -> dict:
    """Read a saved `student_work` answer.

    Args:
        path: The JSON file, raw or as the "HTTP 200; {json}" line of a JSON-RPC call.

    Returns:
        The parsed object.
    """
    raw = path.read_text(encoding="utf-8")
    return json.loads(raw.split(";", 1)[1] if raw.startswith("HTTP") else raw)


def font_faces() -> str:
    """Embed the Geist variable font (Latin and Cyrillic) as base64 @font-face rules.

    Returns:
        CSS text.

    Raises:
        SystemExit: The font is not installed (run `mise run setup` in the repository).
    """
    if not FONT_DIR.is_dir():
        sys.exit(f"Geist font not found in {FONT_DIR}: run `mise run setup` first, or set GEIST_FONT_DIR.")
    rules = []
    for subset, unicode_range in UNICODE_RANGES.items():
        for style in ("normal", "italic"):
            data = base64.b64encode((FONT_DIR / f"geist-{subset}-wght-{style}.woff2").read_bytes()).decode()
            rules.append(
                "@font-face{font-family:Geist;font-style:%s;font-weight:100 900;font-display:swap;"
                "src:url(data:font/woff2;base64,%s) format('woff2');unicode-range:%s}" % (style, data, unicode_range)
            )
    return "\n".join(rules)


def position(exam: str, score: float) -> float:
    """Place a scale score on the exam's bar as a percentage of its width.

    Args:
        exam: The exam's key in `scale.EXAMS`.
        score: A scale score.

    Returns:
        The left offset in percent.
    """
    low, high = EXAMS[exam].span
    return max(0.0, min(100.0, (score - low) / (high - low) * 100))


def below_floor(exam: str) -> str:
    """Name a paper below the exam's scale.

    Args:
        exam: The exam's key in `scale.EXAMS`.

    Returns:
        The label, such as "ниже 142".
    """
    return f"ниже {EXAMS[exam].floor:.0f}"


def bar(exam: str, score: float | None) -> str:
    """Draw one scale bar with the level ticks and the student's marker.

    Args:
        exam: The exam's key in `scale.EXAMS`.
        score: The scale score, or None below the exam's floor.

    Returns:
        HTML text.
    """
    ticks = "".join(
        f'<span class="tick" style="left:{position(exam, value):.1f}%"><i>{label}</i></span>'
        for value, label in EXAMS[exam].ticks
    )
    shown = EXAMS[exam].span[0] + 2 if score is None else score
    label = below_floor(exam) if score is None else f"{score:.0f}"
    marker = f'<span class="mark" style="left:{position(exam, shown):.1f}%"><b>{label}</b></span>'
    return f'<div class="bar" role="img" aria-label="Шкала Cambridge: {label}">{ticks}{marker}</div>'


def score_rows(exam: str, work: dict) -> tuple[str, list[float | None]]:
    """Build the result table's rows and collect the scale scores of the papers that count.

    Args:
        exam: The exam's key in `scale.EXAMS`.
        work: The student's `student_work` object.

    Returns:
        The rows as HTML and the scale score of each paper (None below the scale).
    """
    marks = {skill["skill"]: skill for skill in work["skills"]}
    rows: list[str] = []
    scores: list[float | None] = []
    for key, name in PAPERS:
        awarded, maximum = marks[key]["awarded"], marks[key]["max"]
        scale = to_scale(exam, key, awarded)
        scores.append(scale)
        text = below_floor(exam) if scale is None else f"~{scale:.0f}: {level(exam, scale)}"
        rows.append(
            f"<tr><th>{name}</th><td>{awarded:g}/{maximum:g}</td><td>{text}</td><td>{bar(exam, scale)}</td></tr>"
        )
    return "".join(rows), scores


def score_block(exam: str, work: dict) -> str:
    """Render the result table with the overall level.

    Args:
        exam: The exam's key in `scale.EXAMS`.
        work: The student's `student_work` object.

    Returns:
        HTML text.
    """
    rows, scores = score_rows(exam, work)
    overall = average(exam, scores)
    total = (
        f'<tr class="total"><th>Среднее</th><td>{work["total"]["awarded"]:g}/{work["total"]["max"]:g}</td>'
        f"<td>~{overall:.0f}: {level(exam, overall)}</td><td>{bar(exam, overall)}</td></tr>"
    )
    definition = EXAMS[exam]
    head = (
        "<thead><tr><th>Часть</th><th>Баллы</th><th>Шкала Cambridge</th>"
        f"<th>{definition.floor:.0f} — {definition.top:.0f}</th></tr></thead>"
    )
    bands = "".join(
        f"--band{index}:{position(exam, value):.1f}%;" for index, value in enumerate(definition.bands, start=1)
    )
    return f'<div class="table scores" style="{bands}"><table>{head}<tbody>{rows}{total}</tbody></table></div>'


def normalise(source: str) -> str:
    """Adapt CommonMark-style lists to Python-Markdown.

    Python-Markdown needs a blank line before a list and four spaces of indent for
    nested blocks; the bodies are written with two or three.

    Args:
        source: The Markdown body.

    Returns:
        The adapted Markdown.
    """
    out: list[str] = []
    for line in source.splitlines():
        indent = len(line) - len(line.lstrip(" "))
        if indent:
            line = " " * (4 * ((indent + 3) // 4)) + line.lstrip(" ")
        match = LIST_ITEM.match(line)
        previous = out[-1] if out else ""
        if match and previous.strip(" >") and not LIST_ITEM.match(previous):
            out.append(match.group(1).rstrip())
        out.append(line)
    return "\n".join(out) + "\n"


def render(exam: str, eyebrow: str, entry: dict, base: Path, css: str) -> str:
    """Render the page of one student.

    Args:
        exam: The exam's key in `scale.EXAMS`.
        eyebrow: The line above the name.
        entry: The student's manifest entry.
        base: The manifest's folder, for relative paths.
        css: The page's stylesheet.

    Returns:
        The HTML document.
    """
    work = load_work(base / entry["work"])
    source = (base / entry["body"]).read_text(encoding="utf-8")
    body = markdown.markdown(normalise(source), extensions=["tables", "sane_lists"])
    body = body.replace("<p>{{scores}}</p>", score_block(exam, work))
    body = body.replace("<table>", '<div class="table"><table>').replace("</table>", "</table></div>")
    body = body.replace("<del>", '<del aria-label="ошибка">')
    return TEMPLATE.format(
        name=html.escape(work["username"]), eyebrow=html.escape(eyebrow), css=css, body=body, note=EXAMS[exam].note
    )


TEMPLATE = """<!DOCTYPE html>
<html lang="ru">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
<title>{name}: разбор теста</title>
<style>{css}</style>
</head>
<body>
<main>
<header>
<p class="eyebrow">{eyebrow}</p>
<h1>{name}</h1>
</header>
{body}
<footer>
<p>Перевод баллов в шкалу Cambridge приблизительный. Он сделан по официальной таблице Cambridge
для пробных тестов (2019), а сдавали мы тест не в экзаменационном центре. Speaking мы не сдавали,
поэтому среднее посчитано по четырём частям. {note}</p>
</footer>
</main>
</body>
</html>
"""


def main() -> None:
    """Write every page of the manifest into the output directory."""
    if len(sys.argv) != 3:
        sys.exit("usage: python build.py <manifest.json> <output dir>")
    manifest_path = Path(sys.argv[1]).resolve()
    out = Path(sys.argv[2])
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    out.mkdir(parents=True, exist_ok=True)
    css = font_faces() + "\n" + (HERE / "page.css").read_text(encoding="utf-8")
    for entry in manifest["students"]:
        page = render(manifest["exam"], manifest["eyebrow"], entry, manifest_path.parent, css)
        target = out / f"{entry['slug']}.html"
        target.write_text(page, encoding="utf-8")
        print("wrote", target)


if __name__ == "__main__":
    main()
