"""Reads the CSV files of `export.sh` and prints what the integrity review needs.

    python -X utf8 review.py DIR away ATTEMPT       # leaving the page, what came next
    python -X utf8 review.py DIR parts ATTEMPT      # per part: time, pace, peers
    python -X utf8 review.py DIR writing ATTEMPT    # typing runs and pauses
    python -X utf8 review.py DIR replay ATTEMPT [ITEM]  # every revision of a text
    python -X utf8 review.py DIR listening ATTEMPT  # answers during or after the recording
    python -X utf8 review.py DIR timeline ATTEMPT   # every event with its gap, part and question
    python -X utf8 review.py DIR where ATTEMPT --from 10:41:05 --to 10:45:47
                                                    # where the student was between two times
    python -X utf8 review.py DIR devices            # every browser: its attempts, screen, model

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
"""

import argparse
import collections
import csv
import datetime as dt
import re
import statistics
from dataclasses import dataclass, field
from pathlib import Path

LEAVE = {"hidden": "visible", "blur": "focus"}
TEXT_IN = {"paste", "paste_blocked", "insert"}
# The part a page shows right after a reload or a return comes within this.
SETTLE = dt.timedelta(seconds=1)
# Whitespace as the paragraph rule counts it (the same in the runner's
# `reading.ts`): a blank line parts paragraphs, else a line break does.
SPACE = "[ \t\r\n]"
BLANK_LINE = re.compile(f"{SPACE}*\n{SPACE}*\n{SPACE}*")
LINE_BREAK = re.compile(f"{SPACE}*\n{SPACE}*")
# Words of a paragraph's start shown in a report.
FIRST_WORDS = 6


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
        # Exports before step 3.5b have no `section_id` column, before 3.5c no `para_*`.
        section = row.get("section_id", "")
        paras = (int(row["para_from"]), int(row["para_to"])) if row.get("para_from") else None
        placed[row["attempt_id"]].append(
            Event(at, row["kind"], row["item_id"], row["chars"], detail, row["page"], section, row["device"], paras)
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
    """Seconds of a span the page was hidden or the window had lost focus.

    Away lasts until both are back, as the server's rules count it; a
    reload ends an absence of the page before it.

    Args:
        data: The export.
        attempt: The attempt id.
        start: The span's start.
        end: Its end.

    Returns:
        The seconds away within the span.
    """
    total = 0.0
    pages: dict[str, dict] = {}

    def close(page: dict, at: dt.datetime) -> None:
        nonlocal total
        if page["since"] is not None:
            total += max(0.0, (min(at, end) - max(page["since"], start)).total_seconds())
        page.update(hidden=False, blurred=False, since=None)

    for event in data.events.get(attempt, []):
        if event.kind == "page_load":
            for page in pages.values():
                close(page, event.at)
        page = pages.setdefault(event.page, {"hidden": False, "blurred": False, "since": None})
        flags = {"hidden": ("hidden", True), "visible": ("hidden", False), "blur": ("blurred", True), "focus": ("blurred", False)}
        if event.kind not in flags:
            continue
        name, value = flags[event.kind]
        page[name] = value
        if (page["hidden"] or page["blurred"]) and page["since"] is None:
            page["since"] = event.at
        elif not (page["hidden"] or page["blurred"]):
            close(page, event.at)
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
    for event in data.events.get(attempt, []):
        gap = (event.at - before).total_seconds() if before else 0.0
        before = event.at
        if event.kind == "part":
            shown = part_name(data, event.section_id)
        elif event.kind == "page_load":
            shown = "loading"
        print(f"{(event.at + offset):%H:%M:%S} {gap:7.1f}s {event.kind:13} {shown:34} {describe(data, event)}")


def describe(data: Data, event: Event) -> str:
    """What an event concerns, for a timeline line.

    Args:
        data: The export.
        event: The event.

    Returns:
        The question with its characters, the browser of a page load, the
        screen of a device, the paragraphs on screen, or "".
    """
    if event.kind == "page_load":
        return event.detail
    if event.kind == "para":
        return para_text(data, event)
    if event.kind == "device_info":
        info = data.devices.get(event.device, {}).get("info") or {}
        return device_text(info)
    text = f"{question_name(data, event.item_id):40} {event.chars:>5}"
    return (text + (f" {event.detail}" if event.kind == "insert" else "")).rstrip()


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
        texts = [f"+{(e.at - back.at).total_seconds():.0f}s {e.kind} {e.chars}" for e in after if e.kind in TEXT_IN]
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
    """How many other attempts of the folder got the item right.

    Args:
        data: The export.
        item_id: The item.
        attempt: The attempt to leave out.

    Returns:
        Such as `1/4`, or `-` when no other attempt has the item.
    """
    others = [
        mark
        for (other, item), mark in data.marks.items()
        if item == item_id and other != attempt and mark["awarded"] != ""
    ]
    right = sum(1 for mark in others if float(mark["awarded"]) >= float(mark["max_marks"]))
    return f"{right}/{len(others)}" if others else "-"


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
        f"  deleted {sum(len(step.deleted) for step in deleted)} chars in {len(deleted)} revisions"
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
            continue
        gaps = [(b - a).total_seconds() for a, b in zip(times, times[1:], strict=False)]
        typing = sum(g for g in gaps if g < pause) or 1.0
        print(
            f"\n== {question_name(data, item)}: {(times[0] + offset):%H:%M:%S}-{(times[-1] + offset):%H:%M:%S} "
            f"{len(text)} chars, {len(text) / (typing / 60):.0f} chars per typing minute, "
            f"{answer.get('revision', '?')} saves"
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


def report_listening(data: Data, attempt: str, offset: dt.timedelta) -> None:
    """Prints each Listening answer against the end of its recording.

    Honest answers mostly come while the recording plays, on the first or
    the second hearing. Answers all after the end, or a silence after it
    and then a fast run, are worth a look; writing on paper first and
    copying is the innocent reading of the same pattern.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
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
        "report", choices=["away", "parts", "writing", "replay", "listening", "timeline", "where", "devices"]
    )
    parser.add_argument("attempt", nargs="?", default="")
    parser.add_argument("item", nargs="?", help="replay: one item id (default: every item)")
    parser.add_argument("--utc-offset", type=float, default=2.0)
    parser.add_argument("--pause", type=float, default=8.0, help="writing, replay: seconds that make a pause")
    parser.add_argument("--from", dest="start", help="where: local time HH:MM:SS")
    parser.add_argument("--to", dest="end", help="where: local time HH:MM:SS")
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
    else:
        reports = {"away": report_away, "parts": report_parts, "listening": report_listening, "timeline": report_timeline}
        reports[args.report](data, args.attempt, offset)


if __name__ == "__main__":
    main()
