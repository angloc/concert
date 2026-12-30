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
from concert.performance.authoring import at_source, read_document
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
    documents: dict[str, Path] = field(default_factory=dict)

    @classmethod
    def load(
        cls,
        path: Path = DEFAULT,
        *,
        resource_paths: Sequence[Path] = (),
        environ: Mapping[str, str] | None = None,
        check_inputs: bool = False,
    ) -> Self:
        """Load the production and resolve its reusable resources."""
        path = path.resolve()
        data = read_document(path, "production", check=check_inputs)
        documents = {"production": path}
        with at_source(path, "format_version"):
            formats.check_version(data, path)
        with at_source(path, "transpose_semitones"):
            formats.production_units(data.get("audio", data))
        if "audio" in data:
            return cls(path.parent, data["audio"], documents=documents)
        roots = resource_roots(resource_paths, environ=environ)

        def find(
            reference: str,
            kind: str,
            layout: str,
            *fields: str,
            search: Sequence[Path] = roots,
        ) -> Path:
            with at_source(path, *fields, code="unresolved-resource"):
                return resolve(reference, path.parent, search, kind, layout)

        with at_source(path, "song", code="unresolved-resource"):
            song_path = find(data["song"], "songs", "{name}/song.json", "song")
        song = read_document(song_path, "song", check=check_inputs)
        documents["song"] = song_path
        sources = ("score", "performance", "cues", "lexicon")
        audio = {}
        for key in sources:
            with at_source(song_path, key, code="unresolved-resource"):
                source = (song_path.parent / song[key]).resolve()
                if check_inputs and not source.is_file():
                    raise ValueError(f"File does not exist: {source}")
                audio[key] = str(source)
        sections = song.get("sections", {})
        written_cast = {}
        arrangement_folder = song_path.parent
        vocal_score = None
        if reference := data.get("arrangement"):
            arrangement = find(
                reference,
                "arrangements",
                "{name}.json",
                "arrangement",
                search=(song_path.parent,),
            )
            documents["arrangement"] = arrangement
            arrangement_folder = arrangement.parent
            written = read_document(arrangement, "arrangement", check=check_inputs)
            with at_source(arrangement, "song", code="wrong-song"):
                if written.get("song", song_path.parent.name) != song_path.parent.name:
                    raise ValueError("Arrangement belongs to another song")
            if score := written.get("score"):
                audio["arrangement"] = str(arrangement_folder / score)
            if score := written.get("vocal_score"):
                vocal_score = str(arrangement_folder / score)
            if interpretation := written.get("performance"):
                audio["performance"] = str(arrangement_folder / interpretation)
            if "format_version" in written:
                formats.check_version(written, arrangement)
            if cues := written.get("cues"):
                audio["cues"] = str(arrangement_folder / cues)
            written_cast = written.get("cast", {})
        cast = {}
        for name, performer in data["cast"].items():
            with at_source(path, "cast", name, code="invalid-cast"):
                if not name or not name.replace("-", "").replace("_", "").isalnum():
                    raise ValueError(f"Invalid performer ID: {name!r}")
                member = written_cast.get(name, {}) | performer
                if ("voice" in member) == (
                    "instrument" in member
                ) or "part" not in member:
                    raise ValueError(
                        f"{name}: specify a part and either voice or instrument"
                    )
            with at_source(path, "cast", name, "sections", code="invalid-section"):
                if unknown := set(member.get("sections", ())) - sections.keys():
                    raise ValueError(
                        f"{name}: unknown sections {', '.join(sorted(unknown))}; "
                        f"available: {', '.join(sections)}"
                    )
            angle = member.get("stage_degrees", 0)
            with at_source(path, "cast", name, "stage_degrees", code="invalid-cast"):
                if type(angle) not in (int, float) or not -90 <= angle <= 90:
                    raise ValueError(
                        f"{name}: stage_degrees must be between -90 and 90"
                    )
            if "voice" in member:
                profile = find(
                    member["voice"],
                    "singers",
                    "{name}/profile.json",
                    "cast",
                    name,
                    "voice",
                )
                bundled = Path(
                    ROOT, "singers", profile.parent.name, "profile.json"
                ).resolve()
                member["voice"] = (
                    profile.parent.name if profile == bundled else str(profile)
                )
                with at_source(
                    path, "cast", name, "accent", code="unresolved-resource"
                ):
                    member["accent"] = str(
                        find(
                            member["accent"],
                            "accents",
                            "{name}.json",
                            "cast",
                            name,
                            "accent",
                        )
                    )
                if member.get("from_arrangement") and vocal_score is None:
                    origin = (
                        path
                        if "from_arrangement" in performer
                        else documents["arrangement"]
                    )
                    with at_source(
                        origin, "cast", name, "from_arrangement", code="invalid-cast"
                    ):
                        raise ValueError("The arrangement has no vocal score")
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
                    find(
                        member["instrument"],
                        "instruments",
                        "{name}/model.json",
                        "cast",
                        name,
                        "instrument",
                    )
                )
            cast[name] = member
        lead = data.get("lead") or next(
            (name for name, member in cast.items() if "voice" in member), ""
        )
        with at_source(path, "lead", code="invalid-cast"):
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
        return cls(path.parent, audio, cast, sections, lead, documents).for_voice(lead)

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

    def cues(self) -> dict:
        """Use the current empty cue sheet when no file is selected."""
        if "cues" not in self.audio:
            return {"format_version": 1, "cues": {}}
        path = self.path("cues")
        data = self.data("cues")
        with at_source(path, "format_version"):
            formats.check_version(data, path)
        return data

    def performance(self, name: str = "performance") -> dict:
        """Read an interpretation using the renderer's internal units."""
        path = self.path(name)
        data = json.loads(path.read_text())
        formats.check_version(data, path)
        try:
            formats.performance_units(data)
        except (KeyError, ValueError) as error:
            raise ValueError(f"{path}: invalid authored units ({error})") from error
        return data

    def instrument(self, part: str) -> dict:
        """Load the reusable instrument selected for a written part."""
        return read_document(
            self.folder / self.audio["instruments"][part], "instrument", check=True
        )

    @cached_property
    def score(self) -> Score:
        """Read the selected ABC or MusicXML score."""
        path = self.path("score")
        with at_source(path, code="invalid-score"):
            return read_score(path)

    @cached_property
    def vocal_part(self) -> Part:
        """Return the written part used by the selected singer."""
        name = self.audio["voice_part"]
        for part in self.score.parts:
            if part.name == name:
                return part
        member = next(
            (
                key
                for key, value in self.cast.items()
                if value["part"] == name and value.get("score") == self.audio["score"]
            ),
            self.lead,
        )
        with at_source(
            self.documents.get("production", self.path("score")),
            "cast",
            member,
            "part",
            code="invalid-part",
        ):
            raise ValueError(f"Unknown vocal part {name!r}")

    @cached_property
    def arrangement(self) -> Score | None:
        """Read the selected instrumental score when the production has one."""
        if self.audio.get("arrangement"):
            path = self.path("arrangement")
            with at_source(path, code="invalid-score"):
                return read_score(path)
        return None

    @cached_property
    def lexicon(self) -> dict[str, list[str]]:
        """Read the selected song lexicon."""
        path = self.path("lexicon")
        with at_source(path, code="invalid-lexicon"):
            return lexicon.load_lexicon(str(path))

    @cached_property
    def accent(self) -> dict:
        """Read the selected accent."""
        path = self.path("accent")
        with at_source(path, code="invalid-accent"):
            return lexicon.load_accent(str(path))

    def _check_voice(self) -> tuple[Diagnostic, ...]:
        """Check a singer’s written score and range."""
        part = self.vocal_part
        with at_source(
            singer.profile_path(self.audio["singer"]), code="invalid-profile"
        ):
            limits = singer.describe(self.audio["singer"]).pitch_range
        voice_range = PitchRange(
            limits.low,
            limits.high,
            transpose({"transpose": self.audio.get("transpose", 0)}),
        )
        lex, accent = self.lexicon, self.accent
        with at_source(self.path("lexicon"), code="invalid-lexicon"):
            findings = check_score(
                self.score,
                lex,
                accent,
                ranges={part.name: voice_range},
                part_names={part.name},
            )
        return tuple(replace(finding, file=self.path("score")) for finding in findings)

    def check_performer(self, name: str) -> tuple[Diagnostic, ...]:
        """Check a written part against the named performer's resources."""
        member = self.cast[name]
        if "voice" in member:
            return self.for_voice(name)._check_voice()
        part = member["part"]
        arrangement = self.arrangement
        if arrangement is None:
            raise ValueError("Instrumental performers need an arrangement score")
        limits = self._instrument_range(Path(member["instrument"]))
        findings = check_score(
            arrangement, ranges={part: limits} if limits else None, part_names={part}
        )
        return tuple(
            replace(finding, file=self.path("arrangement")) for finding in findings
        )

    def _instrument_range(self, model: Path) -> PitchRange | None:
        instrument = read_document(model, "instrument", check=True)
        if bounds := instrument.get("pitch_range_midi"):
            with at_source(model, "pitch_range_midi", code="invalid-instrument"):
                return PitchRange(
                    *bounds,
                    transpose=transpose({"transpose": self.audio.get("transpose", 0)})
                    + instrument.get("tuning_cents", 0) / 100,
                )
        return None

    def check_scores(self, *, whole_cast: bool = False) -> tuple[Diagnostic, ...]:
        """Check the selected written parts and, optionally, every backing voice."""
        findings = self._check_voice()
        if whole_cast:
            for name, member in self.cast.items():
                if name != self.lead and "voice" in member:
                    findings += self.for_voice(name)._check_voice()
        findings = tuple(dict.fromkeys(findings))
        instruments = self.audio.get("instruments", {})
        if self.arrangement is None:
            if self.cast and instruments:
                with at_source(
                    self.documents.get("production", self.folder / "production.json"),
                    "arrangement",
                    code="invalid-arrangement",
                ):
                    raise ValueError(
                        "Instrumental performers need an arrangement score"
                    )
            return findings
        written = {part.name for part in self.arrangement.parts}
        for name, member in self.cast.items():
            if "instrument" in member and member["part"] not in written:
                with at_source(
                    self.documents.get("production", self.folder / "production.json"),
                    "cast",
                    name,
                    "part",
                    code="invalid-part",
                ):
                    raise ValueError(f"Unknown instrumental part {member['part']!r}")
        players = (
            [
                (member["part"], Path(member["instrument"]))
                for member in self.cast.values()
                if "instrument" in member
            ]
            if whole_cast and self.cast
            else [(part, self.folder / model) for part, model in instruments.items()]
        )
        ranges = {}
        band_findings = ()
        for part, model in players:
            if limits := self._instrument_range(model):
                if part in ranges and ranges[part] != limits:
                    band_findings += check_score(
                        self.arrangement, ranges={part: limits}
                    )
                else:
                    ranges[part] = limits
        band_findings += check_score(self.arrangement, ranges=ranges)
        located = (
            replace(finding, file=self.path("arrangement")) for finding in band_findings
        )
        return tuple(dict.fromkeys((*findings, *located)))
