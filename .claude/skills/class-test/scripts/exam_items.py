"""Helpers that build the exam JSON the server imports (`server import-exam`).

Import it from a build script kept next to the exam in the content
repository:

    import sys
    sys.path.insert(0, "<this folder>")
    from exam_items import Exam

    exam = Exam(prefix="a2plus0900", title="…", level="A2_KEY", minutes=60)
    exam.section("Reading Part 1 – Question 1", "reading",
                 exam.pictures(["a2plus0900-r1-q1-race.png"]),
                 [exam.choice(1, "Choose the correct answer.", ["…", "…", "…"], "B")])
    exam.write("exams/…/….json")

The format is the importer's: `crates/server/src/exams/content.rs` (sections
and stimuli) and `item.rs` (items).
"""

import json
import random
from pathlib import Path
from typing import Any

Json = dict[str, Any]

LETTERS = "ABCDEFGH"


class Exam:
    """An exam being built: its sections in order, written as one JSON file.

    Attributes:
        prefix: Start of every id, unique to the group, so two tests never
            share an id.
        sections: The sections added so far.
    """

    def __init__(self, prefix: str, title: str, level: str, minutes: int) -> None:
        """Starts an empty exam.

        Args:
            prefix: Start of every id (the group, e.g. `a2plus0900`).
            title: The title the teacher sees in the bank.
            level: The importer's level, e.g. `A2_KEY`, `B1_PRELIMINARY`.
            minutes: Minutes of the whole test.
        """
        self.prefix = prefix
        self.title = title
        self.level = level
        self.minutes = minutes
        self.sections: list[Json] = []

    def choice(self, number: int, prompt: str, options: list[str], correct: str) -> Json:
        """A single-choice question with text options lettered A, B, C….

        Args:
            number: The question's number in the paper.
            prompt: The question line, or the book's instruction line.
            options: The option texts in the book's order.
            correct: The letter of the right option.

        Returns:
            The item.
        """
        return {
            "item_type": "single_choice",
            "id": f"{self.prefix}-q{number}",
            "prompt": prompt,
            "image": None,
            "options": [
                {"kind": "text", "key": letter, "text": text}
                for letter, text in zip(LETTERS, options, strict=False)
            ],
            "correct": correct,
        }

    def random_choice(
        self, number: int, prompt: str, right: str, wrong: list[str], rng: random.Random
    ) -> Json:
        """A single-choice question Claude wrote, its options in a random order.

        The key is wherever the right option lands: never balanced or fixed by
        hand, which leaves a pattern of its own (Bar-Hillel & Attali 2002).

        Args:
            number: The question's number in the paper.
            prompt: The question line, or the book's instruction line.
            right: The right option's text.
            wrong: The distractors' texts.
            rng: One generator for the whole test, seeded in the build script,
                so a rebuild gives the same keys.

        Returns:
            The item.
        """
        options = [right, *wrong]
        rng.shuffle(options)
        return self.choice(number, prompt, options, LETTERS[options.index(right)])

    def gap(self, number: int, accepted: list[str]) -> Json:
        """A one-word gap of an open cloze.

        Args:
            number: The gap's number, as printed in the text.
            accepted: Every word that fits, and only those.

        Returns:
            The item.
        """
        return {
            "item_type": "gap_fill",
            "id": f"{self.prefix}-q{number}",
            "prompt": f"Write one word for gap {number}.",
            "accepted": accepted,
            "accepted_variants": [],
        }

    def writing(
        self, number: int, prompt: str, word_min: int, bullets: list[str], rubric: str
    ) -> Json:
        """A writing task marked by AI and then by the teacher.

        Args:
            number: The question's number in the paper.
            prompt: The task line as printed.
            word_min: The part's word minimum.
            bullets: The content points as printed (empty for a picture story).
            rubric: The part, its marks and what the task asks for.

        Returns:
            The item.
        """
        return {
            "item_type": "open_writing",
            "id": f"{self.prefix}-q{number}",
            "prompt": prompt,
            "word_min": word_min,
            "bullet_points": bullets,
            "rubric": rubric,
            "grade_mode": "llm",
            "optional": False,
        }

    @staticmethod
    def text(passage: str) -> Json:
        """A passage stimulus.

        Args:
            passage: The text, paragraphs split by blank lines.

        Returns:
            The stimulus.
        """
        return {"kind": "passage_text", "text": passage, "images": []}

    @staticmethod
    def gapped(passage: str) -> Json:
        """A gapped text stimulus; gaps are written `(19) ...........`.

        Args:
            passage: The text with its numbered gaps.

        Returns:
            The stimulus.
        """
        return {"kind": "gapped_text", "text": passage}

    @staticmethod
    def pictures(asset_ids: list[str]) -> Json:
        """A stimulus of pictures from the exam's `assets/` folder.

        Args:
            asset_ids: The file names, in the order shown.

        Returns:
            The stimulus.
        """
        return {"kind": "image_set", "asset_ids": asset_ids}

    def section(self, title: str, skill: str, stimulus: Json, items: list[Json]) -> None:
        """Adds a section (a part, or one question of Part 1) at the end.

        Args:
            title: The part as the student sees it, e.g. "Reading Part 4 – …".
            skill: `reading`, `writing`, `listening`, `use_of_english`….
            stimulus: What the items are about.
            items: Its questions in order.
        """
        number = len(self.sections) + 1
        self.sections.append(
            {
                "id": f"{self.prefix}-sec-{number}",
                "title": title,
                "skill": skill,
                "stimulus": stimulus,
                "items": items,
            }
        )

    def write(self, path: str) -> None:
        """Writes the exam as a draft and prints its counts.

        Args:
            path: The JSON file, next to its `assets/` folder.
        """
        exam = {
            "id": f"{self.prefix}-exam",
            "title": self.title,
            "level": self.level,
            "status": "draft",
            "duration_minutes": self.minutes,
            "sections": self.sections,
        }
        Path(path).write_text(
            json.dumps(exam, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        items = sum(len(section["items"]) for section in self.sections)
        print(f"{len(self.sections)} sections, {items} items")
