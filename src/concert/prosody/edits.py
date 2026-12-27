"""Apply offline editor coordinates to a lead phrase on the production clock."""

import json
from itertools import pairwise
from pathlib import Path

from jsonschema import Draft202012Validator

from concert import ROOT
from concert.performance.authoring import pointer
from concert.performance.production import Production
from concert.performance.rules import DYNAMICS
from concert.prosody import catalogue
from concert.tempo import TempoMap

_EDIT_ITEM = {
    "type": "object",
    "properties": {
        "beat": {"type": "number", "minimum": 0},
        "level": {"enum": list(DYNAMICS)},
    },
}
_SCHEMA = Draft202012Validator(
    {
        "type": "object",
        "required": ["version", "production", "score", "lines"],
        "properties": {
            "version": {"enum": [2, 3]},
            "production": {"type": "string"},
            "score": {"type": "object"},
            "lines": {
                "type": "object",
                "additionalProperties": {
                    "type": "object",
                    "required": ["syllables"],
                    "not": {"required": ["articulation"]},
                    "properties": {"syllables": {"type": "array", "items": _EDIT_ITEM}},
                },
            },
        },
    }
)


def reference(source: Path) -> str:
    """Use a repository-relative identifier for bundled productions."""
    source = source.resolve()
    return (
        source.relative_to(ROOT).as_posix()
        if source.is_relative_to(ROOT)
        else str(source)
    )


def read(path: Path, source: Path, production: Production) -> dict[int, tuple]:
    """Check an editor export against the current written score."""
    document = json.loads(path.read_text())
    if error := next(_SCHEMA.iter_errors(document), None):
        raise ValueError(
            f"{path}#{pointer(*error.absolute_path)}: invalid timing or dynamics document ({error.message})"
        )
    expected = catalogue(production, reference(source))
    embedded = document["score"]
    if (
        document["production"] != embedded.get("production")
        or embedded | {"production": expected["production"]} != expected
    ):
        raise ValueError(
            f"{path}: open the current production score in the editor and export the JSON"
        )
    anchors = {line["anchor"]: i for i, line in enumerate(expected["lines"])}
    resolved = {}
    for anchor, edit in document["lines"].items():
        if anchor not in anchors:
            raise ValueError(f"{path}: invalid phrase anchor {anchor!r}")
        i = anchors[anchor]
        notation = expected["lines"][i]["notation"]
        items = edit["syllables"]
        if document["version"] == 2 and any(
            "beat" not in item or "level" not in item for item in items
        ):
            raise ValueError(f"{path}: incomplete version 2 edit at {anchor}")
        beats = [
            item.get("beat", start)
            for item, start in zip(items, notation["starts"], strict=False)
        ]
        if len(items) != len(notation["starts"]) or not all(
            beat < notation["beats"] for beat in beats
        ):
            raise ValueError(f"{path}: invalid syllable timings at {anchor}")
        if any(a >= b for a, b in pairwise(beats)):
            raise ValueError(f"{path}: syllables must stay in order at {anchor}")
        resolved[i] = (
            notation["starts"],
            beats,
            [DYNAMICS.get(item.get("level")) for item in items],
        )
    return resolved


def apply(score: dict, edits: dict[int, tuple]) -> None:
    """Warp edited syllable spans while retaining the common metric clock."""
    clock = TempoMap(**score["tempo"])
    for i, (written, beats, levels) in sorted(edits.items()):
        line = score["lines"][i]
        syllables = line["syl"]
        original = [syl["t"] for syl in syllables] + [line["t1"]]
        origin = score["line_positions"][i]
        target = [
            current
            if beat == authored
            else round(clock.at(origin + 2 * (beat - written[0])), 4)
            for authored, beat, current in zip(
                written, beats, original[:-1], strict=True
            )
        ] + [line["t1"]]
        earliest = score["lines"][i - 1]["t1"] if i else 0
        if target[0] < earliest or any(a >= b for a, b in pairwise(target)):
            raise ValueError(
                f"Prosody timing overlaps another syllable or phrase on line {i + 1}"
            )
        line["t0"] = target[0]
        for j, (syl, level) in enumerate(zip(syllables, levels, strict=True)):
            if level is not None:
                syl["editor_level"] = level
            old, new = original[j], target[j]
            if (old, original[j + 1]) == (new, target[j + 1]):
                continue
            scale = (target[j + 1] - new) / (original[j + 1] - old)
            syl["t"] = new
            syl["d"] *= scale
            for note in syl["notes"]:
                note["t"] = new + (note["t"] - old) * scale
                note["d"] *= scale
            if fade := syl["interpretation"].get("vibrato_fade"):
                fade[0] = new + (fade[0] - old) * scale
                fade[1] *= scale
