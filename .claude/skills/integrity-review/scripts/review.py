"""Reads the CSV files of `export.sh` and prints what the integrity review needs.

    python -X utf8 review.py DIR away ATTEMPT       # leaving the page, what came next
    python -X utf8 review.py DIR parts ATTEMPT      # per part: time, pace, peers
    python -X utf8 review.py DIR writing ATTEMPT    # typing runs and pauses
    python -X utf8 review.py DIR listening ATTEMPT  # answers during or after the recording
    python -X utf8 review.py DIR timeline ATTEMPT   # every event with its gap

Times are printed in local time (`--utc-offset`, hours, default 2: Kyiv in
winter). An event's time is its page's clock (`page_ms`, exact between events
of one page) placed by the earliest arrival on the server, so a slow network
never stretches the gaps.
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
    return data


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


def report_writing(data: Data, attempt: str, offset: dt.timedelta, pause: float) -> None:
    """Prints each Writing text as typing runs and the pauses between them.

    A pause is placed in the final text by the share of typing done before
    it, so the context is approximate. Learners pause between ideas and
    before hard words; retyping from another screen gives even runs with
    pauses in mid-sentence, at the seams of the source's chunks. The runner
    sends at most one answer event per 2 s (`ANSWER_GAP_MS`), so gaps under
    that are never seen; the answer's revisions (one per save after a
    second's pause) show the rhythm better.

    Args:
        data: The export.
        attempt: The attempt id.
        offset: Local time minus UTC.
        pause: Seconds without an answer event that count as a pause.
    """
    writing = [i for i in data.own.get(attempt, []) if data.items[i]["skill"] == "writing"]
    for item in writing:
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
    parser.add_argument("report", choices=["away", "parts", "writing", "listening", "timeline"])
    parser.add_argument("attempt")
    parser.add_argument("--utc-offset", type=float, default=2.0)
    parser.add_argument("--pause", type=float, default=8.0, help="writing: seconds that make a pause")
    args = parser.parse_args()
    data = load(args.folder)
    offset = dt.timedelta(hours=args.utc_offset)
    print(f"attempt {args.attempt} ({data.names.get(args.attempt, '?')})")
    if args.report == "writing":
        report_writing(data, args.attempt, offset, args.pause)
    else:
        reports = {"away": report_away, "parts": report_parts, "listening": report_listening, "timeline": report_timeline}
        reports[args.report](data, args.attempt, offset)


if __name__ == "__main__":
    main()
