"""Diagnose structural and musical issues in a written score."""

import argparse
import sys
from bisect import bisect_right
from collections import defaultdict
from dataclasses import dataclass
from fractions import Fraction
from functools import cache
from pathlib import Path
from typing import Literal
from xml.etree.ElementTree import ParseError

from defusedxml.common import DefusedXmlException
from music21.key import KeySignature

from concert.diction.lexicon import load_accent, load_lexicon, stresses

from .interchange import read_score
from .model import Chord, Lyric, Part, Position, Score


@dataclass(frozen=True)
class Diagnostic:
    """A score finding at a written part, bar and beat."""

    part: str
    position: Position
    severity: Literal["error", "advisory"]
    code: str
    message: str

    def __str__(self) -> str:
        bar = f"{self.position.bar}{self.position.suffix}"
        return (
            f"{self.part}, bar {bar}, beat {self.position.beat + 1}: "
            f"{self.severity} [{self.code}] {self.message}"
        )


@dataclass(frozen=True)
class PitchRange:
    """Inclusive MIDI bounds and the part's written-to-sounding transposition."""

    low: int
    high: int
    transpose: float = 0

    def __post_init__(self) -> None:
        if not 0 <= self.low <= self.high <= 127:
            raise ValueError("Pitch range must use ascending MIDI bounds from 0 to 127")


def _check_range(part: Part, name: str, limits: PitchRange) -> list[Diagnostic]:
    diagnostics = []
    for note in part.notes:
        if note.pitch is None:
            continue
        sounding = float(note.pitch) + limits.transpose
        if not limits.low <= sounding <= limits.high:
            diagnostics.append(
                Diagnostic(
                    name,
                    note.position,
                    "advisory",
                    "out-of-range",
                    f"{note.spelling} sounds at MIDI {sounding:g}, outside {limits.low}–{limits.high}",
                )
            )
    return diagnostics


def _position(position: Position) -> tuple[int, str, Fraction]:
    return position.bar, position.suffix, position.beat


def _bar_lengths(part: Part, name: str) -> list[Diagnostic]:
    metres = {
        (mark.position.bar, mark.position.suffix): mark.value
        for mark in part.marks
        if mark.kind == "metre" and mark.position.beat == 0 and mark.staff in {0, 1}
    }
    lengths = []
    metre = ""
    for bar in part.bars:
        metre = metres.get((bar.number, bar.suffix), metre)
        expected = (
            4 * sum(map(Fraction, metre.split("+")))
            if metre and metre != "senza misura"
            else None
        )
        lengths.append((bar, expected))

    # ABC uses a short first bar for a pickup. A short last bar can complete it.
    pickup = Fraction(0)
    if len(lengths) > 1:
        first, expected = lengths[0]
        if expected is not None and 0 < first.duration < expected:
            pickup = first.duration

    diagnostics = []
    for index, (bar, expected) in enumerate(lengths):
        if expected is None or bar.duration == expected or bar.implicit:
            continue
        if pickup and (
            index == 0
            or (index == len(lengths) - 1 and bar.duration + pickup == expected)
        ):
            continue
        diagnostics.append(
            Diagnostic(
                name,
                Position(bar.number, Fraction(0), bar.suffix),
                "error",
                "bar-length",
                f"{bar.duration} quarter notes, expected {expected}",
            )
        )
    return diagnostics


@cache
def _key_pitches(fifths: int) -> frozenset[int]:
    return frozenset(pitch.pitchClass for pitch in KeySignature(fifths).asKey().pitches)


def _check_pitches(
    part: Part, name: str, chords: tuple[Chord, ...]
) -> list[Diagnostic]:
    signature_changes = defaultdict(list)
    for mark in sorted(part.marks, key=lambda mark: _position(mark.position)):
        fifths = mark.value.split(maxsplit=1)
        if mark.kind == "key" and fifths and fifths[0].lstrip("-").isdigit():
            signature_changes[mark.staff].append(
                (_position(mark.position), _key_pitches(int(fifths[0])))
            )

    chord_positions = [_position(chord.position) for chord in chords]
    diagnostics = []
    for note in part.notes:
        if note.pitch is None:
            continue
        position = _position(note.position)
        pitch_class = note.pitch % 12
        changes = signature_changes[note.staff] + signature_changes[0]
        signature = max(
            (change for change in changes if change[0] <= position),
            key=lambda change: change[0],
            default=None,
        )
        if signature is not None and pitch_class not in signature[1]:
            diagnostics.append(
                Diagnostic(
                    name,
                    note.position,
                    "advisory",
                    "out-of-key",
                    f"{note.spelling} is outside the key signature",
                )
            )
        chord_index = bisect_right(chord_positions, position) - 1
        if chord_index >= 0 and pitch_class not in chords[chord_index].pitch_classes:
            diagnostics.append(
                Diagnostic(
                    name,
                    note.position,
                    "advisory",
                    "out-of-chord",
                    f"{note.spelling} is outside {chords[chord_index].symbol}",
                )
            )
    return diagnostics


def _check_lyrics(
    part: Part, name: str, lexicon: dict[str, list[str]] | None, accent: dict | None
) -> list[Diagnostic]:
    verses: dict[tuple[int, str, str], list[tuple[Position, Lyric]]] = defaultdict(list)
    for note in sorted(part.notes, key=lambda note: _position(note.position)):
        for lyric in note.lyrics:
            if lyric.text:
                verses[note.staff, note.voice, lyric.verse].append(
                    (note.position, lyric)
                )
    if verses and (lexicon is None or accent is None):
        raise ValueError("A score with lyrics needs a lexicon and accent")

    diagnostics = []
    for (_, _, verse), syllables in verses.items():
        word: list[tuple[Position, Lyric]] = []
        for position, lyric in syllables:
            if word and lyric.syllabic in {None, "single", "begin"}:
                diagnostics.append(_lyric_boundary(name, verse, word[0][0]))
                word.clear()
            if not word and lyric.syllabic in {"middle", "end"}:
                diagnostics.append(_lyric_boundary(name, verse, position))
                continue
            word.append((position, lyric))
            if lyric.syllabic in {"begin", "middle"}:
                continue

            word_position = word[0][0]
            text = "".join(lyric.text for _, lyric in word).strip(' ,.;:!?"“”').lower()
            text = text.replace("’", "'")
            entry = lexicon.get(text)
            if entry is None:
                entry = lexicon.get(text.strip("'"))
            if entry is None:
                diagnostics.append(
                    Diagnostic(
                        name,
                        word_position,
                        "error",
                        "unknown-word",
                        f"verse {verse}: {text!r} is missing from the lexicon",
                    )
                )
            elif len(word) != (expected := len(stresses(entry, accent))):
                diagnostics.append(
                    Diagnostic(
                        name,
                        word_position,
                        "error",
                        "lyric-syllables",
                        f"verse {verse}: {text!r} has {len(word)} written syllables, "
                        f"expected {expected}",
                    )
                )
            word.clear()
        if word:
            diagnostics.append(_lyric_boundary(name, verse, word[0][0]))
    return diagnostics


def _lyric_boundary(name: str, verse: str, position: Position) -> Diagnostic:
    return Diagnostic(
        name,
        position,
        "error",
        "lyric-boundary",
        f"verse {verse}: a written word has an incomplete syllable sequence",
    )


def check_score(
    score: Score,
    lexicon: dict[str, list[str]] | None = None,
    accent: dict | None = None,
    *,
    ranges: dict[str, PitchRange] | None = None,
    part_names: set[str] | None = None,
) -> tuple[Diagnostic, ...]:
    """Report score errors and advisories, using a lexicon and accent for lyrics."""
    chords = tuple(
        sorted(score.chord_line, key=lambda chord: _position(chord.position))
    )

    diagnostics = []
    for part in score.parts:
        name = part.name or part.id
        if part_names is not None and name not in part_names:
            continue
        findings = (
            _bar_lengths(part, name)
            + _check_pitches(part, name, chords)
            + _check_lyrics(part, name, lexicon, accent)
        )
        if ranges and name in ranges:
            findings += _check_range(part, name, ranges[name])
        diagnostics.extend(
            sorted(findings, key=lambda finding: _position(finding.position))
        )
    return tuple(diagnostics)


def main() -> int:
    """Report written score findings and return the requested status."""
    parser = argparse.ArgumentParser(
        description="Check an ABC or MusicXML score before rendering."
    )
    selection = parser.add_mutually_exclusive_group(required=True)
    selection.add_argument("score", type=Path, nargs="?")
    selection.add_argument(
        "--production",
        type=Path,
        help="check the score and arrangement against their cast",
    )
    parser.add_argument("--resource-path", type=Path, action="append", default=[])
    parser.add_argument("--lexicon", help="song lexicon for a score with lyrics")
    parser.add_argument("--accent", help="accent JSON for the lexicon")
    parser.add_argument("--strict", action="store_true", help="fail on score errors")
    args = parser.parse_args()
    if bool(args.lexicon) != bool(args.accent):
        parser.error("--lexicon and --accent must be supplied together")

    if args.production and args.lexicon:
        parser.error("The production supplies its own lexicon and accent")

    try:
        if args.production:
            from concert.performance.production import Production

            diagnostics = Production.load(
                args.production, resource_paths=args.resource_path
            ).check_scores(whole_cast=True)
        else:
            diagnostics = check_score(
                read_score(args.score),
                load_lexicon(args.lexicon) if args.lexicon else None,
                load_accent(args.accent) if args.accent else None,
            )
    except (OSError, ValueError, ParseError, DefusedXmlException) as exc:
        parser.exit(2, f"{parser.prog}: {exc}\n")

    for diagnostic in diagnostics:
        print(diagnostic, file=sys.stderr)
    return int(args.strict and any(d.severity == "error" for d in diagnostics))
