"""Raw marks to the Cambridge English Scale, for the papers the skill knows.

The points are Cambridge's own conversion tables for practice tests
(`scale.md` cites them); between two points the score is interpolated in a
straight line, as Cambridge publishes only the points.
"""

# C1 Advanced: raw mark -> scale score, per paper (UCLES 2019, same as 2015).
C1_ADVANCED: dict[str, list[tuple[float, float]]] = {
    "reading": [(17, 142), (23, 160), (32, 180), (43, 200), (50, 210)],
    "use_of_english": [(8, 142), (11, 160), (16, 180), (23, 200), (28, 210)],
    "writing": [(10, 142), (16, 160), (24, 180), (34, 200), (40, 210)],
    "listening": [(11, 142), (13, 160), (18, 180), (26, 200), (30, 210)],
}

EXAMS: dict[str, dict[str, list[tuple[float, float]]]] = {"c1-advanced": C1_ADVANCED}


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
    points = EXAMS[exam][skill]
    if raw < points[0][0]:
        return None
    score = points[-1][1]
    for (raw_lo, scale_lo), (raw_hi, scale_hi) in zip(points, points[1:], strict=False):
        if raw <= raw_hi:
            score = scale_lo + (raw - raw_lo) * (scale_hi - scale_lo) / (raw_hi - raw_lo)
            break
    return float(int(score + 0.5))


def average(scores: list[float | None]) -> float:
    """Average the papers' scale scores as Cambridge does, a paper below the scale counting 142.

    Args:
        scores: The whole scale score of each paper, None below the scale.

    Returns:
        The overall score, rounded half up.
    """
    values = [142.0 if score is None else score for score in scores]
    return float(int(sum(values) / len(values) + 0.5))


def level(score: float) -> str:
    """Name the result of a C1 Advanced scale score in Russian, for the page.

    Args:
        score: A scale score.

    Returns:
        A short label: the CEFR level and, from C1, the grade.
    """
    if score >= 200:
        return "C2 (Grade A)"
    if score >= 193:
        return "C1, Grade B"
    if score >= 180:
        return "C1, Grade C"
    if score >= 160:
        return "B2"
    return "ниже B2"
