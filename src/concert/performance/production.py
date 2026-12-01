"""Inputs selected by an audio production definition."""

import json
from dataclasses import dataclass
from functools import cached_property
from pathlib import Path
from typing import Self

from concert import ROOT
from concert.diction import lexicon, singer
from concert.score.check import Diagnostic, PitchRange, check_score
from concert.score.interchange import read_score
from concert.score.model import Score

DEFAULT = Path(ROOT, "songs", "danny-boy", "production.json")


@dataclass(frozen=True)
class Production:
    """The audio script and the path against which its references resolve."""

    folder: Path
    audio: dict

    @classmethod
    def load(cls, path: Path = DEFAULT) -> Self:
        """Load the audio script selected by a production file."""
        return cls(path.resolve().parent, json.loads(path.read_text())["audio"])

    def path(self, name: str) -> Path:
        """Resolve a named file reference relative to the production definition."""
        return (self.folder / self.audio[name]).resolve()

    def data(self, name: str) -> dict:
        """Read a named JSON input."""
        return json.loads(self.path(name).read_text())

    def instrument(self, part: str) -> dict:
        """Load the reusable instrument selected for a written part."""
        return json.loads((self.folder / self.audio["instruments"][part]).read_text())

    @cached_property
    def score(self) -> Score:
        """Read the selected ABC or MusicXML score."""
        return read_score(self.path("score"))

    @cached_property
    def arrangement(self) -> Score | None:
        """Read the selected instrumental score when the production has one."""
        if self.audio.get("arrangement"):
            return read_score(self.path("arrangement"))
        return None

    @cached_property
    def lexicon(self) -> dict[str, list[str]]:
        """Read the selected song lexicon."""
        return lexicon.load_lexicon(str(self.path("lexicon")))

    @cached_property
    def accent(self) -> dict:
        """Read the selected accent."""
        return lexicon.load_accent(str(self.path("accent")))

    def check_scores(self) -> tuple[Diagnostic, ...]:
        """Check the score and arrangement against the sounding ranges of their cast."""
        limits = singer.describe(self.audio["singer"]).pitch_range
        voice_range = PitchRange(
            limits.low, limits.high, self.audio.get("transpose", 0)
        )
        findings = check_score(
            self.score,
            self.lexicon,
            self.accent,
            ranges={self.audio["voice_part"]: voice_range},
        )
        if self.arrangement is None:
            return findings
        instrument_ranges = {}
        for part in self.audio.get("instruments", {}):
            instrument = self.instrument(part)
            if bounds := instrument.get("pitch_range_midi"):
                instrument_ranges[part] = PitchRange(
                    *bounds, transpose=instrument.get("tuning_cents", 0) / 100
                )
        return findings + check_score(self.arrangement, ranges=instrument_ranges)
