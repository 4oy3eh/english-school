"""Builds one JSON per attempt from what `export.sh` wrote, for the reports.

    python -I -X utf8 gather.py OUT_DIR [--out FILE]

Each attempt gets its group, the student, the exam, the marks per skill,
the time used and allotted, every paper's answers and minutes, and the
newest feedback. It prints a JSON list, or writes it to FILE. Student data:
keep FILE in the scratchpad, never in a repo.
"""

from __future__ import annotations

import argparse
import csv
import json
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any

# The exam's name for each level of `exam_versions.level`.
EXAMS: dict[str, str] = {
    "PRE_A1_STARTERS": "Pre A1 Starters",
    "A1_MOVERS": "A1 Movers",
    "A2_FLYERS": "A2 Flyers",
    "A2_KEY": "A2 Key",
    "B1_PRELIMINARY": "B1 Preliminary",
    "B2_FIRST": "B2 First",
    "C1_ADVANCED": "C1 Advanced",
    "C2_PROFICIENCY": "C2 Proficiency",
    "IQ": "IQ",
}

# The report's name for each reported skill.
SKILLS: dict[str, str] = {
    "reading": "Reading",
    "use_of_english": "Use of English",
    "writing": "Writing",
    "listening": "Listening",
}

MINUTE_MS = 60_000

# Most characters of a question kept in the JSON.
QUESTION_LIMIT = 160

Row = dict[str, str]


def read_csv(path: Path) -> list[Row]:
    """Reads a CSV file with a header into dictionaries.

    Args:
        path: The file.

    Returns:
        One dictionary per row, empty strings for SQL NULL.
    """
    with path.open(encoding="utf-8", newline="") as file:
        return list(csv.DictReader(file))


def number(text: str) -> float | None:
    """Reads a number written by psql.

    Args:
        text: The cell; empty for NULL.

    Returns:
        The number, or None for NULL.
    """
    return float(text) if text else None


def paper_of(section: str) -> str:
    """Names the paper of a section from its title.

    Args:
        section: The section's title, such as "Reading Part 3".

    Returns:
        The title before " Part" or " –", or the whole title.
    """
    for mark in (" Part", " –", " -"):
        if mark in section:
            return section.split(mark, 1)[0].strip()
    return section.strip()


def option_text(content: dict[str, Any], letter: str) -> str:
    """Words of a single-choice option, by the letter the key names.

    Args:
        content: The item's content.
        letter: The option's letter.

    Returns:
        The option's text, "picture <letter>" for a picture, or the letter.
    """
    for option in content.get("options", []):
        if option.get("key") == letter:
            return option.get("text") or f"picture {letter}"
    return letter


def key_of(content: dict[str, Any]) -> str:
    """The key of an item as words.

    Args:
        content: The item's content (`exams::item::Item` as JSON).

    Returns:
        The accepted answers joined by " / "; empty for what a person marks.
    """
    kind = content.get("item_type")
    if kind == "single_choice":
        return option_text(content, str(content.get("correct", "")))
    if kind == "gap_fill":
        return " / ".join(content.get("accepted", []))
    if kind == "key_word_transformation":
        halves = [
            " + ".join(" / ".join(answer.get(half, [])) for half in ("part_a", "part_b"))
            for answer in content.get("answers", [])
        ]
        return " | ".join(halves)
    if kind in ("matching", "mark_toggle"):
        return str(content.get("correct", ""))
    if kind == "colour_task":
        return str(content.get("key", ""))
    return ""


def item_json(row: Row, place: str) -> dict[str, Any]:
    """One marked item of an attempt.

    Args:
        row: Its row of `items.csv`.
        place: Where it is, such as "Reading Part 3, q2".

    Returns:
        The question, the answer and the key as words, and the marks.
    """
    content = json.loads(row["content"])
    answer = row["answer"]
    if content.get("item_type") == "single_choice" and answer:
        answer = option_text(content, answer)
    return {
        "place": place,
        "type": content.get("item_type"),
        "question": str(content.get("prompt", ""))[:QUESTION_LIMIT],
        "answer": answer,
        "key": key_of(content),
        "awarded": number(row["awarded"]),
        "by_key": number(row["by_key"]),
        "max": number(row["max_marks"]),
        "by_teacher": row["overridden"] == "t",
    }


def counts(row: Row) -> bool:
    """Whether an item's marks count: not an extra or unchosen writing task.

    Args:
        row: Its row of `items.csv`.

    Returns:
        True when it counts.
    """
    return row["choice"] in ("", "counts")


def paper_json(name: str, rows: list[Row]) -> dict[str, Any]:
    """One paper of an attempt: its answers, minutes and marks.

    Args:
        name: The paper, such as "Reading".
        rows: Its counted items' rows, in exam order.

    Returns:
        The paper's facts. `minutes` runs from its first answer to its last.
    """
    items, places = [], defaultdict(int)
    for row in rows:
        places[row["section"]] += 1
        items.append(item_json(row, f"{row['section']}, q{places[row['section']]}"))
    firsts = [int(row["first_ms"]) for row in rows if row["first_ms"]]
    lasts = [int(row["last_ms"]) for row in rows if row["last_ms"]]
    by_teacher = [item for item in items if item["by_teacher"]]
    awarded = sum(item["awarded"] or 0 for item in items)
    by_key = sum(item["by_key"] or 0 for item in items)
    return {
        "paper": name,
        "minutes": round((max(lasts) - min(firsts)) / MINUTE_MS, 1) if firsts else None,
        "first_answer_ms": min(firsts) if firsts else None,
        "answered": sum(1 for item in items if item["answer"].strip()),
        "blank": sum(1 for item in items if not item["answer"].strip()),
        "awarded": awarded,
        "by_key": by_key,
        "max": sum(item["max"] or 0 for item in items),
        "by_teacher": len(by_teacher),
        "zeroed_by_teacher": bool(by_teacher) and awarded == 0 and by_key > 0,
        "items": items,
    }


def skills_json(rows: list[Row]) -> list[dict[str, Any]]:
    """The marks per reported skill, in exam order.

    Args:
        rows: The attempt's counted items' rows, in exam order.

    Returns:
        Per skill its name, marks, full marks and items still unmarked.
    """
    skills: dict[str, dict[str, Any]] = {}
    for row in rows:
        name = SKILLS.get(row["skill"], row["skill"])
        skill = skills.setdefault(name, {"skill": name, "awarded": 0.0, "max": 0.0, "unmarked": 0})
        awarded = number(row["awarded"])
        skill["awarded"] += awarded or 0
        skill["max"] += number(row["max_marks"]) or 0
        skill["unmarked"] += awarded is None
    return list(skills.values())


def time_json(attempt: Row) -> dict[str, Any]:
    """The attempt's time: allotted, used and how it ended.

    Args:
        attempt: Its row of `attempts.csv`.

    Returns:
        Minutes allotted (the test's, cut by a close time, plus the extra
        and the granted ones) and used (from the start to the stop), and
        `submitted`, `time_up` or `not_stopped`.
    """
    started = int(attempt["started_ms"])
    first_end = started + int(attempt["test_minutes"]) * MINUTE_MS
    if attempt["closes_ms"]:
        first_end = min(first_end, max(int(attempt["closes_ms"]), started))
    allotted = (first_end - started) / MINUTE_MS + int(attempt["extra_minutes"])
    allotted += int(attempt["granted_minutes"])
    stop = attempt["stopped_ms"] or attempt["submit_ms"]
    if not stop:
        return {"allotted": round(allotted), "used": None, "ending": "not_stopped"}
    used = (int(stop) - started) / MINUTE_MS
    submit = attempt["submit_ms"]
    ending = "submitted" if submit and int(submit) <= int(stop) else "time_up"
    return {"allotted": round(allotted), "used": round(used), "ending": ending}


def feedback_json(row: Row | None, skills: list[dict[str, Any]]) -> dict[str, Any]:
    """The newest done feedback, and whether the marks changed since.

    Args:
        row: The attempt's row of `feedback.csv`, if any.
        skills: The attempt's current marks per skill.

    Returns:
        The feedback's texts (the teacher's approved ones when there are),
        `stale` when the marks differ from what the AI was shown, and the
        newest job's status.
    """
    if row is None or not row["job_id"]:
        return {"status": row["newest_status"] if row else None, "skills": None}
    approved = bool(row["approved"])
    texts = json.loads(row["approved"] or row["result"])
    basis = json.loads(row["basis"])
    shown = {
        SKILLS.get(skill["skill"], skill["skill"]): round(skill["awarded"], 2)
        for skill in basis.get("skills", [])
    }
    now = {skill["skill"]: round(skill["awarded"], 2) for skill in skills}
    for skill in texts.get("skills", []):
        skill["skill"] = SKILLS.get(skill["skill"], skill["skill"])
    return {
        "status": row["newest_status"],
        "job_id": int(row["job_id"]),
        "approved": approved,
        "stale": shown != now,
        "skills": texts.get("skills"),
        "summary": texts.get("summary"),
    }


def attempt_json(attempt: Row, rows: list[Row], feedback: Row | None) -> dict[str, Any]:
    """Everything a report on one attempt is written from.

    Args:
        attempt: Its row of `attempts.csv`.
        rows: Its rows of `items.csv`, in exam order.
        feedback: Its row of `feedback.csv`, if any.

    Returns:
        The attempt's JSON.
    """
    counted = [row for row in rows if counts(row)]
    papers: dict[str, list[Row]] = {}
    for row in counted:
        papers.setdefault(paper_of(row["section"]), []).append(row)
    skills = skills_json(counted)
    return {
        "attempt_id": int(attempt["attempt_id"]),
        "group": attempt["grp"],
        "name": attempt["username"],
        "exam": EXAMS.get(attempt["level"], attempt["level"]),
        "skills": skills,
        "time": time_json(attempt),
        "papers": [paper_json(name, paper_rows) for name, paper_rows in papers.items()],
        "feedback": feedback_json(feedback, skills),
    }


def gather(directory: Path) -> list[dict[str, Any]]:
    """Builds the JSON of every exported attempt.

    Args:
        directory: Where `export.sh` wrote its CSV files.

    Returns:
        One JSON per attempt, by group, then name.
    """
    items: dict[str, list[Row]] = defaultdict(list)
    for row in read_csv(directory / "items.csv"):
        items[row["attempt_id"]].append(row)
    feedback = {row["attempt_id"]: row for row in read_csv(directory / "feedback.csv")}
    attempts = read_csv(directory / "attempts.csv")
    return [
        attempt_json(attempt, items[attempt["attempt_id"]], feedback.get(attempt["attempt_id"]))
        for attempt in attempts
    ]


def main() -> None:
    """Reads the arguments, gathers the attempts and prints or writes them."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("directory", type=Path, help="where export.sh wrote its CSV files")
    parser.add_argument("--out", type=Path, help="write the JSON here instead of stdout")
    arguments = parser.parse_args()
    text = json.dumps(gather(arguments.directory), ensure_ascii=False, indent=1)
    if arguments.out:
        arguments.out.write_text(text + "\n", encoding="utf-8")
    else:
        sys.stdout.write(text + "\n")


if __name__ == "__main__":
    main()
