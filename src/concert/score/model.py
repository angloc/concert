"""The metric data shared by ABC and MusicXML scores."""

from dataclasses import dataclass, field
from fractions import Fraction


@dataclass(frozen=True, order=True)
class Position:
    """A written bar number and zero-based offset in quarter notes."""

    bar: int
    beat: Fraction
    suffix: str = ""


@dataclass(frozen=True)
class Lyric:
    """A written syllable, its verse, word boundary and melisma."""

    text: str
    verse: str
    syllabic: str | None
    extend: str | None


@dataclass(frozen=True)
class Note:
    """A note, unpitched event or rest, with its written voice and staff."""

    position: Position
    duration: Fraction
    pitch: Fraction | None
    spelling: str | None
    tie: str | None
    voice: str
    staff: int
    lyrics: tuple[Lyric, ...]
    rest: bool
    hidden: bool


@dataclass(frozen=True)
class Mark:
    """A notation mark at a metric position, optionally spanning to an end."""

    position: Position
    kind: str
    value: str
    staff: int
    end: Position | None = None
    voice: str | None = None
    pitch: Fraction | None = None


@dataclass(frozen=True)
class Chord:
    """The written harmony and its meaning as pitch classes."""

    position: Position
    symbol: str
    root: int
    bass: int
    pitch_classes: frozenset[int]
    staff: int


@dataclass(frozen=True)
class Bar:
    """A bar as written, including its actual duration in quarter notes."""

    number: int
    suffix: str
    duration: Fraction
    implicit: bool = False


@dataclass(frozen=True)
class Part:
    """One written part, which can have several staves."""

    id: str
    name: str
    bars: tuple[Bar, ...]
    notes: tuple[Note, ...]
    marks: tuple[Mark, ...]
    chords: tuple[Chord, ...]


@dataclass(frozen=True)
class Score:
    """A read-only score with MusicXML notation for lossless interchange."""

    title: str
    parts: tuple[Part, ...]
    _musicxml: bytes = field(repr=False, compare=False)

    @property
    def chord_line(self) -> tuple[Chord, ...]:
        """Return the written harmony, preferring a part dedicated to chords."""
        parts = [part for part in self.parts if part.chords]
        reference = next(
            (part for part in parts if all(note.rest for note in part.notes)),
            parts[0] if parts else None,
        )
        return reference.chords if reference else ()
