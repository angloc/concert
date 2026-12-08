"""Convert written notation and project it into metric score data."""

import re
import subprocess
import sys
from collections import Counter
from dataclasses import replace
from fractions import Fraction
from pathlib import Path
from xml.etree.ElementTree import Element, SubElement, tostring
from zipfile import ZipFile

from defusedxml.ElementTree import fromstring
from music21.musicxml.xmlToM21 import MeasureParser, MusicXMLImporter

from concert import ROOT

from .harmony import harmony_element, read_harmony
from .model import Bar, Chord, Lyric, Mark, Note, Part, Position, Score

_ABC_TOKEN = re.compile(r'"[^"\n]*"|!harmonic!|%[^\n]*')
_ROOTED = re.compile(r"[A-G](?:[b#♭♯]|$|[+°ø(/0-9]|add|no|maj|min|m|M|sus|dim|aug)")
_INCLUDE = re.compile(r"^(?:%%|I:)abc-include", re.MULTILINE)
_BAR_NUMBER = re.compile(r"(-?\d+)(.*)")


def _abc(path: Path) -> Element:
    source = path.read_text(encoding="utf-8-sig")
    if _INCLUDE.search(source):
        raise ValueError("ABC includes must be expanded before import")
    if len(re.findall(r"^\s*X:", source, re.MULTILINE)) > 1:
        raise ValueError("Read one ABC tune at a time")
    symbols = {}
    prefix = "concert-harmony-"
    while prefix in source:
        prefix += "-"

    def replace(match: re.Match[str]) -> str:
        token = match[0]
        symbol = token[1:-1]
        before = source[source.rfind("\n", 0, match.start()) + 1 : match.start()]
        if token.startswith("%") or re.match(r"\s*[A-Za-z]:", before):
            return token
        if token == "!harmonic!":
            marker = f"{prefix}{len(symbols)}"
            symbols[marker] = None
        elif _ROOTED.match(symbol):
            marker = f"{prefix}{len(symbols)}"
            symbols[marker] = harmony_element(symbol)
        else:
            return token
        return f'"^{marker}"'

    result = subprocess.run(
        [sys.executable, str(Path(ROOT) / "vendor/abc2xml/abc2xml.py"), "-"],
        input=_ABC_TOKEN.sub(replace, source).encode(),
        capture_output=True,
        check=False,
        timeout=30,
    )
    if result.returncode or not result.stdout:
        raise ValueError(
            f"abc2xml could not read {path}: {result.stderr.decode(errors='replace').strip()}"
        )
    root = fromstring(result.stdout)
    root.attrib.setdefault("version", "3.0")
    for measure in root.iter("measure"):
        harmonic_markers = []
        for index, child in enumerate(measure):
            marker = child.findtext("direction-type/words")
            if marker not in symbols:
                continue
            harmony = symbols.pop(marker)
            if harmony is None:
                note = next(
                    entry for entry in list(measure)[index + 1 :] if entry.tag == "note"
                )
                _add_harmonic(note)
                harmonic_markers.append(child)
            else:
                for detail in ("offset", "staff"):
                    if (node := child.find(detail)) is not None:
                        harmony.append(node)
                measure[index] = harmony
        for marker in harmonic_markers:
            measure.remove(marker)
    if symbols:
        raise ValueError(f"abc2xml lost {len(symbols)} chord symbols in {path}")

    encoding = root.find("identification/encoding")
    if encoding is not None and (date := encoding.find("encoding-date")) is not None:
        encoding.remove(date)
    return root


def _add_harmonic(note: Element) -> None:
    notations = note.find("notations")
    if notations is None:
        notations = Element("notations")
        index = next(
            (i for i, child in enumerate(note) if child.tag == "lyric"), len(note)
        )
        note.insert(index, notations)
    technical = notations.find("technical")
    if technical is None:
        technical = SubElement(notations, "technical")
    SubElement(SubElement(technical, "harmonic"), "natural")


def _partwise(path: Path) -> Element:
    match path.suffix.lower():
        case ".abc":
            root = _abc(path)
        case ".xml" | ".musicxml":
            root = fromstring(path.read_bytes())
        case ".mxl":
            with ZipFile(path) as archive:
                container = fromstring(archive.read("META-INF/container.xml"))
                score = container.find("{*}rootfiles/{*}rootfile")
                if score is None or "full-path" not in score.attrib:
                    raise ValueError("Compressed MusicXML has no score rootfile")
                root = fromstring(archive.read(score.attrib["full-path"]))
        case _:
            raise ValueError(f"Unsupported score file: {path}")
    if root.tag != "score-partwise":
        raise ValueError("Expected partwise MusicXML")
    return root


def _lyrics(element: Element, parser: MeasureParser) -> tuple[Lyric, ...]:
    lyrics = []
    for xml in element.findall("lyric"):
        lyric = parser.xmlToLyric(xml)
        if lyric is None:
            continue
        extend = xml.find("extend")
        lyrics.append(
            Lyric(
                lyric.text or "",
                xml.get("number", "1"),
                lyric.syllabic,
                extend.get("type", "start") if extend is not None else None,
            )
        )
    return tuple(lyrics)


def _read_note(
    element: Element,
    position: Position,
    duration: Fraction,
    staff: int,
    parser: MeasureParser,
) -> Note:
    pitched = element.find("pitch") is not None
    pitch = parser.xmlToPitch(element) if pitched else None
    ties = {
        tie.attrib["type"]
        for tie in element.findall("tie") + element.findall("notations/tied")
        if tie.get("type") in {"start", "stop", "continue"}
    }
    tie = "continue" if len(ties) > 1 else next(iter(ties), None)
    return Note(
        position,
        duration,
        Fraction(str(pitch.ps)) if pitched else None,
        pitch.nameWithOctave if pitched else None,
        tie,
        element.findtext("voice", "1"),
        staff,
        _lyrics(element, parser),
        element.find("rest") is not None,
        element.get("print-object") == "no",
    )


def _note_marks(element: Element, note: Note) -> list[Mark]:
    marks = []
    for pattern in (
        "notations/articulations/*",
        "notations/fermata",
        "notations/arpeggiate",
        "notations/slur",
        "notations/technical/harmonic",
        "notations/technical/up-bow",
        "notations/technical/down-bow",
        "notations/technical/open-string",
    ):
        for mark in element.findall(pattern):
            value = mark.get("type", mark.text or "").strip()
            if mark.tag == "harmonic" and len(mark):
                value = mark[0].tag
            marks.append(
                Mark(
                    note.position,
                    mark.tag,
                    value,
                    note.staff,
                    voice=note.voice,
                    pitch=note.pitch,
                )
            )
    marks.extend(
        _dynamic_marks(
            element.findall("notations/dynamics/*"), note.position, note.staff, note
        )
    )
    return marks


def _dynamic_marks(
    dynamics: list[Element], position: Position, staff: int, note: Note | None = None
) -> list[Mark]:
    return [
        Mark(
            position,
            "dynamic",
            (dynamic.text or "").strip()
            if dynamic.tag == "other-dynamics"
            else dynamic.tag,
            staff,
            voice=note.voice if note else None,
            pitch=note.pitch if note else None,
        )
        for dynamic in dynamics
    ]


def _direction_marks(
    direction: Element,
    position: Position,
    staff: int,
    wedges: dict[tuple[int, str], tuple[Position, str]],
    marks: list[Mark],
) -> None:
    marks.extend(
        _dynamic_marks(direction.findall("direction-type/dynamics/*"), position, staff)
    )
    for words in direction.findall("direction-type/words"):
        technique = (words.text or "").strip().lower().rstrip(".")
        if technique in {"pizz", "arco"}:
            marks.append(
                Mark(
                    position,
                    "string-technique",
                    technique,
                    staff,
                    voice=direction.findtext("voice"),
                )
            )
    tempo = direction.find("sound")
    metronome = direction.find("direction-type/metronome")
    if tempo is not None and "tempo" in tempo.attrib:
        marks.append(Mark(position, "tempo", tempo.attrib["tempo"], staff))
    elif metronome is not None:
        mark = MeasureParser().xmlToTempoIndication(metronome)
        if mark is not None and hasattr(mark, "getQuarterBPM"):
            bpm = mark.getQuarterBPM()
            if bpm is not None:
                marks.append(Mark(position, "tempo", str(bpm), staff))
    for wedge in direction.findall("direction-type/wedge"):
        key = (staff, wedge.get("number", "1"))
        kind = wedge.attrib["type"]
        if kind in {"crescendo", "diminuendo"}:
            wedges[key] = (position, kind)
        elif kind == "stop" and key in wedges:
            start, name = wedges.pop(key)
            marks.append(Mark(start, name, "", staff, position))


def _attribute_marks(element: Element, position: Position) -> list[Mark]:
    marks = [
        Mark(
            position,
            "key",
            " ".join(filter(None, [key.findtext("fifths"), key.findtext("mode")])),
            int(key.get("number", "0")),
        )
        for key in element.findall("key")
    ]
    for metre in element.findall("time"):
        ratio = "+".join(
            f"{group}/{unit.text}"
            for beats, unit in zip(
                metre.findall("beats"), metre.findall("beat-type"), strict=True
            )
            for group in (beats.text or "").split("+")
        )
        marks.append(
            Mark(
                position,
                "metre",
                ratio or "senza misura",
                int(metre.get("number", "0")),
            )
        )
    return marks


def _part(element: Element, name: str) -> Part:
    notes: list[Note] = []
    marks: list[Mark] = []
    chords: list[Chord] = []
    bars: list[Bar] = []
    wedges: dict[tuple[int, str], tuple[Position, str]] = {}
    parser = MeasureParser()
    divisions = 1
    measures = element.findall("measure")
    labels = [measure.get("number", str(i)) for i, measure in enumerate(measures, 1)]
    counts = Counter(labels)
    occurrences: Counter[str] = Counter()
    for index, (measure, label) in enumerate(zip(measures, labels, strict=True), 1):
        match = _BAR_NUMBER.fullmatch(label)
        bar, suffix = (int(match[1]), match[2]) if match else (index, label)
        occurrence = 0
        if counts[label] > 1:
            occurrences[label] += 1
            occurrence = occurrences[label]
        start = Position(bar, Fraction(0), suffix, label, occurrence)
        beat = maximum = last_onset = Fraction(0)
        for entry in measure:
            staff = int(entry.findtext("staff", "1"))
            duration = Fraction(entry.findtext("duration", "0")) / divisions
            position = replace(start, beat=beat)
            match entry.tag:
                case "attributes":
                    divisions = int(entry.findtext("divisions", str(divisions)))
                    marks.extend(_attribute_marks(entry, position))
                case "note":
                    if entry.find("chord") is not None:
                        position = replace(start, beat=last_onset)
                    else:
                        last_onset = beat
                        beat += duration
                    maximum = max(maximum, position.beat + duration)
                    note = _read_note(entry, position, duration, staff, parser)
                    notes.append(note)
                    marks.extend(_note_marks(entry, note))
                case "backup":
                    beat -= duration
                case "forward":
                    beat += duration
                    maximum = max(maximum, beat)
                case "direction" | "harmony" | "sound":
                    offset = Fraction(entry.findtext("offset", "0")) / divisions
                    position = replace(start, beat=beat + offset)
                    if entry.tag == "direction":
                        _direction_marks(entry, position, staff, wedges, marks)
                    elif entry.tag == "harmony":
                        if (chord := read_harmony(entry, position, staff)) is not None:
                            chords.append(chord)
                    elif "tempo" in entry.attrib:
                        marks.append(
                            Mark(position, "tempo", entry.attrib["tempo"], staff)
                        )
        bars.append(
            Bar(
                bar,
                suffix,
                maximum,
                measure.get("implicit") == "yes",
                label,
                occurrence,
            )
        )
    return Part(
        element.attrib["id"],
        name,
        tuple(bars),
        tuple(notes),
        tuple(marks),
        tuple(chords),
    )


def read_score(path: Path) -> Score:
    """Read one ABC, MusicXML or compressed MusicXML score in metric time."""
    root = _partwise(path)
    # Keep the XML cursor, full notation and chord spellings, and use music21
    # to interpret the MusicXML metadata, pitches and lyrics.
    metadata = MusicXMLImporter().xmlMetadata(root)
    title = metadata.title or ""
    names = {
        part.attrib["id"]: part.findtext("part-name", "")
        for part in root.findall("part-list/score-part")
    }
    parts = tuple(
        _part(part, names.get(part.attrib["id"], "")) for part in root.findall("part")
    )
    return Score(title, parts, tostring(root, encoding="utf-8", xml_declaration=True))
