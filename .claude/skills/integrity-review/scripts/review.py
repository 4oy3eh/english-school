"""Reads the CSV files of `export.sh` and prints what the integrity review needs.

    python -X utf8 review.py DIR away ATTEMPT       # leaving the page, what came next
    python -X utf8 review.py DIR parts ATTEMPT      # per part: time, pace, peers
    python -X utf8 review.py DIR writing ATTEMPT    # typing runs and pauses
    python -X utf8 review.py DIR replay ATTEMPT [ITEM]  # every revision of a text
    python -X utf8 review.py DIR listening ATTEMPT  # answers against the recording and its clues
    python -X utf8 review.py DIR timeline ATTEMPT   # every event with its gap, part and question
    python -X utf8 review.py DIR returns ATTEMPT    # answers right after a return, faster than reading
    python -X utf8 review.py DIR pace ATTEMPT       # each part's pace against the peers, inversion
    python -X utf8 review.py DIR where ATTEMPT --from 10:41:05 --to 10:45:47
                                                    # where the student was between two times
    python -X utf8 review.py DIR devices            # every browser: its attempts, screen, model
    python -X utf8 review.py DIR translated ATTEMPT # the browser translated the page: answers meanwhile

Times are printed in local time (`--utc-offset`, hours, default 2: Kyiv in
winter). An event's time is its page's clock (`page_ms`, exact between events
of one page) placed by the earliest arrival on the server, so a slow network
never stretches the gaps.

`revisions.csv` (step 3.5a) holds every saved change of an answer as one
splice counted in code points: `text[:pos] + ins + text[pos + del:]`
replayed from "" gives the saved answer. An export made before it existed
has no such file and still loads; `writing` then falls back to the answer
events.

A `para` event (step 3.5c) says which paragraphs of a part's long text stayed
in the middle of the screen once scrolling stopped: `para_from`..`para_to`,
counted from 0 in `events.csv` and from 1 in the reports (`¶2–4`), with the
first words of the paragraphs from `sections.csv`. Paragraphs part at blank
lines, or at single line breaks in a text without any (`paragraphs`, the
same rule as the runner's `reading.ts`). Exports without the file or the
columns still load.

A `paste_blocked` event carries the refused text (`refused_text`, its first
4000 code points; `chars` keeps the whole length) since 2026-12-28; earlier
events and exports have none. It is a child's text: the reports print it
between `<student-text-ID>` tags with a random ID drawn once per run, as
data, never instructions. A refused keyboard text (its clipboard panel, a
dictation committed whole: one `insertText` of 12+ characters) is a
`paste_blocked` with `input_type` `insertText`.

An `input_stats` event (since 2026-12-28) counts how the text of one field
arrived since the last one: `input_stats` is a JSON array of seven numbers,
inputs of one character, inputs of 2-11 characters and their characters,
inputs of 12+ and their characters, replacements and the characters of the
replacing words (`STATS`). A phone's suggestions, swipe typing and dictation
add a word or more at once; the browser does not say which. `writing` sums
them per text and gives the share of the final text that arrived as whole
words or phrases. Exports without the column still load.

`listening` places each answer against the moments its answer is heard,
from the clue files of the content repository beside this one
(`--clues`: one `listening-clues.json` or a folder of exams; default
`../english-school-content/exams`). An export's items are matched to a clue
file's questions by content (`heard_key`), never by id.

A `translated` event (2026-12-28) says the browser started translating the
page, with the language when the translator wrote it into `<html lang>`
(`translated_to`) and what showed it (`detected_by`: `class`, `lang`,
`font`, `sentinel`); `untranslated` says it ended. The app blocks
translation since then, so the answers given in between are annulled
(`translated`; `timeline` marks them). Exports without the columns load.

Peers are every other attempt in the folder that had the same question or
part, whatever its group or version: a question is matched by its content
without the id (`content_key`), a part by sharing at least half its
questions (`same_parts`). Export the other groups that took the same test
with the suspect, and they become the baseline too.
"""

import argparse
import collections
import csv
import datetime as dt
import itertools
import json
import math
import re
import secrets
import statistics
from dataclasses import dataclass, field
from pathlib import Path

LEAVE = {"hidden": "visible", "blur": "focus"}
TEXT_IN = {"paste", "paste_blocked", "insert"}
# The numbers of an `input_stats` event, in the order the server keeps them.
STATS = ("typed", "words", "word_chars", "phrases", "phrase_chars", "replaced", "replaced_chars")
# The part a page shows right after a reload or a return comes within this.
SETTLE = dt.timedelta(seconds=1)
# Whitespace as the paragraph rule counts it (the same in the runner's
# `reading.ts`): a blank line parts paragraphs, else a line break does.
SPACE = "[ \t\r\n]"
BLANK_LINE = re.compile(f"{SPACE}*\n{SPACE}*\n{SPACE}*")
LINE_BREAK = re.compile(f"{SPACE}*\n{SPACE}*")
# Words of a paragraph's start shown in a report.
FIRST_WORDS = 6
WORD = re.compile(r"[^\W_]+(?:['’-][^\W_]+)*")
# Reading speed of a fast reader: adult native silent reading is 238 words a
# minute for non-fiction, 260 for fiction (Brysbaert 2019, 190 studies).
FAST_WPM = 250
# Seconds to find the option and click it, on top of reading.
CLICK_SECONDS = 2.0
# A part with a text of at least this many words is read as a whole before
# its questions; a shorter part is a run of questions that stand alone.
LONG_TEXT = 100
# Share of a part's questions another part must have to be the same part.
SAME_PART = 0.5
# Share of a long part's questions answered before its time counts, and of
# right answers before its speed counts as a sign.
MOST_ANSWERED = 0.8
MOSTLY_RIGHT = 0.8
# A pace inversion: this much slower than the peers on separate questions,
# and this much faster on long texts. Set on the 33 attempts of the winter
# 2026 exam, where honest students kept their ratio near 1.
SLOWER = 1.3
FASTER = 0.7
# Listening clues (`listening`): the content repository beside this one
# holds, per exam, when each answer is heard (`tools/listening_clues.py`).
CONTENT_REPO = "english-school-content"
CLUE_FILE = "listening-clues.json"
# Seconds after a clue's end within which an answer is in time with it:
# hearing the answer, waiting for the speaker to finish the extract, finding
# the option and clicking it. On 87 real attempts (1952 answers, 2026-12-28)
# a 10 s window left 32.5 % of the answers given during the recording `far`,
# and 61 % of those came 10 to 30 s after their clue.
CLUE_WINDOW = 30.0
# Seconds after the recording's end that split the answers given after it:
# right after (a decided answer still held in the head, Peterson & Peterson
# 1959), late, and far after. Wording for the report, not a hard rule.
RIGHT_AFTER = 60.0
LATE_AFTER = 120.0
# A batch after the part: at least this many answers after the recording's
# end, each at most this many seconds after the one before.
BATCH_LEAST = 3
BATCH_GAP = 10.0
# Seconds with no event, or before a batch where a leave counts, that make
# "a silence of minutes right before it".
SILENCE = 120.0
# A batch is much more accurate when its share of right answers is this much
# above the student's own in-time answers or the peers' on the same items.
MORE_ACCURATE = 0.3
# Least answers of the comparison (own in-time, peers) for it to count.
LEAST_COMPARED = 3
# A part's title before its subtitle: `Reading Part 1 – Question 3` is part
# of `Reading Part 1`, whose questions each have a section of their own.
SUBTITLE = re.compile(r"\s+[–—-]\s+")
# The id of the tags around a student's text in this run's reports: drawn
# at random, so a text cannot close them.
FENCE = secrets.token_hex(6)


@dataclass
class Event:
    """One integrity event on the attempt's own clock.

    Attributes:
        at: When it happened.
        kind: `page_load`, `hidden`, `answer`, `paste_blocked`, `part`,
            `open`, `device_info`, ….
        item_id: The item it concerns, or "".
        chars: Characters of a paste or an insert, or "".
        detail: Device id and browser of a page load, input type of an insert.
        page: The page load it happened on.
        section_id: The part a `part` event shows, "" for the review screen
            (and for every other kind).
        device: The browser's id of a page load or a device's info.
        paras: The first and last paragraph of a `para` event, from 0, or
            None.
        refused: The text of a refused paste, or "" (none before
            2026-12-28).
        stats: The counts of an `input_stats` event by name (`STATS`), or
            None.
    """

    at: dt.datetime
    kind: str
    item_id: str
    chars: str
    detail: str
    page: str = ""
    section_id: str = ""
    device: str = ""
    paras: tuple[int, int] | None = None
    refused: str = ""
    stats: dict[str, int] | None = None


@dataclass
class Step:
    """One revision of an answer, replayed.

    Attributes:
        at: When the server stored it.
        revision: The client's counter of the save.
        pos: Code points kept before the change.
        deleted: The text the change removed.
        inserted: The text it put at `pos`.
        text: The whole answer after it.
    """

    at: dt.datetime
    revision: int
    pos: int
    deleted: str
    inserted: str
    text: str


@dataclass
class Data:
    """The exported tables of every attempt in the folder.

    Attributes:
        items: Item id to its row (section, part title, skill, positions,
            content); attempts of one exam version share their items.
        own: Attempt id to its item ids in the order the student met them.
        events: Attempt id to its events in time order.
        history: Attempt id to its saved answers, oldest first.
        answers: (attempt id, item id) to the current answer row.
        seen: (attempt id, section id) to when the part was first shown.
        marks: (attempt id, item id) to the marks row.
        names: Attempt id to the student's username.
        tracks: (attempt id, section id) to the recording's last state.
        revisions: (attempt id, item id) to its revision rows in order;
            empty for an export made before `revisions.csv` existed.
        has_revisions: Whether the export has `revisions.csv`.
        titles: Section id to the part's title.
        texts: Section id to the part's text (`sections.csv`, step 3.5c;
            empty for an export made before it).
        devices: Device id to what is known of it across the attempts:
            `attempts`, `loads`, `agents` and the `device_info` row.
        keys: Item id to its content without the id (`content_key`): the
            same question in another group's or version's test has the
            same key under another id.
        twins: Content key to every item id that has it.
        parsed: Item id to its content, parsed.
    """

    items: dict[str, dict[str, str]] = field(default_factory=dict)
    own: dict[str, list[str]] = field(default_factory=dict)
    events: dict[str, list[Event]] = field(default_factory=dict)
    history: dict[str, list[dict[str, str]]] = field(default_factory=dict)
    answers: dict[tuple[str, str], dict[str, str]] = field(default_factory=dict)
    seen: dict[tuple[str, str], dt.datetime] = field(default_factory=dict)
    marks: dict[tuple[str, str], dict[str, str]] = field(default_factory=dict)
    names: dict[str, str] = field(default_factory=dict)
    tracks: dict[tuple[str, str], dict[str, str]] = field(default_factory=dict)
    revisions: dict[tuple[str, str], list[dict[str, str]]] = field(default_factory=dict)
    has_revisions: bool = False
    titles: dict[str, str] = field(default_factory=dict)
    texts: dict[str, str] = field(default_factory=dict)
    devices: dict[str, dict] = field(default_factory=dict)
    keys: dict[str, str] = field(default_factory=dict)
    twins: dict[str, set[str]] = field(default_factory=dict)
    parsed: dict[str, dict] = field(default_factory=dict)


def rows(folder: Path, name: str) -> list[dict[str, str]]:
    """Reads one exported table.

    Args:
        folder: The export folder.
        name: The table's file name without `.csv`.

    Returns:
        Its rows as dictionaries.
    """
    with (folder / f"{name}.csv").open(encoding="utf-8", newline="") as file:
        return list(csv.DictReader(file))


def content_key(content: dict) -> str:
    """An item's content without its id, as one comparable string.

    Each group's test gives its items ids of its own (`lvb11630-q1`,
    `geb1730-q1`), so the same Cambridge question taken by two groups is
    found by what it asks, not by its id.

    Args:
        content: The item's content, parsed.

    Returns:
        The content without `id`, keys sorted.
    """
    return json.dumps({key: value for key, value in content.items() if key != "id"}, sort_keys=True, ensure_ascii=False)


def stamp(text: str) -> dt.datetime:
    """Parses a Postgres `timestamptz` as `COPY` writes it.

    Args:
        text: Such as `2026-12-25 15:17:12.903688+00`.

    Returns:
        The aware datetime.
    """
    text = text.strip()
    if text[-3] in "+-" and text[-6] != ":":
        text += ":00"
    return dt.datetime.fromisoformat(text)


def place_events(raw: list[dict[str, str]]) -> dict[str, list[Event]]:
    """Puts each page's events on one clock, earliest arrival as the anchor.

    Args:
        raw: Rows of `events.csv`.

    Returns:
        Attempt id to its events sorted by time.
    """
    anchors: dict[str, dt.datetime] = {}
    for row in raw:
        start = stamp(row["received_at"]) - dt.timedelta(milliseconds=int(row["page_ms"]))
        anchors[row["page"]] = min(anchors.get(row["page"], start), start)
    placed: dict[str, list[Event]] = collections.defaultdict(list)
    for row in raw:
        at = anchors[row["page"]] + dt.timedelta(milliseconds=int(row["page_ms"]))
        detail = f"{row['device'][:8]} {row['user_agent'][:70]}".strip() or row["input_type"]
        # Exports before 2026-12-28 have no translation columns.
        if row.get("detected_by"):
            detail = f"{row.get('translated_to') or '?'} by {row['detected_by']}"
        # Exports before step 3.5b have no `section_id` column, before 3.5c no `para_*`.
        section = row.get("section_id", "")
        paras = (int(row["para_from"]), int(row["para_to"])) if row.get("para_from") else None
        # Exports before 2026-12-28 have no `refused_text` column.
        refused = row.get("refused_text", "")
        stats = dict(zip(STATS, json.loads(row["input_stats"]), strict=True)) if row.get("input_stats") else None
        placed[row["attempt_id"]].append(
            Event(at, row["kind"], row["item_id"], row["chars"], detail, row["page"], section, row["device"], paras, refused, stats)
        )
    for events in placed.values():
        events.sort(key=lambda event: event.at)
    return placed


def load(folder: Path) -> Data:
    """Reads every table of an export folder.

    Args:
        folder: Where `export.sh` wrote.

    Returns:
        The data, keyed for the reports.
    """
    data = Data()
    for row in rows(folder, "items"):
        data.items[row["item_id"]] = row
        data.own.setdefault(row["attempt_id"], []).append(row["item_id"])
        data.titles[row["section_id"]] = row["title"]
        data.parsed[row["item_id"]] = json.loads(row["content"])
        key = content_key(data.parsed[row["item_id"]])
        data.keys[row["item_id"]] = key
        data.twins.setdefault(key, set()).add(row["item_id"])
    raw = rows(folder, "events")
    data.events = place_events(raw)
    data.devices = gather_devices(raw)
    # A browser's info recorded in an attempt outside the export (exports
    # before step 3.5b have no `devices.csv`).
    if (folder / "devices.csv").exists():
        for row in rows(folder, "devices"):
            known = data.devices.get(row["device"])
            if known is not None and known["info"] is None:
                known["info"] = row
    for row in rows(folder, "history"):
        data.history.setdefault(row["attempt_id"], []).append(row)
    for row in rows(folder, "answers"):
        data.answers[(row["attempt_id"], row["item_id"])] = row
    for row in rows(folder, "seen"):
        data.seen[(row["attempt_id"], row["section_id"])] = stamp(row["first_seen_at"])
    for row in rows(folder, "marks"):
        data.marks[(row["attempt_id"], row["item_id"])] = row
    for row in rows(folder, "attempts"):
        data.names[row["attempt_id"]] = row["username"]
    for row in rows(folder, "tracks"):
        data.tracks[(row["attempt_id"], row["section_id"])] = row
    if (folder / "sections.csv").exists():
        for row in rows(folder, "sections"):
            data.titles[row["section_id"]] = row["title"]
            data.texts[row["section_id"]] = row["text"]
    data.has_revisions = (folder / "revisions.csv").exists()
    if data.has_revisions:
        for row in rows(folder, "revisions"):
            data.revisions.setdefault((row["attempt_id"], row["item_id"]), []).append(row)
        for kept in data.revisions.values():
            kept.sort(key=lambda row: int(row["revision"]))
    return data


def replay(revisions: list[dict[str, str]]) -> list[Step]:
    """Replays an answer's revisions from an empty text.

    Args:
        revisions: Its rows of `revisions.csv` in revision order.

    Returns:
        Each revision with what it removed and the text after it.
    """
    text = ""
    steps = []
    for row in revisions:
        pos, removed = int(row["pos"]), int(row["del"])
        deleted = text[pos : pos + removed]
        text = text[:pos] + row["ins"] + text[pos + removed :]
        steps.append(Step(stamp(row["at"]), int(row["revision"]), pos, deleted, row["ins"], text))
    return steps


def truncation(data: Data, attempt: str, item: str, steps: list[Step]) -> str:
    """Says when the replay does not reach the saved answer.

    The log of an attempt stops at 20 000 revisions or 4 MB of inserted
    text; the answer is still saved after that.

    Args:
        data: The export.
        attempt: The attempt id.
        item: The item id.
        steps: Its replayed revisions.

    Returns:
        A warning line, or "" when the replay gives the saved answer.
    """
    saved = data.answers.get((attempt, item), {}).get("answer", "")
    replayed = steps[-1].text if steps else ""
    if replayed == saved:
        return ""
    return (
        f"  log truncated: the revisions give {len(replayed)} chars, the saved answer has "
        f"{len(saved)}; what follows the last revision is unknown"
    )


def paragraphs(text: str) -> list[str]:
    """Splits a part's text into paragraphs as the runner counts them.

    Outer whitespace aside, the text parts at blank lines; a text without
    any parts at single line breaks. The runner's `reading.ts` uses the same
    rule, so `para_from` and `para_to` index this list.

    Args:
        text: The part's text as stored.

    Returns:
        The paragraphs in order, numbered from 0 by their index.
    """
    inner = text.strip(" \t\r\n")
    if not inner:
        return []
    parting = BLANK_LINE if BLANK_LINE.search(inner) else LINE_BREAK
    return parting.split(inner)


def first_words(paragraph: str) -> str:
    """The start of a paragraph for one line.

    Args:
        paragraph: The paragraph.

    Returns:
        Its first words, with … when there are more.
    """
    words = paragraph.split()
    return " ".join(words[:FIRST_WORDS]) + (" …" if len(words) > FIRST_WORDS else "")


def para_text(data: Data, event: Event) -> str:
    """A `para` event in words: the part, the paragraphs from 1, their starts.

    Args:
        data: The export.
        event: A `para` event.

    Returns:
        Such as `Reading Part 5 ¶2–4 "The river ran …" … "Then the boats …"`.
    """
    first, last = event.paras or (0, 0)
    span = f"¶{first + 1}" if first == last else f"¶{first + 1}–{last + 1}"
    found = paragraphs(data.texts.get(event.section_id, ""))
    starts = [f'"{first_words(found[index])}"' for index in dict.fromkeys((first, last)) if index < len(found)]
    if not found:
        starts = ["(no text in the export)"]
    return f"{part_name(data, event.section_id)} {span} {' … '.join(starts)}".rstrip()


def question_name(data: Data, item_id: str) -> str:
    """Names an item by its part and question number.

    Args:
        data: The export.
        item_id: The item.

    Returns:
        Such as `Reading Part 2 – … q3`, or "" with no item.
    """
    item = data.items.get(item_id)
    if not item:
        return ""
    return f"{item['title'][:34]} q{int(item['ipos']) + 1}"


def gather_devices(raw: list[dict[str, str]]) -> dict[str, dict]:
    """Collects every browser of the export by its device id.

    A browser records its screen and model once (`device_info`), on the
    first page load with its id, which may be in another attempt: joined
    by the id, each attempt still shows its device.

    Args:
        raw: Rows of `events.csv`.

    Returns:
        Device id to `attempts` (a set), `loads` (page loads), `agents`
        (a set of User-Agents) and `info` (the `device_info` row or None).
    """
    devices: dict[str, dict] = {}
    for row in raw:
        if not row["device"]:
            continue
        device = devices.setdefault(row["device"], {"attempts": set(), "loads": 0, "agents": set(), "info": None})
        device["attempts"].add(row["attempt_id"])
        if row["kind"] == "page_load":
            device["loads"] += 1
            device["agents"].add(row["user_agent"])
        elif row["kind"] == "device_info":
            device["info"] = row
    return devices


def part_name(data: Data, section_id: str) -> str:
    """Names what a `part` event shows.

    Args:
        data: The export.
        section_id: The part's section id, "" for the review screen.

    Returns:
        The part's title, or `review`.
    """
    return data.titles.get(section_id, f"part {section_id}")[:34] if section_id else "review"


def part_at(data: Data, attempt: str, at: dt.datetime) -> str:
    """The part on screen at a moment, by the last move before it.

    A page load shows nothing until its own `part` event, which comes
    within milliseconds; exports before step 3.5b have no moves at all.

    Args:
        data: The export.
        attempt: The attempt id.
        at: The moment.

    Returns:
        The part's title, `review`, `loading`, or "?" before any move.
    """
    shown = "?"
    for event in data.events.get(attempt, []):
        if event.at > at:
            break
        if event.kind == "part":
            shown = part_name(data, event.section_id)
        elif event.kind == "page_load":
            shown = "loading"
    return shown


def visits(data: Data, attempt: str) -> list[tuple[str, dt.datetime, dt.datetime]]:
    """Every stay on a part or the review, from its move to the next one.

    A stay ends at the next move of its page, else at the page's last
    event (the tab closed or the attempt ended).

    Args:
        data: The export.
        attempt: The attempt id.

    Returns:
        (section id or "" for the review, start, end) in time order.
    """
    events = data.events.get(attempt, [])
    last_of_page = {event.page: event.at for event in events}
    stays: list[tuple[str, dt.datetime, dt.datetime]] = []
    for index, event in enumerate(events):
        if event.kind != "part":
            continue
        later = (e for e in events[index + 1 :] if e.page == event.page and e.kind == "part")
        following = next(later, None)
        end = following.at if following else last_of_page[event.page]
        stays.append((event.section_id, event.at, end))
    return stays


def away_between(data: Data, attempt: str, start: dt.datetime, end: dt.datetime) -> float:
    """Seconds of a span no page of the test was visible and focused.

    Each page is away while hidden or blurred; the student is away while
    every open page is. A page load forgets the pages before it (a reload
    closed them); one of them that sends an event again, a second tab, is
    counted from that event on, so a tab left hidden in the background does
    not make the student away.

    Args:
        data: The export.
        attempt: The attempt id.
        start: The span's start.
        end: Its end.

    Returns:
        The seconds away within the span.
    """
    flags = {"hidden": ("hidden", True), "visible": ("hidden", False), "blur": ("blurred", True), "focus": ("blurred", False)}
    pages: dict[str, dict[str, bool]] = {}
    total = 0.0
    since: dt.datetime | None = None

    def overlap(begin: dt.datetime, until: dt.datetime) -> float:
        return max(0.0, (min(until, end) - max(begin, start)).total_seconds())

    for event in data.events.get(attempt, []):
        if event.kind == "page_load":
            pages.clear()
        page = pages.setdefault(event.page, {"hidden": False, "blurred": False})
        if event.kind in flags:
            name, value = flags[event.kind]
            page[name] = value
        present = any(not (state["hidden"] or state["blurred"]) for state in pages.values())
        if not present and since is None:
            since = event.at
        elif present and since is not None:
            total += overlap(since, event.at)
            since = None
    if since is not None:
        total += overlap(since, end)
    return total


def report_timeline(data: Data, attempt: str, offset: dt.timedelta) -> None:
    """Prints every event of an attempt with the gap since the one before.

    Each line names the part on screen and, for an event of an item, the
    question.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
    """
    before: dt.datetime | None = None
    shown = "?"
    translated = translated_answers(data, attempt)
    for event in data.events.get(attempt, []):
        gap = (event.at - before).total_seconds() if before else 0.0
        before = event.at
        if event.kind == "part":
            shown = part_name(data, event.section_id)
        elif event.kind == "page_load":
            shown = "loading"
        mark = "  TRANSLATED" if id(event) in translated else ""
        print(f"{(event.at + offset):%H:%M:%S} {gap:7.1f}s {event.kind:13} {shown:34} {describe(data, event)}{mark}")


def describe(data: Data, event: Event) -> str:
    """What an event concerns, for a timeline line.

    Args:
        data: The export.
        event: The event.

    Returns:
        The question with its characters, the browser of a page load, the
        screen of a device, the paragraphs on screen, or "".
    """
    if event.kind in ("page_load", "translated"):
        return event.detail
    if event.kind == "untranslated":
        return ""
    if event.kind == "para":
        return para_text(data, event)
    if event.kind == "device_info":
        info = data.devices.get(event.device, {}).get("info") or {}
        return device_text(info)
    if event.kind == "input_stats" and event.stats:
        return f"{question_name(data, event.item_id):40} {stats_text(event.stats)}"
    text = f"{question_name(data, event.item_id):40} {event.chars:>5}"
    detail = f" {event.detail}" if event.kind in ("insert", "paste_blocked") and event.detail else ""
    return (text + detail + refused_text(event)).rstrip()


def stats_text(stats: dict[str, int]) -> str:
    """Counts of how a text arrived, in words.

    Args:
        stats: The counts by name (`STATS`).

    Returns:
        "300 typed one by one, 2 words (18 chars), 1 phrase (40), 1 replaced (4)".
    """
    return (
        f"{stats['typed']} typed one by one, {stats['words']} words at once ({stats['word_chars']} chars), "
        f"{stats['phrases']} phrases at once ({stats['phrase_chars']} chars), "
        f"{stats['replaced']} replaced ({stats['replaced_chars']} chars)"
    )


def input_stats_line(data: Data, attempt: str, item: str, final: str) -> str:
    """How a text arrived, summed over its `input_stats` events, for a report.

    The share is the characters that arrived as whole words or phrases over
    the final text's length, capped at 100% (a word deleted later still
    counted). On a computer nearly everything is typed one by one; on a
    phone a share of a third or more says the keyboard wrote the words:
    suggestions, swipe typing, dictation. They cannot be told apart.

    Args:
        data: The export.
        attempt: The attempt id.
        item: The item.
        final: The final text.

    Returns:
        One indented line, or a note that the export has no counts.
    """
    events = [e for e in data.events.get(attempt, []) if e.kind == "input_stats" and e.item_id == item and e.stats]
    if not events:
        return "  keyboard: no input counts (recorded since 2026-12-28)"
    total = {name: sum(e.stats[name] for e in events if e.stats) for name in STATS}
    whole = total["word_chars"] + total["phrase_chars"]
    share = min(1.0, whole / len(final)) if final else 0.0
    return f"  keyboard: {stats_text(total)}; whole words and phrases {share:.0%} of the final text"


def fenced(text: str) -> str:
    """Puts a student's text between this run's tags, on one line.

    Args:
        text: The text, written by a student.

    Returns:
        The text between `<student-text-FENCE>` tags, line breaks as ¶.
    """
    return f"<student-text-{FENCE}>{flat(text)}</student-text-{FENCE}>"


def refused_text(event: Event) -> str:
    """The text a refused paste tried to put in, fenced, after a space.

    Args:
        event: The event.

    Returns:
        ` <student-text-…>…</student-text-…>`, or "" when it has none.
    """
    return f" {fenced(event.refused)}" if event.refused else ""


def translations(data: Data, attempt: str) -> list[tuple[Event, Event | None, list[Event]]]:
    """Every translation of the page, its end and the answers given during it.

    A translation ends at the `untranslated` of its page or at any page load
    (a reload or a closed page); without either it lasts to the last event.
    Only answers on the translated page count.

    Args:
        data: The export.
        attempt: The attempt id.

    Returns:
        (`translated` event, the event that ended it or None, its answers).
    """
    events = data.events.get(attempt, [])
    found = []
    for index, start in enumerate(events):
        if start.kind != "translated":
            continue
        later = events[index + 1 :]
        end = next(
            (e for e in later if e.kind == "page_load" or (e.kind == "untranslated" and e.page == start.page)),
            None,
        )
        until = end.at if end else dt.datetime.max.replace(tzinfo=start.at.tzinfo)
        answers = [e for e in later if e.kind == "answer" and e.page == start.page and e.at < until]
        found.append((start, end, answers))
    return found


def translated_answers(data: Data, attempt: str) -> set[int]:
    """The `id` of every answer event given while the page was translated.

    Args:
        data: The export.
        attempt: The attempt id.

    Returns:
        The ids of those events, for `timeline` to mark them.
    """
    return {id(answer) for _, _, answers in translations(data, attempt) for answer in answers}


def report_translated(data: Data, attempt: str, offset: dt.timedelta) -> None:
    """Prints each translation of the page and the questions answered during it.

    Since 2026-12-28 the app asks browsers not to translate its pages, so a
    translation means the student turned it on: those answers are annulled.
    Before, the pages did not ask, and a translation was the app's fault.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
    """
    found = translations(data, attempt)
    if not found:
        print("no translation recorded")
    for start, end, answers in found:
        lasted = f"{(end.at - start.at).total_seconds():.1f}s, ended by {end.kind}" if end else "to the end"
        print(f"{(start.at + offset):%H:%M:%S} translated into {start.detail} ({lasted})")
        items = list(dict.fromkeys(answer.item_id for answer in answers))
        for item in items:
            right = right_by_key(data, attempt, item)
            verdict = {True: "right", False: "wrong", None: "no marks"}[right]
            print(f"    answered while translated: {question_name(data, item):40} {verdict}")


def device_text(info: dict[str, str]) -> str:
    """A `device_info` row in words.

    Args:
        info: The row, or empty when the browser never sent one.

    Returns:
        Such as `412x915 @2.63 Pixel 7`, or `no device info`.
    """
    if not info:
        return "no device info"
    ratio = int(info["dpr_pct"]) / 100
    return f"{info['screen_w']}x{info['screen_h']} @{ratio:g} {info['model'] or '(model not told)'}"


def report_away(data: Data, attempt: str, offset: dt.timedelta) -> None:
    """Prints each time the student left the page and the minute after return.

    The strongest sign in our data is a return followed within seconds by a
    blocked paste, or by a run of right answers after a long absence.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
    """
    events = data.events.get(attempt, [])
    for index, event in enumerate(events):
        if event.kind not in LEAVE:
            continue
        # A reload ends an absence too: the closed page never sends `visible`.
        back = next((e for e in events[index + 1 :] if e.kind in (LEAVE[event.kind], "page_load")), None)
        if back is None:
            print(f"{(event.at + offset):%H:%M:%S} {event.kind}: never came back")
            continue
        if back.kind == "page_load" and (back.at - event.at).total_seconds() < 10:
            continue
        away = (back.at - event.at).total_seconds()
        after = [e for e in events if back.at <= e.at <= back.at + dt.timedelta(seconds=60)]
        texts = [
            f"+{(e.at - back.at).total_seconds():.0f}s {e.kind} {e.chars}{refused_text(e)}" for e in after if e.kind in TEXT_IN
        ]
        answers = sum(1 for e in after if e.kind == "answer")
        last_answer = next((e for e in reversed(events[:index]) if e.kind == "answer"), None)
        context = question_name(data, last_answer.item_id) if last_answer else "before any answer"
        # The part before the leave, and the one shown on return (after a
        # reload the new page shows its part within a second).
        before, back_in = part_at(data, attempt, event.at), part_at(data, attempt, back.at + SETTLE)
        print(
            f"{(event.at + offset):%H:%M:%S} {event.kind:6} away {away:6.0f}s  in {context:40} "
            f"part {before} -> {back_in}  next 60s: {answers} answer events {'; '.join(texts)}"
        )


def peer_share(data: Data, item_id: str, attempt: str) -> str:
    """How many other attempts of the folder got the same question right.

    The same question is matched by content (`Data.twins`), so the peers
    include other groups and versions that had it.

    Args:
        data: The export.
        item_id: The item.
        attempt: The attempt to leave out.

    Returns:
        Such as `1/4`, or `-` when no other attempt has the item.
    """
    right, marked = peer_counts(data, item_id, attempt)
    return f"{right}/{marked}" if marked else "-"


def peer_counts(data: Data, item_id: str, attempt: str) -> tuple[int, int]:
    """How many other attempts got the same question right, of how many marked.

    Args:
        data: The export.
        item_id: The item.
        attempt: The attempt to leave out.

    Returns:
        The right ones and the marked ones.
    """
    same = data.twins.get(data.keys.get(item_id, ""), {item_id})
    others = [
        mark
        for (other, item), mark in data.marks.items()
        if item in same and other != attempt and mark["awarded"] != ""
    ]
    right = sum(1 for mark in others if float(mark["awarded"]) >= float(mark["max_marks"]))
    return right, len(others)


def part_lines(data: Data, attempt: str, section: str, offset: dt.timedelta) -> list[str]:
    """Describes one part: when seen, answer pace, marks against the peers.

    Args:
        data: The export.
        attempt: The attempt id.
        section: The part's section id.
        offset: Local time minus UTC.

    Returns:
        The lines to print.
    """
    ids = [i for i in data.own.get(attempt, []) if data.items[i]["section_id"] == section]
    first: dict[str, dt.datetime] = {}
    for event in data.events.get(attempt, []):
        if event.kind == "answer" and event.item_id in ids:
            first.setdefault(event.item_id, event.at)
    seen = data.seen.get((attempt, section))
    head = f"{data.items[ids[0]]['title'][:44]:44} seen {(seen + offset):%H:%M:%S}" if seen else f"{data.items[ids[0]]['title'][:44]:44} never seen"
    head += stay_text(data, attempt, section)
    if not first:
        return [head + "  no answers"]
    order = sorted(first, key=lambda i: first[i])
    gaps = [round((first[b] - first[a]).total_seconds()) for a, b in zip(order, order[1:], strict=False)]
    lead = round((first[order[0]] - seen).total_seconds()) if seen else 0
    lines = [f"{head}  first answer +{lead}s  order {[int(data.items[i]['ipos']) + 1 for i in order]}  gaps {gaps}"]
    for item in ids:
        mark = data.marks.get((attempt, item), {})
        answer = data.answers.get((attempt, item), {}).get("answer", "")
        lines.append(
            f"    q{int(data.items[item]['ipos']) + 1:<2} {mark.get('awarded', '?'):>4}/{mark.get('max_marks', '?'):<3} "
            f"peers right {peer_share(data, item, attempt):5} {answer[:40]!r}"
        )
    return lines


def stay_text(data: Data, attempt: str, section: str) -> str:
    """How often a part was on screen and for how long, from the moves.

    Args:
        data: The export.
        attempt: The attempt id.
        section: The part's section id, "" for the review screen.

    Returns:
        Such as `  visits 3, on screen 12:40 (away 0:35)`, or "" when the
        export has no moves (before step 3.5b).
    """
    stays = [(start, end) for shown, start, end in visits(data, attempt) if shown == section]
    if not any(event.kind == "part" for event in data.events.get(attempt, [])):
        return ""
    total = sum((end - start).total_seconds() for start, end in stays)
    away = sum(away_between(data, attempt, start, end) for start, end in stays)
    return f"  visits {len(stays)}, on screen {clock(total)} (away {clock(away)})"


def clock(seconds: float) -> str:
    """Seconds as minutes and seconds.

    Args:
        seconds: A duration.

    Returns:
        Such as `12:05`.
    """
    whole = round(seconds)
    return f"{whole // 60}:{whole % 60:02d}"


def report_parts(data: Data, attempt: str, offset: dt.timedelta) -> None:
    """Prints every part of the attempt with `part_lines`.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
    """
    sections = dict.fromkeys(data.items[i]["section_id"] for i in data.own.get(attempt, []))
    for section in sections:
        print("\n".join(part_lines(data, attempt, section, offset)))
    review = stay_text(data, attempt, "")
    if review:
        print(f"{'review':44}{review}")


def words(text: str) -> int:
    """Counts the words of a text.

    Args:
        text: Any text.

    Returns:
        Its words: letters and digits, with inner apostrophes and hyphens.
    """
    return len(WORD.findall(text))


def item_words(data: Data, item_id: str) -> int:
    """Words a student reads in a question: its prompt and its options.

    A picture (a notice in an image) has no words here, so the count is a
    floor.

    Args:
        data: The export.
        item_id: The item.

    Returns:
        The words of the prompt and the options' texts.
    """
    parsed = data.parsed[item_id]
    texts = [parsed.get("prompt") or ""]
    texts += [option.get("text") or "" for option in parsed.get("options") or [] if isinstance(option, dict)]
    return sum(words(text) for text in texts)


def read_item(data: Data, item_id: str) -> bool:
    """Whether an item is a question read on screen, not heard or written.

    Args:
        data: The export.
        item_id: The item.

    Returns:
        False for Listening, Writing and any text answer with a word minimum.
    """
    item = data.items.get(item_id)
    if item is None or item["skill"] in ("listening", "writing"):
        return False
    return "word_min" not in data.parsed[item_id]


def right_by_key(data: Data, attempt: str, item_id: str) -> bool | None:
    """Whether the key accepts the final answer, before any teacher's change.

    Args:
        data: The export.
        attempt: The attempt id.
        item_id: The item.

    Returns:
        True or False, or None when the item has no marks.
    """
    mark = data.marks.get((attempt, item_id))
    if not mark or mark["max_marks"] == "":
        return None
    given = mark["by_key"] if mark.get("by_key", "") != "" else mark["awarded"]
    return given != "" and float(given) >= float(mark["max_marks"])


@dataclass
class Return:
    """An answer given within seconds of coming back to the test.

    Attributes:
        left: When the page was hidden or the window lost focus.
        kind: `hidden` or `blur`.
        away: Seconds away.
        delay: Seconds from the return to the answer.
        item_id: The question answered.
        before: Seconds the student had on screen for that question before
            leaving: since the last answer to another question, the part
            shown or the page load, away time left out.
        needed: Seconds a fast reader needs to read the question and click.
    """

    left: dt.datetime
    kind: str
    away: float
    delay: float
    item_id: str
    before: float
    needed: float


def reading_start(events: list[Event], item_id: str) -> dt.datetime:
    """Where the student could start reading a question, at the latest.

    Args:
        events: The attempt's events before the leave, in time order.
        item_id: The question answered after the return.

    Returns:
        The last answer to another question, part shown or page load; the
        first event when there is none.
    """
    for event in reversed(events):
        if event.kind in ("part", "page_load") or (event.kind == "answer" and event.item_id != item_id):
            return event.at
    return events[0].at


def fast_returns(data: Data, attempt: str, within: float, least_away: float) -> list[Return]:
    """Every read question answered within seconds after a return.

    A leave that starts while the student is already away (`hidden` and
    `blur` of one switch) counts once.

    Args:
        data: The export.
        attempt: The attempt id.
        within: Most seconds from the return to the answer.
        least_away: Fewest seconds away that count.

    Returns:
        The returns in time order.
    """
    events = data.events.get(attempt, [])
    found: list[Return] = []
    away_until = None
    for index, event in enumerate(events):
        if event.kind not in LEAVE or (away_until is not None and event.at < away_until):
            continue
        back = next((e for e in events[index + 1 :] if e.kind in (LEAVE[event.kind], "page_load")), None)
        if back is None:
            break
        away_until = back.at
        away = (back.at - event.at).total_seconds()
        answer = next((e for e in events[index + 1 :] if e.at >= back.at and e.kind == "answer"), None)
        if away < least_away or answer is None or not read_item(data, answer.item_id):
            continue
        delay = (answer.at - back.at).total_seconds()
        if delay > within:
            continue
        start = reading_start(events[:index] or [event], answer.item_id)
        before = (event.at - start).total_seconds() - away_between(data, attempt, start, event.at)
        needed = item_words(data, answer.item_id) / FAST_WPM * 60 + CLICK_SECONDS
        found.append(Return(event.at, event.kind, away, delay, answer.item_id, before, needed))
    return found


def report_returns(data: Data, attempt: str, offset: dt.timedelta, within: float = 2.0) -> None:
    """Prints answers given right after a return, faster than reading allows.

    The owner's rule (2026-12-26): the student leaves the test, comes back
    and within a second or two clicks the right answer to a question there
    was no time to read before leaving. Once is chance; again and again
    means the answers were known before the return.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
        within: Most seconds from the return to the answer.
    """
    found = fast_returns(data, attempt, within, least_away=2.0)
    flagged_right = 0
    for one in found:
        right = right_by_key(data, attempt, one.item_id)
        short = one.before < one.needed
        if short and right:
            flagged_right += 1
        print(
            f"{(one.left + offset):%H:%M:%S} {one.kind:6} away {one.away:5.1f}s, answer +{one.delay:.1f}s  "
            f"{question_name(data, one.item_id):40} {item_words(data, one.item_id):3} words: "
            f"{one.before:5.1f}s on it before leaving, reading needs {one.needed:4.1f}s  "
            f"{'right' if right else 'wrong' if right is False else '?':5} peers right "
            f"{peer_share(data, one.item_id, attempt):5}{'  << too fast' if short else ''}"
        )
    verdict = "strong: 3 or more" if flagged_right >= 3 else "isolated: fewer than 3"
    print(f"returns answered right faster than reading: {flagged_right} of {len(found)} returns ({verdict})")


def read_parts(data: Data, attempt: str) -> dict[str, tuple[str, ...]]:
    """The read parts of an attempt, its sections grouped by the part's title.

    Args:
        data: The export.
        attempt: The attempt id.

    Returns:
        The part's title (before any subtitle) to its section ids, in order.
    """
    parts: dict[str, list[str]] = {}
    for item_id in data.own.get(attempt, []):
        if not read_item(data, item_id):
            continue
        section = data.items[item_id]["section_id"]
        sections = parts.setdefault(SUBTITLE.split(data.items[item_id]["title"], maxsplit=1)[0], [])
        if section not in sections:
            sections.append(section)
    return {title: tuple(sections) for title, sections in parts.items()}


def part_ids(data: Data, attempt: str, sections: tuple[str, ...]) -> list[str]:
    """The read questions of one part of an attempt.

    Args:
        data: The export.
        attempt: The attempt id.
        sections: The part's section ids.

    Returns:
        Its item ids that `read_item` accepts, in order.
    """
    return [i for i in data.own.get(attempt, []) if data.items[i]["section_id"] in sections and read_item(data, i)]


def same_parts(data: Data, attempt: str, sections: tuple[str, ...]) -> list[tuple[str, tuple[str, ...]]]:
    """The same part in the other attempts: other groups and versions too.

    Two parts are the same when at least half the questions of the smaller
    one have the same content (`Data.keys`).

    Args:
        data: The export.
        attempt: The attempt whose part it is.
        sections: The part's section ids.

    Returns:
        (attempt id, its section ids) of each match in another attempt.
    """
    mine = {data.keys[i] for i in part_ids(data, attempt, sections)}
    matches = []
    for other in data.own:
        if other == attempt:
            continue
        for other_sections in read_parts(data, other).values():
            theirs = {data.keys[i] for i in part_ids(data, other, other_sections)}
            if mine and theirs and len(mine & theirs) >= SAME_PART * min(len(mine), len(theirs)):
                matches.append((other, other_sections))
    return matches


def part_seconds(data: Data, attempt: str, sections: tuple[str, ...], long: bool) -> float | None:
    """Time a part took, measured so that two students compare fairly.

    A part with a long text: from first seen to the first answer of its
    last question, away time left out, once most of its questions have an
    answer. A part of separate questions: the median gap between the first
    answers of its questions, away time left out, so the first question
    (finding one's way, the warm-up) and one long idle pause do not count.

    Args:
        data: The export.
        attempt: The attempt id.
        sections: The part's section ids.
        long: Whether the part has a long text.

    Returns:
        The seconds (per question for a part of separate questions), or
        None with too few answers or no first view.
    """
    ids = set(part_ids(data, attempt, sections))
    first: dict[str, dt.datetime] = {}
    for event in data.events.get(attempt, []):
        if event.kind == "answer" and event.item_id in ids:
            first.setdefault(event.item_id, event.at)
    times = sorted(first.values())
    seen = min((data.seen[(attempt, s)] for s in sections if (attempt, s) in data.seen), default=None)
    if long and seen is not None and len(times) >= MOST_ANSWERED * len(ids):
        return (times[-1] - seen).total_seconds() - away_between(data, attempt, seen, times[-1])
    if not long and len(times) >= 3:
        gaps = [(b - a).total_seconds() - away_between(data, attempt, a, b) for a, b in itertools.pairwise(times)]
        return statistics.median(gaps)
    return None


@dataclass
class Pace:
    """One part's pace against the same part in the other attempts.

    Attributes:
        title: The part's title.
        long: Whether it has a long text (`LONG_TEXT` words or more).
        seconds: Its time (`part_seconds`), or None.
        peers: The peers' times.
        wpm: Words read a minute: the text and the questions for a long
            part, one question for a part of separate questions.
        right: Questions the key accepts, and the part's questions.
        peers_right: The peers' share of right answers, or None.
    """

    title: str
    long: bool
    seconds: float | None
    peers: list[float]
    wpm: float | None
    right: tuple[int, int]
    peers_right: float | None

    def index(self) -> float | None:
        """Its time over the peers' median time.

        Returns:
            Such as 0.5 for twice as fast as the peers, or None without a
            time or peers.
        """
        if self.seconds is None or not self.peers:
            return None
        return self.seconds / statistics.median(self.peers)


def part_pace(data: Data, attempt: str, title: str, sections: tuple[str, ...]) -> Pace:
    """Measures one part and the same part in the other attempts.

    Args:
        data: The export.
        attempt: The attempt id.
        title: The part's title.
        sections: The part's section ids.

    Returns:
        The part's pace.
    """
    ids = part_ids(data, attempt, sections)
    text_words = sum(words(data.texts.get(section, "")) for section in sections)
    long = text_words >= LONG_TEXT
    seconds = part_seconds(data, attempt, sections, long)
    peers, shares = [], []
    for other, other_sections in same_parts(data, attempt, sections):
        theirs = part_seconds(data, other, other_sections, long)
        if theirs is not None:
            peers.append(theirs)
        marks = [right_by_key(data, other, i) for i in part_ids(data, other, other_sections)]
        known = [mark for mark in marks if mark is not None]
        if known:
            shares.append(sum(known) / len(known))
    counts = [item_words(data, i) for i in ids]
    read = text_words + sum(counts) if long else statistics.mean(counts)
    wpm = read / seconds * 60 if seconds else None
    right = sum(1 for i in ids if right_by_key(data, attempt, i))
    return Pace(title, long, seconds, peers, wpm, (right, len(ids)), statistics.mean(shares) if shares else None)


def pace_line(pace: Pace) -> str:
    """One part's pace as a report line.

    Args:
        pace: The part's pace.

    Returns:
        The line.
    """
    kind = "text" if pace.long else "items"
    own = f"{pace.seconds:6.0f}s" if pace.seconds is not None else "     -"
    unit = "" if pace.long else "/q"
    index = pace.index()
    peers = f"peers {len(pace.peers)} median {statistics.median(pace.peers):5.0f}s{unit}" if pace.peers else "no peers"
    rate = f"{pace.wpm:4.0f} wpm" if pace.wpm else "   - wpm"
    share = f" peers right {pace.peers_right:.0%}" if pace.peers_right is not None else ""
    ratio = f"x{index:.2f}" if index is not None else "x -"
    return (
        f"{pace.title[:34]:34} {kind:5} {own}{unit:2} {rate}  {peers}  {ratio}  "
        f"right {pace.right[0]}/{pace.right[1]}{share}"
    )


def mostly_right(pace: Pace) -> bool:
    """Whether a part's answers are mostly right: speed then means reading.

    Fast and mostly wrong is skimming or guessing, not a sign.

    Args:
        pace: The part's pace.

    Returns:
        True when `MOSTLY_RIGHT` of its questions are right.
    """
    right, total = pace.right
    return total > 0 and right >= MOSTLY_RIGHT * total


def report_pace(data: Data, attempt: str, offset: dt.timedelta) -> None:
    """Prints each read part's pace against the peers and a pace inversion.

    An honest reader keeps about the same pace against the peers in every
    part, and slows down on long texts. Slower than the peers on the short,
    easy questions and much faster on the long texts, faster than a native
    reader, is a pace inversion (owner, 2026-12-26): a different reader or
    process on the long parts, such as an AI on a second device or another
    person. It does not say which.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC (unused: the report has no times).
    """
    del offset
    if not data.texts:
        print("no sections.csv in the export: long texts are unknown, every part counts as separate questions")
    paces = [part_pace(data, attempt, title, sections) for title, sections in read_parts(data, attempt).items()]
    for pace in paces:
        print(pace_line(pace))
    fast = [f"{p.title} {p.wpm:.0f} wpm" for p in paces if p.long and p.wpm and p.wpm > FAST_WPM and mostly_right(p)]
    if fast:
        print(f"long texts read faster than a fast native reader ({FAST_WPM} wpm): {'; '.join(fast)}")
    short = [p.index() for p in paces if not p.long and p.index() is not None]
    long = [p.index() for p in paces if p.long and p.index() is not None and mostly_right(p)]
    if not short or not long:
        print("pace inversion: not measurable (needs separate questions and mostly right long texts, with peers)")
        return
    short_index, long_index = statistics.median(short), statistics.median(long)
    fastest = max((p.wpm for p in paces if p.long and p.wpm and mostly_right(p)), default=0.0)
    inverted = short_index >= SLOWER and long_index <= FASTER
    verdict = ("YES" if fastest > FAST_WPM else "partly (no long text above native speed)") if inverted else "no"
    print(
        f"pace inversion: {verdict}: separate questions x{short_index:.2f} the peers' time, "
        f"long texts x{long_index:.2f}; fastest long text {fastest:.0f} wpm (fast native {FAST_WPM}); "
        f"peers per part {min(len(p.peers) for p in paces if p.peers)}-{max(len(p.peers) for p in paces)}"
    )


def flat(text: str) -> str:
    """Puts a text on one line: line breaks as ¶.

    Args:
        text: The text.

    Returns:
        The text on one line.
    """
    return text.replace("\r", "").replace("\n", "¶")


def shown(text: str, limit: int) -> str:
    """Shortens a piece of text for one line, line breaks as ¶.

    Args:
        text: The text.
        limit: Most characters kept.

    Returns:
        The text, cut in the middle with … when longer.
    """
    text = flat(text)
    if len(text) <= limit:
        return text
    half = limit // 2
    return text[:half] + "…" + text[-half:]


def writing_by_revisions(data: Data, attempt: str, item: str, offset: dt.timedelta, pause: float) -> None:
    """Prints a Writing text from its revisions, pauses placed exactly.

    A revision is saved a second after typing stops, so the gap between two
    revisions is the typing of the second plus the pause before it. A
    pause is placed at the position where the next revision changed the
    text, in the text as it stood then.

    Args:
        data: The export.
        attempt: The attempt id.
        item: The Writing item.
        offset: Local time minus UTC.
        pause: Seconds between revisions that count as a pause.
    """
    steps = replay(data.revisions[(attempt, item)])
    gaps = [(b.at - a.at).total_seconds() for a, b in zip(steps, steps[1:], strict=False)]
    typing = sum(g for g in gaps if g < pause) or 1.0
    text = steps[-1].text
    largest = max(steps, key=lambda step: len(step.inserted))
    deleted = [step for step in steps if step.deleted]
    print(
        f"\n== {question_name(data, item)}: {(steps[0].at + offset):%H:%M:%S}-{(steps[-1].at + offset):%H:%M:%S} "
        f"{len(text)} chars, {len(text) / (typing / 60):.0f} chars per typing minute, {len(steps)} revisions\n"
        f"  largest single insert {len(largest.inserted)} chars at {(largest.at + offset):%H:%M:%S} "
        f"(r{largest.revision}): {shown(largest.inserted, 80)!r}\n"
        f"  deleted {sum(len(step.deleted) for step in deleted)} chars in {len(deleted)} revisions\n"
        + input_stats_line(data, attempt, item, text)
    )
    for gap, before, after in zip(gaps, steps, steps[1:], strict=False):
        if gap >= pause:
            spot = after.pos
            context = shown(before.text[max(0, spot - 30) : spot], 30) + " ▮ " + shown(before.text[spot : spot + 20], 20)
            then = f" then deletes {shown(after.deleted, 30)!r}" if after.deleted else ""
            print(f"  pause {gap:5.0f}s at {(before.at + offset):%H:%M:%S} …{context}…{then}")
    small = [g for g in gaps if g < pause]
    if small:
        print(f"  gaps under {pause:.0f}s: median {statistics.median(small):.1f}s over {len(small)}")
    if note := truncation(data, attempt, item, steps):
        print(note)


def report_writing(data: Data, attempt: str, offset: dt.timedelta, pause: float) -> None:
    """Prints each Writing text as typing runs and the pauses between them.

    With revisions (`writing_by_revisions`) the pauses are placed exactly.
    Without them (an export made before `revisions.csv`), a pause is placed
    in the final text by the share of typing done before it, so the context
    is approximate. Learners pause between ideas and before hard words;
    retyping from another screen gives even runs with pauses in
    mid-sentence, at the seams of the source's chunks. The runner sends at
    most one answer event per 2 s (`ANSWER_GAP_MS`), and since step 3.5b
    one per 10 s in a text area (`LONG_ANSWER_GAP_MS`), so gaps under that
    are never seen in the events.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
        pause: Seconds without a save or an answer event that count as a pause.
    """
    writing = [i for i in data.own.get(attempt, []) if data.items[i]["skill"] == "writing"]
    for item in writing:
        if data.revisions.get((attempt, item)):
            writing_by_revisions(data, attempt, item, offset, pause)
            continue
        times = [e.at for e in data.events.get(attempt, []) if e.kind == "answer" and e.item_id == item]
        answer = data.answers.get((attempt, item), {})
        text = answer.get("answer", "").replace("\r", "")
        if len(times) < 2:
            print(f"\n== {question_name(data, item)}: {len(text)} chars, {len(times)} answer events")
            print(input_stats_line(data, attempt, item, text))
            continue
        gaps = [(b - a).total_seconds() for a, b in zip(times, times[1:], strict=False)]
        typing = sum(g for g in gaps if g < pause) or 1.0
        print(
            f"\n== {question_name(data, item)}: {(times[0] + offset):%H:%M:%S}-{(times[-1] + offset):%H:%M:%S} "
            f"{len(text)} chars, {len(text) / (typing / 60):.0f} chars per typing minute, "
            f"{answer.get('revision', '?')} saves\n" + input_stats_line(data, attempt, item, text)
        )
        done = 0.0
        for gap, at in zip(gaps, times, strict=False):
            if gap >= pause:
                spot = int(len(text) * done / typing)
                context = (text[max(0, spot - 30) : spot] + " ▮ " + text[spot : spot + 20]).replace("\n", "¶")
                print(f"  pause {gap:5.0f}s at {(at + offset):%H:%M:%S} …{context}…")
            else:
                done += gap
        small = [g for g in gaps if g < pause]
        print(f"  gaps under {pause:.0f}s: median {statistics.median(small):.1f}s over {len(small)}")


def report_replay(data: Data, attempt: str, item: str | None, offset: dt.timedelta, pause: float) -> None:
    """Prints every revision of the attempt's answers, the text at each pause.

    Each line is one save: its time, the gap since the save before, where
    the change starts (code points), what it removed and what it put there.
    Before a save that comes after a pause, the whole text as it stood is
    printed, with ▮ where the next change starts.

    Args:
        data: The export.
        attempt: The attempt id.
        item: One item id, or None for every item with revisions.
        offset: Local time minus UTC.
        pause: Seconds between saves that count as a pause.
    """
    if not data.has_revisions:
        print("no revisions.csv: this export was made before revisions were recorded")
        return
    items = [item] if item else [i for i in data.own.get(attempt, []) if (attempt, i) in data.revisions]
    for one in items:
        steps = replay(data.revisions.get((attempt, one), []))
        print(f"\n== {question_name(data, one) or one}: {len(steps)} revisions, {len(steps[-1].text) if steps else 0} chars")
        before: Step | None = None
        for step in steps:
            gap = (step.at - before.at).total_seconds() if before else 0.0
            if before and gap >= pause:
                print(f"  -- pause {gap:.0f}s, the text then: {flat(before.text[: step.pos])} ▮ {flat(before.text[step.pos :])}")
            print(
                f"  {(step.at + offset):%H:%M:%S} {gap:6.1f}s r{step.revision:<4} @{step.pos:<5} "
                f"-{shown(step.deleted, 60)!r} +{shown(step.inserted, 60)!r}"
            )
            before = step
        if note := truncation(data, attempt, one, steps):
            print(note)


def report_listening(data: Data, attempt: str, offset: dt.timedelta, clues: Path | None = None) -> None:
    """Prints each Listening answer against the end of its recording.

    Honest answers mostly come while the recording plays, on the first or
    the second hearing. Answers all after the end, or a silence after it
    and then a fast run, are worth a look; writing on paper first and
    copying is the innocent reading of the same pattern. With a clue file
    (`clue_files`), each answer is then placed against the moments its
    answer is heard (`report_clues`).

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
        clues: A clue file or a folder of them; None: none looked for.
    """
    sections = dict.fromkeys(
        data.items[i]["section_id"] for i in data.own.get(attempt, []) if data.items[i]["skill"] == "listening"
    )
    for section in sections:
        track = data.tracks.get((attempt, section))
        ids = [i for i in data.own.get(attempt, []) if data.items[i]["section_id"] == section]
        if track is None:
            print(f"{data.items[ids[0]]['title'][:44]}: never played")
            continue
        at = stamp(track["changed_at"])
        if track["phase"] == "playing":
            at -= dt.timedelta(milliseconds=int(track["position_ms"]))
            mark = "started"
        else:
            mark = track["phase"]
        times = [e.at for e in data.events.get(attempt, []) if e.kind == "answer" and e.item_id in ids]
        during = sum(1 for t in times if (t < at) == (mark != "started"))
        print(
            f"{data.items[ids[0]]['title'][:44]:44} {mark} {(at + offset):%H:%M:%S} "
            f"plays {track['plays_started']}: {len(times)} answer events, {during} while it played; "
            f"seconds from that moment {[round((t - at).total_seconds()) for t in times]}"
        )
    if clues is not None:
        report_clues(data, attempt, clue_files(clues), offset)


@dataclass
class Clue:
    """A moment of a recording where a question's answer is heard.

    Attributes:
        hearing: 1 or 2, 0 when the clue file does not know which.
        start: Seconds of the served file.
        end: Seconds of the served file.
    """

    hearing: int
    start: float
    end: float


@dataclass
class Heard:
    """A question of a clue file, matched to an item of the export.

    Attributes:
        file: The recording it plays under (the served file's name).
        number: Its number in the clue file's Listening paper.
        clues: When its answer is heard, in time order.
        choices: Options to choose from, 0 for a written answer.
        confidence: The clue file's `high`, `medium` or `low`.
    """

    file: str
    number: int
    clues: list[Clue]
    choices: int
    confidence: str


def default_clues() -> Path | None:
    """The content repository's exams, next to this repository.

    Looked for beside every folder above this script, so a worktree inside
    the repository finds it too.

    Returns:
        `../english-school-content/exams`, or None when it is not cloned.
    """
    for folder in Path(__file__).resolve().parents:
        exams = folder / CONTENT_REPO / "exams"
        if exams.is_dir():
            return exams
    return None


def clue_files(path: Path) -> dict[str, dict]:
    """Reads one clue file, or every exam's in a folder of exams.

    Args:
        path: A `listening-clues.json`, or a folder with
            `<exam>/assets-src/listening-clues.json` inside.

    Returns:
        The file's path to its content.
    """
    found = [path] if path.is_file() else sorted(path.glob(f"*/assets-src/{CLUE_FILE}"))
    return {str(one): json.loads(one.read_text(encoding="utf-8")) for one in found}


def heard_key(prompt: str, image: str | None, options: list[str]) -> str:
    """What a Listening question asks, without its id or its key.

    The same question has other ids in another group's test, and a key the
    teacher widened ("t shirt" credited) changes the content: the prompt,
    the picture and the options do not.

    Args:
        prompt: The question as printed.
        image: Its picture's asset id, or None.
        options: Each option's text, or its picture's asset id.

    Returns:
        One comparable string.
    """
    text = " ".join((prompt or "").split()).lower()
    return json.dumps([text, image or "", [option or "" for option in options]], ensure_ascii=False)


def item_heard_key(content: dict) -> str:
    """`heard_key` of an item of the export.

    Args:
        content: The item's content, parsed.

    Returns:
        The key, as the clue file's question gives it.
    """
    options = [
        option.get("text") or option.get("asset_id") or ""
        for option in content.get("options") or []
        if isinstance(option, dict)
    ]
    return heard_key(content.get("prompt", ""), content.get("image") or content.get("asset_id"), options)


def match_clues(data: Data, attempt: str, files: dict[str, dict]) -> tuple[str, dict[str, Heard]]:
    """Each Listening item of an attempt with its question in a clue file.

    The clue file that has most of the attempt's items is the exam's; its
    questions are matched by content (`heard_key`), in order where two ask
    the same.

    Args:
        data: The export.
        attempt: The attempt id.
        files: Every clue file (`clue_files`).

    Returns:
        The clue file's path and item id to its question; "" and nothing
        when no file has any of the items.
    """
    ids = [i for i in data.own.get(attempt, []) if data.items[i]["skill"] == "listening"]
    best_name, best = "", {}
    for name, content in files.items():
        pool: dict[str, list[dict]] = collections.defaultdict(list)
        for question in content["questions"]:
            pool[heard_key(question["prompt"], question.get("image"), question.get("options") or [])].append(question)
        found = {}
        for item in ids:
            same = pool.get(item_heard_key(data.parsed[item]))
            if same:
                question = same.pop(0)
                clues = [Clue(clue["hearing"], clue["start"], clue["end"]) for clue in question["clues"]]
                confidence = question["confidence"] or ""
                found[item] = Heard(question["file"], question["number"], clues, question.get("choices", 0), confidence)
        if len(found) > len(best):
            best_name, best = name, found
    return best_name, best


def track_start(track: dict[str, str] | None, length: float) -> tuple[dt.datetime | None, str]:
    """When the play of a recording started, from its last state.

    Args:
        track: The track's row of `tracks.csv`, or None.
        length: The served file's seconds (the clue file's `duration`).

    Returns:
        The moment its position was 0, or None, and how it was found. A
        stop and a resume after a reload shift every earlier moment by the
        pause: the estimate holds from the last resume (`playing`,
        `stopped`) or for a play without a stop (`ended`).
    """
    if track is None:
        return None, "never played"
    at = stamp(track["changed_at"])
    if track["phase"] in ("playing", "stopped"):
        return at - dt.timedelta(milliseconds=int(track["position_ms"])), f"{track['phase']}: changed_at - position"
    if track["phase"] == "ended":
        return at - dt.timedelta(seconds=length), "ended: end - the file's length, no stop assumed"
    return None, track["phase"]


def place_answer(position: float, clues: list[Clue], length: float) -> tuple[str, str]:
    """Where an answer falls against its question's clues.

    Args:
        position: Seconds of the recording when it was given.
        clues: The question's clues.
        length: The recording's seconds.

    Returns:
        `before` (earlier than the first hearing's clue), `in time` (from a
        clue's start to `CLUE_WINDOW` seconds after its end) or `far`, and
        the detail.
    """
    first = min((clue.start for clue in clues if clue.hearing == 1), default=clues[0].start)
    if position < first:
        return "before", f"{math.ceil(first - position)} s before the first hearing's clue"
    for clue in clues:
        if clue.start <= position <= clue.end + CLUE_WINDOW:
            return "in time", f"h{clue.hearing} +{position - clue.start:.0f} s"
    last = max((clue for clue in clues if clue.end <= position), key=lambda clue: clue.end)
    ended = f", {math.ceil(position - length)} s after the recording ended" if position > length else ""
    return "far", f"{math.ceil(position - last.end)} s after h{last.hearing}'s clue{ended}"


def guess_chance(chances: list[float], right: int) -> float:
    """The chance of `right` or more right answers by guessing alone.

    Args:
        chances: Each answer's chance of being right by a guess.
        right: How many were right.

    Returns:
        The probability (Poisson binomial tail).
    """
    spread = [1.0]
    for chance in chances:
        spread = [
            stay * (1 - chance) + move * chance
            for stay, move in zip([*spread, 0.0], [0.0, *spread], strict=True)
        ]
    return sum(spread[right:])


def signed_clock(seconds: float) -> str:
    """`clock` with a sign for a moment before the recording started.

    Args:
        seconds: Seconds from the start of the recording.

    Returns:
        Such as `3:05` or `-0:12`.
    """
    return f"-{clock(-seconds)}" if seconds < 0 else clock(seconds)


@dataclass
class Placed:
    """A Listening item's final answer placed against its clues.

    Attributes:
        section: The part's section id.
        kind: `before`, `in time` or `far` (`place_answer`).
        right: Whether the key accepts the final answer, None without marks.
        choices: Options to choose from, 0 for a written answer.
        item: The item id.
        number: Its number in the Listening paper.
        file: The recording it plays under.
        at: When the final answer was given.
        position: Seconds of the recording then.
        length: The recording's seconds.
        changed_after: Whether a wrong answer saved when the recording
            ended became this right one after it (`wrong_at_end`).
    """

    section: str
    kind: str
    right: bool | None
    choices: int
    item: str = ""
    number: int = 0
    file: str = ""
    at: dt.datetime | None = None
    position: float = 0.0
    length: float = 0.0
    changed_after: bool = False

    @property
    def after_end(self) -> float:
        """Seconds after the recording's end, negative while it played."""
        return self.position - self.length

    @property
    def group(self) -> str:
        """`before`, `during`, `right after`, `late` or `far after` the end.

        An answer `in time` with a clue counts as during, even a few seconds
        after the end; a `far` one by the seconds after the end.
        """
        if self.kind == "before":
            return "before"
        if self.kind == "in time" or self.after_end <= 0:
            return "during"
        if self.after_end <= RIGHT_AFTER:
            return "right after"
        return "late" if self.after_end <= LATE_AFTER else "far after"


def other_clue(position: float, heard: Heard, peers: list[Heard]) -> str:
    """Names another question whose clue an answer came with.

    An answer far from its own clue but in time with another's was given
    while the student listened on: filled in as the recording went, or
    copied.

    Args:
        position: Seconds of the recording when it was given.
        heard: Its own question.
        peers: Every question of the same recording.

    Returns:
        Such as `, in time with L14's clue`, or "".
    """
    near = [
        other.number
        for other in peers
        if other is not heard and any(c.start <= position <= c.end + CLUE_WINDOW for c in other.clues)
    ]
    return f", in time with L{near[0]}'s clue" if near else ""


def clue_line(
    data: Data, attempt: str, item: str, heard: Heard, play: tuple[dt.datetime, float, list[Heard]]
) -> Placed | None:
    """Prints one item's answers against its clues.

    Args:
        data: The export.
        attempt: The attempt id.
        item: The item id.
        heard: Its question in the clue file.
        play: When the recording's position was 0, its seconds, and every
            question of the recording.

    Returns:
        Its last answer placed, or None when it was never answered.
    """
    start, length, peers = play
    times = [e.at for e in data.events.get(attempt, []) if e.kind == "answer" and e.item_id == item]
    spans = " ".join(f"h{clue.hearing} {clock(clue.start)}" for clue in heard.clues) or "-"
    head = f"    L{heard.number:<3} clue {spans} ({heard.confidence or 'none'})"
    if not times or not heard.clues:
        print(f"{head}: {'no answer' if not times else 'no clue'}")
        return None
    positions = [(moment - start).total_seconds() for moment in times]
    kind, detail = place_answer(positions[-1], heard.clues, length)
    if kind != "in time":
        detail += other_clue(positions[-1], heard, peers)
    right = right_by_key(data, attempt, item)
    verdict = {True: "right", False: "wrong", None: "no mark"}[right]
    earlier = ""
    if len(positions) > 1:
        first_kind = place_answer(positions[0], heard.clues, length)[0]
        earlier = f"  (first {first_kind}; answers at {', '.join(signed_clock(p) for p in positions)})"
    print(f"{head}: answer {signed_clock(positions[-1])} {kind:7} {detail}, {verdict}{earlier}")
    changed = bool(right) and wrong_at_end(data, attempt, item, start + dt.timedelta(seconds=length))
    return Placed(
        data.items[item]["section_id"],
        kind,
        right,
        heard.choices,
        item=item,
        number=heard.number,
        file=heard.file,
        at=times[-1],
        position=positions[-1],
        length=length,
        changed_after=changed,
    )


def wrong_at_end(data: Data, attempt: str, item: str, end: dt.datetime) -> bool:
    """Whether the answer saved when the recording ended was wrong.

    With a right final answer, it was changed into the key's words after
    the recording: a sign when it comes with a batch after the part.

    Args:
        data: The export.
        attempt: The attempt id.
        item: The item id.
        end: When the recording ended.

    Returns:
        True when an answer stood at the end and the key refused it.
    """
    saved = [row for row in data.history.get(attempt, []) if row["item_id"] == item and stamp(row["answered_at"]) <= end]
    return bool(saved) and saved[-1]["correct"] == "f"


def clue_file_part(
    data: Data,
    attempt: str,
    recording: tuple[str, float],
    items: list[str],
    heard: dict[str, Heard],
    offset: dt.timedelta,
) -> list[Placed]:
    """Prints the items of one recording against their clues.

    Args:
        data: The export.
        attempt: The attempt id.
        recording: The recording's file name and seconds.
        items: Its items, in the attempt's order.
        heard: Item id to its question in the clue file.
        offset: Local time minus UTC.

    Returns:
        Each answered item placed.
    """
    served, length = recording
    sections = list(dict.fromkeys(data.items[item]["section_id"] for item in items))
    track = next((data.tracks[(attempt, s)] for s in sections if (attempt, s) in data.tracks), None)
    start, how = track_start(track, length)
    print(f"  {served} ({clock(length)}): {data.titles.get(sections[0], '')[:44]}")
    if start is None:
        print(f"    no play start ({how})")
        return []
    print(f"    position 0 at {(start + offset):%H:%M:%S} ({how})")
    peers = [heard[item] for item in items]
    placed = [clue_line(data, attempt, item, heard[item], (start, length, peers)) for item in items]
    return [one for one in placed if one is not None]


def percent(chance: float) -> str:
    """A probability as a percentage that keeps small ones readable.

    Args:
        chance: From 0 to 1.

    Returns:
        Such as `23.4%` or `0.0017%`.
    """
    return f"{chance:.1%}" if chance >= 0.001 else f"{chance * 100:.2g}%"


GROUPS = ("during", "right after", "late", "far after")


def guessed(placed: list[Placed]) -> str:
    """The right choices among some answers and the chance of them by guessing.

    Args:
        placed: The answers placed.

    Returns:
        Such as `2 of 5 choices right: 21.0% by guessing; 1 written right
        (not guessable)`, or "" when none is right.
    """
    choices = [one for one in placed if one.choices]
    hits = sum(1 for one in choices if one.right)
    written = sum(1 for one in placed if one.right and not one.choices)
    parts = []
    if hits:
        chance = guess_chance([1 / one.choices for one in choices], hits)
        parts.append(f"{hits} of {len(choices)} choices right: {percent(chance)} by guessing")
    if written:
        parts.append(f"{written} written right (not guessable)")
    return "; ".join(parts)


def tally(placed: list[Placed]) -> str:
    """Counts answers by where they fall, with the chance of guessing them.

    `before` the first hearing's clue, then during the recording (`in time`
    and `far` while it played), right after its end, late and far after it
    (`Placed.group`), each with how many are right. The chance by guessing
    is given for the `before` answers and for the `far` ones apart.

    Args:
        placed: The answers placed.

    Returns:
        Such as `before 2 (1 of 2 choices right: 55.6% by guessing), during
        9 (right 8; in time 7, far 2), right after 3 (right 3), late 0, far
        after 0; far: 4 of 5 choices right: 4.5% by guessing`.
    """
    before = [one for one in placed if one.group == "before"]
    text = f"before {len(before)}" + (f" ({chance})" if (chance := guessed(before)) else "")
    for name in GROUPS:
        group = [one for one in placed if one.group == name]
        right = sum(1 for one in group if one.right)
        text += f", {name} {len(group)}" + (f" (right {right}" if group else "")
        if name == "during" and group:
            in_time = sum(1 for one in group if one.kind == "in time")
            text += f"; in time {in_time}, far {len(group) - in_time}"
        text += ")" if group else ""
    far = guessed([one for one in placed if one.kind == "far"])
    return text + (f"; far: {far}" if far else "")


def summary(placed: list[Placed]) -> str:
    """The per-student line of the four groups.

    Args:
        placed: Every answer of the paper placed.

    Returns:
        Such as `during 20, right after 3, late 0, far after 2 (before 1)`.
    """
    count = collections.Counter(one.group for one in placed)
    return ", ".join(f"{name} {count[name]}" for name in GROUPS) + f" (before {count['before']})"


def batches(placed: list[Placed]) -> list[list[Placed]]:
    """Runs of answers entered after a recording ended, a few seconds apart.

    Args:
        placed: The answers of one recording placed.

    Returns:
        Each run of at least `BATCH_LEAST` answers after the end, each at
        most `BATCH_GAP` seconds after the one before, in time order.
    """
    after = sorted((one for one in placed if one.after_end > 0), key=lambda one: one.position)
    runs: list[list[Placed]] = []
    for one in after:
        if runs and one.position - runs[-1][-1].position <= BATCH_GAP:
            runs[-1].append(one)
        else:
            runs.append([one])
    return [run for run in runs if len(run) >= BATCH_LEAST]


def share(right: int, total: int) -> str:
    """`right of total`, for a report line.

    Args:
        right: The right ones.
        total: All of them.

    Returns:
        Such as `4 of 5`, or `none` when there are none.
    """
    return f"{right} of {total}" if total else "none"


def batch_signs(data: Data, attempt: str, batch: list[Placed], own: list[Placed]) -> tuple[str, list[str]]:
    """What a batch after the part is compared with, and what makes it a sign.

    A sign: much more accurate than the student's own in-time answers (or,
    with too few of them, than the peers on the same items); out of question
    order; a leave or a silence of minutes right before it; answers wrong
    when the recording ended changed into right ones.

    Args:
        data: The export.
        attempt: The attempt id.
        batch: The batch's answers, in time order.
        own: Every answer of the paper placed, for the student's own
            in-time accuracy.

    Returns:
        The comparison in words and the reasons it is a sign (empty: not a
        sign by itself).
    """
    right = sum(1 for one in batch if one.right)
    in_time = [one for one in own if one.kind == "in time" and one.right is not None]
    own_right = sum(1 for one in in_time if one.right)
    peers = [peer_counts(data, one.item, attempt) for one in batch]
    peer_right, peer_marked = sum(p[0] for p in peers), sum(p[1] for p in peers)
    signs = []
    # The student's own in-time answers come first: a strong student beats
    # the peers in a batch as much as in time. The peers judge only a
    # student with too few answers in time to compare.
    if len(in_time) >= LEAST_COMPARED:
        if right / len(batch) - own_right / len(in_time) >= MORE_ACCURATE:
            signs.append("much more accurate than the student's own in-time answers")
    elif peer_marked >= LEAST_COMPARED and right / len(batch) - peer_right / peer_marked >= MORE_ACCURATE:
        signs.append("much more accurate than the peers on these items (too few own answers in time)")
    numbers = [one.number for one in batch]
    if numbers != sorted(numbers):
        signs.append("out of question order")
    signs += quiet_before(data, attempt, batch[0].at)
    changed = [f"L{one.number}" for one in batch if one.changed_after and one.right]
    if changed:
        signs.append(f"changed after the recording ended into right answers: {', '.join(changed)}")
    compared = (
        f"right {share(right, len(batch))}; own in time right {share(own_right, len(in_time))}; "
        f"peers on these items right {share(peer_right, peer_marked)}"
    )
    return compared, signs


def quiet_before(data: Data, attempt: str, at: dt.datetime | None) -> list[str]:
    """A leave or a silence of minutes right before a moment.

    Args:
        data: The export.
        attempt: The attempt id.
        at: The moment (a batch's first answer).

    Returns:
        The leave and the silence in words, each when there is one.
    """
    if at is None:
        return []
    found = []
    away = away_between(data, attempt, at - dt.timedelta(seconds=SILENCE), at)
    if away > 0:
        found.append(f"away {away:.0f} s in the {clock(SILENCE)} before it")
    earlier = [e.at for e in data.events.get(attempt, []) if e.at < at]
    if earlier and (at - earlier[-1]).total_seconds() >= SILENCE:
        found.append(f"no event for {clock((at - earlier[-1]).total_seconds())} before it")
    return found


def report_batches(data: Data, attempt: str, placed: list[Placed]) -> None:
    """Prints each batch after the part, and whether it is a sign.

    A batch alone is a student who writes on paper and copies in, or waits
    for the end; it becomes a sign with one of the reasons `batch_signs`
    finds.

    Args:
        data: The export.
        attempt: The attempt id.
        placed: Every answer of the paper placed.
    """
    for served in dict.fromkeys(one.file for one in placed):
        for batch in batches([one for one in placed if one.file == served]):
            numbers = [one.number for one in batch]
            order = "in question order" if numbers == sorted(numbers) else "out of question order"
            compared, signs = batch_signs(data, attempt, batch, placed)
            print(
                f"  batch after the part ({served}): {', '.join(f'L{n}' for n in numbers)}, {len(batch)} answers "
                f"+{batch[0].after_end:.0f}..+{batch[-1].after_end:.0f} s after the end, {order}; {compared}"
            )
            verdict = f"a sign: {'; '.join(signs)}" if signs else "not a sign by itself (notes on paper copied in look the same)"
            print(f"    {verdict}")


def report_clues(data: Data, attempt: str, files: dict[str, dict], offset: dt.timedelta) -> None:
    """Prints each Listening answer against when its answer is heard.

    An answer before the first hearing's clue was known before it was heard;
    one within `CLUE_WINDOW` seconds after a clue was heard and given; one
    far from every clue was decided later. One far answer is a guess or a
    decision on the second thought; many far and right ones, more than
    guessing explains, say the answers came from elsewhere. The answers are
    counted during the recording, right after its end, late and far after
    it, and runs entered after the end are shown (`report_batches`).

    Args:
        data: The export.
        attempt: The attempt id.
        files: Every clue file (`clue_files`).
        offset: Local time minus UTC.
    """
    ids = [i for i in data.own.get(attempt, []) if data.items[i]["skill"] == "listening"]
    name, heard = match_clues(data, attempt, files)
    if not heard:
        print(f"no clue file has these questions ({len(files)} read): tools/listening_clues.py in {CONTENT_REPO}")
        return
    print(f"clues: {name}: {len(heard)} of {len(ids)} Listening items matched by content")
    missing = [question_name(data, item) for item in ids if item not in heard]
    if missing:
        print(f"  no clue for: {', '.join(missing)}")
    recordings = files[name]["files"]
    placed: list[Placed] = []
    for served in dict.fromkeys(one.file for one in heard.values()):
        items = [item for item in ids if item in heard and heard[item].file == served]
        placed += clue_file_part(data, attempt, (served, recordings[served]["duration"]), items, heard, offset)
    for section in dict.fromkeys(one.section for one in placed):
        print(f"  {data.titles.get(section, section)[:44]:44} {tally([o for o in placed if o.section == section])}")
    print(f"  {'all Listening':44} {tally(placed)}")
    report_batches(data, attempt, placed)
    print(f"  summary {data.names.get(attempt, attempt)}: {summary(placed)}")


def local_moment(data: Data, attempt: str, text: str, offset: dt.timedelta) -> dt.datetime:
    """A local `HH:MM:SS` on the day of the attempt, as an aware UTC time.

    Args:
        data: The export.
        attempt: The attempt id.
        text: Such as `10:41:05`.
        offset: Local time minus UTC.

    Returns:
        The moment.
    """
    events = data.events.get(attempt, [])
    day = (events[0].at + offset).date() if events else dt.date.today()
    clock_time = dt.time.fromisoformat(text)
    return dt.datetime.combine(day, clock_time, tzinfo=dt.UTC) - offset


def report_where(data: Data, attempt: str, offset: dt.timedelta, span: tuple[str, str]) -> None:
    """Prints where the student was between two local times.

    The part on screen at the start, every move, question opened,
    paragraphs on screen, answer and leave in between, and how long each
    part was on screen. The paragraphs last on screen before the start come
    first, when there are any.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
        span: The local times `HH:MM:SS` of the start and the end.
    """
    start, end = (local_moment(data, attempt, text, offset) for text in span)
    print(f"{span[0]}-{span[1]}: on screen at the start: {part_at(data, attempt, start)}")
    before = [e for e in data.events.get(attempt, []) if e.kind in ("para", "part", "page_load") and e.at < start]
    if before and before[-1].kind == "para":
        print(f"  last paragraphs on screen before: {(before[-1].at + offset):%H:%M:%S} {para_text(data, before[-1])}")
    for event in data.events.get(attempt, []):
        if start <= event.at <= end and event.kind not in ("device_info",):
            what = part_name(data, event.section_id) if event.kind == "part" else describe(data, event)
            print(f"  {(event.at + offset):%H:%M:%S} {event.kind:13} {what}")
    shares: dict[str, float] = collections.defaultdict(float)
    for shown, stay_start, stay_end in visits(data, attempt):
        overlap = (min(stay_end, end) - max(stay_start, start)).total_seconds()
        if overlap > 0:
            shares[part_name(data, shown)] += overlap
    for name, seconds in shares.items():
        print(f"  {name:34} on screen {clock(seconds)}")
    print(f"  away (hidden or another window): {clock(away_between(data, attempt, start, end))}")


def report_devices(data: Data) -> None:
    """Prints every browser of the export with its attempts, screen and model.

    Args:
        data: The export.
    """
    for device, known in data.devices.items():
        students = ", ".join(f"{a} ({data.names.get(a, '?')})" for a in sorted(known["attempts"], key=int))
        print(f"{device[:12]}  {device_text(known['info'] or {})}  {known['loads']} page loads  attempts {students}")
        for agent in sorted(known["agents"]):
            print(f"    {agent[:110]}")


def main() -> None:
    """Parses the command line and prints the chosen report."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", type=Path)
    parser.add_argument(
        "report",
        choices=[
            "away",
            "parts",
            "writing",
            "replay",
            "listening",
            "timeline",
            "where",
            "devices",
            "returns",
            "pace",
            "translated",
        ],
    )
    parser.add_argument("attempt", nargs="?", default="")
    parser.add_argument("item", nargs="?", help="replay: one item id (default: every item)")
    parser.add_argument("--utc-offset", type=float, default=2.0)
    parser.add_argument("--pause", type=float, default=8.0, help="writing, replay: seconds that make a pause")
    parser.add_argument("--from", dest="start", help="where: local time HH:MM:SS")
    parser.add_argument("--to", dest="end", help="where: local time HH:MM:SS")
    parser.add_argument(
        "--clues",
        type=Path,
        default=default_clues(),
        help=f"listening: a {CLUE_FILE} or a folder of exams (default: ../{CONTENT_REPO}/exams when cloned)",
    )
    args = parser.parse_args()
    data = load(args.folder)
    offset = dt.timedelta(hours=args.utc_offset)
    if args.report == "devices":
        report_devices(data)
        return
    if not args.attempt:
        parser.error(f"{args.report} needs an attempt")
    print(f"attempt {args.attempt} ({data.names.get(args.attempt, '?')})")
    if args.report == "writing":
        report_writing(data, args.attempt, offset, args.pause)
    elif args.report == "replay":
        report_replay(data, args.attempt, args.item, offset, args.pause)
    elif args.report == "where":
        if not (args.start and args.end):
            parser.error("where needs --from and --to")
        report_where(data, args.attempt, offset, (args.start, args.end))
    elif args.report == "listening":
        report_listening(data, args.attempt, offset, args.clues)
    else:
        reports = {
            "away": report_away,
            "parts": report_parts,
            "timeline": report_timeline,
            "returns": report_returns,
            "pace": report_pace,
            "translated": report_translated,
        }
        reports[args.report](data, args.attempt, offset)


if __name__ == "__main__":
    main()
