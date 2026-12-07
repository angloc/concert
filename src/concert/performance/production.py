"""Inputs selected by an audio production definition."""

import json
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field, replace
from functools import cached_property
from pathlib import Path
from typing import Self

from concert import ROOT
from concert.diction import lexicon, singer
from concert.performance.resources import resolve, resource_roots
from concert.score.check import Diagnostic, PitchRange, check_score
from concert.score.interchange import read_score
from concert.score.model import Score

DEFAULT = Path(ROOT, "songs", "danny-boy", "production.json")


@dataclass(frozen=True)
class Production:
    """The audio script and the path against which its references resolve."""

    folder: Path
    audio: dict

    cast: dict[str, dict] = field(default_factory=dict)
    sections: dict[str, list[list[str] | dict[str, str | int]]] = field(
        default_factory=dict
    )
    lead: str = ""

    @classmethod
    def load(
        cls,
        path: Path = DEFAULT,
        *,
        resource_paths: Sequence[Path] = (),
        environ: Mapping[str, str] | None = None,
    ) -> Self:
        """Load the production and resolve its reusable resources."""
        path = path.resolve()
        data = json.loads(path.read_text())
        if "audio" in data:
            return cls(path.parent, data["audio"])
        roots = resource_roots(resource_paths, environ=environ)
        song_path = resolve(
            data["song"], path.parent, roots, "songs", "{name}/song.json"
        )
        song = json.loads(song_path.read_text())
        sources = ("score", "performance", "cues", "lexicon")
        audio = {key: str(song_path.parent / song[key]) for key in sources}
        sections = song.get("sections", {})
        written_cast = {}
        arrangement_folder = song_path.parent
        vocal_score = None
        if reference := data.get("arrangement"):
            arrangement = resolve(
                reference,
                path.parent,
                (song_path.parent,),
                "arrangements",
                "{name}.json",
            )
            arrangement_folder = arrangement.parent
            written = json.loads(arrangement.read_text())
            if written.get("song", song_path.parent.name) != song_path.parent.name:
                raise ValueError(f"{arrangement}: arrangement belongs to another song")
            if score := written.get("score"):
                audio["arrangement"] = str(arrangement_folder / score)
            if score := written.get("vocal_score"):
                vocal_score = str(arrangement_folder / score)
            if interpretation := written.get("performance"):
                audio["performance"] = str(arrangement_folder / interpretation)
            written_cast = written.get("cast", {})
        cast = {}
        for name, performer in data["cast"].items():
            if not name or not name.replace("-", "").replace("_", "").isalnum():
                raise ValueError(f"Invalid performer ID: {name!r}")
            member = written_cast.get(name, {}) | performer
            if unknown := set(member.get("sections", ())) - sections.keys():
                raise ValueError(
                    f"{name}: unknown sections {', '.join(sorted(unknown))}; "
                    f"available: {', '.join(sections)}"
                )
            angle = member.get("stage_degrees", 0)
            if type(angle) not in (int, float) or not -90 <= angle <= 90:
                raise ValueError(f"{name}: stage_degrees must be between -90 and 90")
            if ("voice" in member) == ("instrument" in member) or "part" not in member:
                raise ValueError(
                    f"{name}: specify a part and either voice or instrument"
                )
            if "voice" in member:
                profile = resolve(
                    member["voice"],
                    path.parent,
                    roots,
                    "singers",
                    "{name}/profile.json",
                )
                bundled = Path(
                    ROOT, "singers", profile.parent.name, "profile.json"
                ).resolve()
                member["voice"] = (
                    profile.parent.name if profile == bundled else str(profile)
                )
                member["accent"] = str(
                    resolve(
                        member["accent"], path.parent, roots, "accents", "{name}.json"
                    )
                )
                if member.get("from_arrangement") and vocal_score is None:
                    raise ValueError(f"{name}: the arrangement has no vocal score")
                member["score"] = (
                    vocal_score if member.get("from_arrangement") else audio["score"]
                )
                if "performance" in member:
                    folder = (
                        path.parent
                        if "performance" in performer
                        else arrangement_folder
                    )
                    member["performance"] = str(
                        (folder / member["performance"]).resolve()
                    )
                else:
                    member["performance"] = audio["performance"]
            else:
                member["instrument"] = str(
                    resolve(
                        member["instrument"],
                        path.parent,
                        roots,
                        "instruments",
                        "{name}/model.json",
                    )
                )
            cast[name] = member
        lead = data.get("lead") or next(
            (name for name, member in cast.items() if "voice" in member), ""
        )
        if lead not in cast or "voice" not in cast[lead]:
            raise ValueError("A production needs a lead cast member with a voice")
        audio.update(
            band_performance=audio["performance"],
            mix=data.get("mix", {}),
            transpose=data.get("transpose", 0),
            instruments={
                member["part"]: member["instrument"]
                for member in cast.values()
                if "instrument" in member
            },
        )
        return cls(path.parent, audio, cast, sections, lead).for_voice(lead)

    def for_voice(self, name: str) -> Self:
        """Select one cast member while retaining common production settings."""
        member = self.cast[name]
        audio = self.audio | {
            "singer": member["voice"],
            "accent": member["accent"],
            "voice_part": member["part"],
        }
        audio.pop("variation", None)
        for key in ("score", "performance", "variation"):
            if key in member:
                audio[key] = member[key]
        return replace(self, audio=audio)

    def path(self, name: str) -> Path:
        """Resolve a named file reference relative to the production definition."""
        path = (self.folder / self.audio[name]).resolve()
        if (
            name == "accent"
            and path.parent.parent == Path(ROOT, "accents")
            and path.name == "accent.json"
        ):
            return path.parent.with_suffix(".json")
        return path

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
        if not any(part.name == self.audio["voice_part"] for part in self.score.parts):
            raise ValueError(f"Unknown vocal part {self.audio['voice_part']!r}")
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
        instruments = self.audio.get("instruments", {})
        if self.arrangement is None:
            if self.cast and instruments:
                raise ValueError("Instrumental performers need an arrangement score")
            return findings
        instrument_ranges = {}
        written = {part.name for part in self.arrangement.parts}
        if self.cast and (unknown := instruments.keys() - written):
            raise ValueError(
                f"Unknown instrumental parts: {', '.join(sorted(unknown))}"
            )
        for part in instruments:
            instrument = self.instrument(part)
            if bounds := instrument.get("pitch_range_midi"):
                instrument_ranges[part] = PitchRange(
                    *bounds, transpose=instrument.get("tuning_cents", 0) / 100
                )
        return findings + check_score(self.arrangement, ranges=instrument_ranges)
