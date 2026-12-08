"""Inputs selected by an audio production definition."""

import json
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field, replace
from functools import cached_property
from pathlib import Path
from typing import Self

from concert import ROOT
from concert.diction import lexicon, singer
from concert.performance import formats
from concert.performance.resources import resolve, resource_roots
from concert.score.check import Diagnostic, PitchRange, check_score
from concert.score.interchange import read_score
from concert.score.model import Part, Score
from concert.voice.persona import transpose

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
        if formats.version(data, path):
            try:
                formats.production_units(data.get("audio", data))
            except ValueError as error:
                raise ValueError(f"{path}: {error}") from error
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
            if formats.version(written, arrangement) and (cues := written.get("cues")):
                audio["cues"] = str(arrangement_folder / cues)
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
        """Read a named JSON input in its authored representation."""
        return json.loads(self.path(name).read_text())

    def performance(self, name: str = "performance") -> dict:
        """Read an interpretation using the renderer's internal units."""
        path = self.path(name)
        data = json.loads(path.read_text())
        if formats.version(data, path):
            try:
                formats.performance_units(data)
            except (KeyError, ValueError) as error:
                raise ValueError(f"{path}: invalid authored units ({error})") from error
        return data

    def instrument(self, part: str) -> dict:
        """Load the reusable instrument selected for a written part."""
        return json.loads((self.folder / self.audio["instruments"][part]).read_text())

    @cached_property
    def score(self) -> Score:
        """Read the selected ABC or MusicXML score."""
        return read_score(self.path("score"))

    @cached_property
    def vocal_part(self) -> Part:
        """Return the written part used by the selected singer."""
        name = self.audio["voice_part"]
        for part in self.score.parts:
            if part.name == name:
                return part
        raise ValueError(f"Unknown vocal part {name!r}")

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

    def _check_voice(self) -> tuple[Diagnostic, ...]:
        """Check a singer’s written score and range."""
        part = self.vocal_part
        limits = singer.describe(self.audio["singer"]).pitch_range
        voice_range = PitchRange(
            limits.low,
            limits.high,
            transpose({"transpose": self.audio.get("transpose", 0)}),
        )
        return check_score(
            self.score,
            self.lexicon,
            self.accent,
            ranges={self.audio["voice_part"]: voice_range},
            part_names={part.name},
        )

    def check_scores(self, *, whole_cast: bool = False) -> tuple[Diagnostic, ...]:
        """Check the selected written parts and, optionally, every backing voice."""
        findings = self._check_voice()
        if whole_cast:
            for name, member in self.cast.items():
                if name != self.lead and "voice" in member:
                    try:
                        findings += self.for_voice(name)._check_voice()
                    except ValueError as error:
                        raise ValueError(f"{name}: {error}") from error
        findings = tuple(dict.fromkeys(findings))
        instruments = self.audio.get("instruments", {})
        if self.arrangement is None:
            if self.cast and instruments:
                raise ValueError("Instrumental performers need an arrangement score")
            return findings
        written = {part.name for part in self.arrangement.parts}
        if self.cast and (unknown := instruments.keys() - written):
            raise ValueError(
                f"Unknown instrumental parts: {', '.join(sorted(unknown))}"
            )
        players = (
            [
                (member["part"], json.loads(Path(member["instrument"]).read_text()))
                for member in self.cast.values()
                if "instrument" in member
            ]
            if whole_cast and self.cast
            else [(part, self.instrument(part)) for part in instruments]
        )
        ranges = {}
        shift = transpose({"transpose": self.audio.get("transpose", 0)})
        for part, instrument in players:
            if bounds := instrument.get("pitch_range_midi"):
                limits = PitchRange(
                    *bounds, transpose=shift + instrument.get("tuning_cents", 0) / 100
                )
                if part in ranges and ranges[part] != limits:
                    findings += check_score(self.arrangement, ranges={part: limits})
                else:
                    ranges[part] = limits
        return tuple(
            dict.fromkeys(findings + check_score(self.arrangement, ranges=ranges))
        )
