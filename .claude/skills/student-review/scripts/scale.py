"""Raw marks to the Cambridge English Scale, for the exams the skill knows.

The points are Cambridge's own conversion tables for practice tests
(`scale.md` cites them); between two points the score is interpolated in a
straight line, as Cambridge publishes only the points. Each exam also says
how its result is named and how the page draws its scale bar.
"""

from dataclasses import dataclass


@dataclass(frozen=True)
class Exam:
    """One Cambridge exam: its conversion points and how the page shows a score.

    Attributes:
        tables: Per paper, as `student_work` names it, the (raw mark, scale score) points.
        levels: (lowest score, Russian label) pairs, highest first.
        below: The label under the lowest of `levels`.
        span: The scale scores at the left and right ends of the bar.
        ticks: (score, label) marks drawn on the bar.
        bands: The three scores where the bar's shade changes (the CEFR boundaries).
        note: The exam's own sentence in the page footer.
    """

    tables: dict[str, list[tuple[float, float]]]
    levels: list[tuple[float, str]]
    below: str
    span: tuple[float, float]
    ticks: list[tuple[float, str]]
    bands: tuple[float, float, float]
    note: str

    @property
    def floor(self) -> float:
        """The lowest score Cambridge reports for this exam."""
        return min(points[0][1] for points in self.tables.values())

    @property
    def top(self) -> float:
        """The highest score this exam measures."""
        return max(points[-1][1] for points in self.tables.values())


# C1 Advanced (UCLES 2019, same as 2015).
C1_ADVANCED = Exam(
    tables={
        "reading": [(17, 142), (23, 160), (32, 180), (43, 200), (50, 210)],
        "use_of_english": [(8, 142), (11, 160), (16, 180), (23, 200), (28, 210)],
        "writing": [(10, 142), (16, 160), (24, 180), (34, 200), (40, 210)],
        "listening": [(11, 142), (13, 160), (18, 180), (26, 200), (30, 210)],
    },
    levels=[(200, "C2 (Grade A)"), (193, "C1, Grade B"), (180, "C1, Grade C"), (160, "B2")],
    below="ниже B2",
    span=(130.0, 210.0),
    ticks=[(142, "142"), (160, "B2"), (180, "C1"), (193, "B"), (200, "C2")],
    bands=(160, 180, 200),
    note="Зона 177–183 у Cambridge считается пограничной.",
)

# B2 First and B2 First for Schools (UCLES 2019, one table for both).
B2_FIRST = Exam(
    tables={
        "reading": [(10, 122), (16, 140), (24, 160), (37, 180), (42, 190)],
        "use_of_english": [(7, 122), (11, 140), (18, 160), (24, 180), (28, 190)],
        "writing": [(10, 122), (16, 140), (24, 160), (34, 180), (40, 190)],
        "listening": [(8, 122), (12, 140), (18, 160), (27, 180), (30, 190)],
    },
    levels=[(180, "Grade A, уровень C1"), (173, "B2, Grade B"), (160, "B2, Grade C"), (140, "B1")],
    below="ниже B1",
    span=(120.0, 190.0),
    ticks=[(122, "122"), (140, "B1"), (160, "B2"), (173, "B"), (180, "C1")],
    bands=(140, 160, 180),
    note="Шкала B2 First заканчивается на 190: выше этот экзамен не измеряет.",
)

EXAMS: dict[str, Exam] = {"c1-advanced": C1_ADVANCED, "b2-first": B2_FIRST}


def to_scale(exam: str, skill: str, raw: float) -> float | None:
    """Convert a raw mark to a whole scale score, rounded half up.

    Args:
        exam: A key of EXAMS, such as "c1-advanced".
        skill: The paper, as `student_work` names it ("reading", "use_of_english", ...).
        raw: The raw mark on that paper.

    Returns:
        The scale score, or None below the lowest point (Cambridge reports no score there).

    Raises:
        KeyError: The exam or the paper has no table yet.
    """
    points = EXAMS[exam].tables[skill]
    if raw < points[0][0]:
        return None
    score = points[-1][1]
    for (raw_lo, scale_lo), (raw_hi, scale_hi) in zip(points, points[1:], strict=False):
        if raw <= raw_hi:
            score = scale_lo + (raw - raw_lo) * (scale_hi - scale_lo) / (raw_hi - raw_lo)
            break
    return float(int(score + 0.5))


def average(exam: str, scores: list[float | None]) -> float:
    """Average the papers' scale scores as Cambridge does; a paper below the scale counts as the floor.

    Args:
        exam: A key of EXAMS.
        scores: The whole scale score of each paper, None below the scale.

    Returns:
        The overall score, rounded half up.
    """
    floor = EXAMS[exam].floor
    values = [floor if score is None else score for score in scores]
    return float(int(sum(values) / len(values) + 0.5))


def level(exam: str, score: float) -> str:
    """Name the result of a scale score in Russian, for the page.

    Args:
        exam: A key of EXAMS.
        score: A scale score.

    Returns:
        A short label: the CEFR level and, where Cambridge gives one, the grade.
    """
    definition = EXAMS[exam]
    for lowest, label in definition.levels:
        if score >= lowest:
            return label
    return definition.below
