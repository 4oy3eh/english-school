"""Reads the CSV files of `export.sh` and prints what the integrity review needs.

    python -X utf8 review.py DIR away ATTEMPT       # leaving the page, what came next
    python -X utf8 review.py DIR parts ATTEMPT      # per part: time, pace, peers
    python -X utf8 review.py DIR writing ATTEMPT    # typing runs and pauses
    python -X utf8 review.py DIR replay ATTEMPT [ITEM]  # every revision of a text
    python -X utf8 review.py DIR listening ATTEMPT  # answers during or after the recording
    python -X utf8 review.py DIR timeline ATTEMPT   # every event with its gap

Times are printed in local time (`--utc-offset`, hours, default 2: Kyiv in
winter). An event's time is its page's clock (`page_ms`, exact between events
of one page) placed by the earliest arrival on the server, so a slow network
never stretches the gaps.

`revisions.csv` (step 3.5a) holds every saved change of an answer as one
splice counted in code points: `text[:pos] + ins + text[pos + del:]`
replayed from "" gives the saved answer. An export made before it existed
has no such file and still loads; `writing` then falls back to the answer
events.
"""

import argparse
import collections
import csv
import datetime as dt
import statistics
from dataclasses import dataclass, field
from pathlib import Path

LEAVE = {"hidden": "visible", "blur": "focus"}
TEXT_IN = {"paste", "paste_blocked", "insert"}


@dataclass
class Event:
    """One integrity event on the attempt's own clock.

    Attributes:
        at: When it happened.
        kind: `page_load`, `hidden`, `answer`, `paste_blocked`, ….
        item_id: The item it concerns, or "".
        chars: Characters of a paste or an insert, or "".
        detail: Device id and browser of a page load, input type of an insert.
    """

    at: dt.datetime
    kind: str
    item_id: str
    chars: str
    detail: str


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
        placed[row["attempt_id"]].append(
            Event(at, row["kind"], row["item_id"], row["chars"], detail)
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
    data.events = place_events(rows(folder, "events"))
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


def where(data: Data, item_id: str) -> str:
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


def report_timeline(data: Data, attempt: str, offset: dt.timedelta) -> None:
    """Prints every event of an attempt with the gap since the one before.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
    """
    before: dt.datetime | None = None
    for event in data.events.get(attempt, []):
        gap = (event.at - before).total_seconds() if before else 0.0
        before = event.at
        extra = event.detail if event.kind == "page_load" or event.kind == "insert" else ""
        print(
            f"{(event.at + offset):%H:%M:%S} {gap:7.1f}s {event.kind:13} "
            f"{where(data, event.item_id):40} {event.chars:>5} {extra}"
        )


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
        context = where(data, last_answer.item_id) if last_answer else "before any answer"
        print(
            f"{(event.at + offset):%H:%M:%S} {event.kind:6} away {away:6.0f}s  in {context:40} "
            f"next 60s: {answers} answer events {'; '.join(texts)}"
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
        f"\n== {where(data, item)}: {(steps[0].at + offset):%H:%M:%S}-{(steps[-1].at + offset):%H:%M:%S} "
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
    most one answer event per 2 s (`ANSWER_GAP_MS`), so gaps under that are
    never seen in the events.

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
            print(f"\n== {where(data, item)}: {len(text)} chars, {len(times)} answer events")
            continue
        gaps = [(b - a).total_seconds() for a, b in zip(times, times[1:], strict=False)]
        typing = sum(g for g in gaps if g < pause) or 1.0
        print(
            f"\n== {where(data, item)}: {(times[0] + offset):%H:%M:%S}-{(times[-1] + offset):%H:%M:%S} "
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
        print(f"\n== {where(data, one) or one}: {len(steps)} revisions, {len(steps[-1].text) if steps else 0} chars")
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


def main() -> None:
    """Parses the command line and prints the chosen report."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", type=Path)
    parser.add_argument("report", choices=["away", "parts", "writing", "replay", "listening", "timeline"])
    parser.add_argument("attempt")
    parser.add_argument("item", nargs="?", help="replay: one item id (default: every item)")
    parser.add_argument("--utc-offset", type=float, default=2.0)
    parser.add_argument("--pause", type=float, default=8.0, help="writing, replay: seconds that make a pause")
    args = parser.parse_args()
    data = load(args.folder)
    offset = dt.timedelta(hours=args.utc_offset)
    print(f"attempt {args.attempt} ({data.names.get(args.attempt, '?')})")
    if args.report == "writing":
        report_writing(data, args.attempt, offset, args.pause)
    elif args.report == "replay":
        report_replay(data, args.attempt, args.item, offset, args.pause)
    else:
        reports = {"away": report_away, "parts": report_parts, "listening": report_listening, "timeline": report_timeline}
        reports[args.report](data, args.attempt, offset)


if __name__ == "__main__":
    main()
