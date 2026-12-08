"""The metric data shared by ABC and MusicXML scores."""

from dataclasses import dataclass, field
from fractions import Fraction
from functools import cached_property


@dataclass(frozen=True)
class Position:
    """A written bar number and zero-based offset in quarter notes."""

    bar: int
    beat: Fraction
    suffix: str = ""
    written_label: str = ""
    occurrence: int = 0

    @property
    def label(self) -> str:
        """Return the bar label, including its occurrence when qualified."""
        label = self.written_label or f"{self.bar}{self.suffix}"
        return f"{label}#{self.occurrence}" if self.occurrence else label

    @property
    def anchor(self) -> str:
        """Return the written coordinate used in authoring and diagnostics."""
        return f"{self.label}:{self.beat}"

    @property
    def legacy_anchor(self) -> str:
        """Return the coordinate spelling accepted by unversioned inputs."""
        return f"{self.bar}{self.suffix}:{self.beat}"

    @property
    def order_key(self) -> tuple[int, str, int, Fraction]:
        """Sort the occurrences of a bar before offsets within each occurrence."""
        return self.bar, self.suffix, self.occurrence, self.beat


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
    written_label: str = ""
    occurrence: int = 0

    @property
    def start(self) -> Position:
        """Return the coordinate of this bar's first position."""
        return Position(
            self.number, Fraction(0), self.suffix, self.written_label, self.occurrence
        )


@dataclass(frozen=True)
class Part:
    """One written part, which can have several staves."""

    id: str
    name: str
    bars: tuple[Bar, ...]
    notes: tuple[Note, ...]
    marks: tuple[Mark, ...]
    chords: tuple[Chord, ...]

    @cached_property
    def bar_starts(self) -> dict[str, Fraction]:
        """Give the exact score offset of each bar in written order."""
        starts = {}
        offset = Fraction(0)
        for bar in self.bars:
            starts[bar.start.label] = offset
            offset += bar.duration
        return starts

    def resolve_anchor(self, anchor: str) -> Fraction:
        """Resolve a written coordinate to quarter notes from this part's start."""
        if not isinstance(anchor, str) or ":" not in anchor:
            raise ValueError(f"{self.name}: invalid score coordinate {anchor!r}")
        label, _, raw = anchor.rpartition(":")
        numerator, slash, denominator = raw.partition("/")
        if (
            not numerator.isascii()
            or not numerator.isdecimal()
            or (
                slash
                and not (
                    denominator.isascii()
                    and denominator.isdecimal()
                    and int(denominator)
                )
            )
        ):
            raise ValueError(f"{self.name}: invalid score coordinate {anchor!r}")
        offset = Fraction(raw)
        if str(offset) != raw:
            raise ValueError(f"{self.name}: write {label}:{offset} for {anchor!r}")
        for bar in self.bars:
            written = bar.start.label
            if label == written:
                if not (
                    0 <= offset < bar.duration
                    or bar is self.bars[-1]
                    and offset == bar.duration
                ):
                    raise ValueError(f"{self.name}: offset outside bar at {anchor!r}")
                return self.bar_starts[written] + offset
        if any(bar.occurrence == 1 and bar.written_label == label for bar in self.bars):
            raise ValueError(
                f"{self.name}: ambiguous bar {label!r}. Use {label}#1, {label}#2, and so on"
            )
        raise ValueError(f"{self.name}: unknown bar in score coordinate {anchor!r}")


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
