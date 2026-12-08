"""Translate versioned production inputs into the renderer's established units."""

from fractions import Fraction
from pathlib import Path


def version(data: dict, source: Path | str) -> int:
    """Identify a legacy document or a supported versioned document."""
    if "format_version" not in data:
        return 0
    value = data["format_version"]
    if type(value) is not int or value != 1:
        raise ValueError(f"{source}: unsupported format_version {value!r}")
    return value


def eighths(quarters: float | str) -> float:
    """Convert an authored quarter-note quantity to the internal clock unit."""
    if type(quarters) not in (int, float, str):
        raise ValueError(f"Expected a quarter-note quantity, got {quarters!r}")
    try:
        return float(2 * Fraction(str(quarters)))
    except (ValueError, ZeroDivisionError, OverflowError) as error:
        raise ValueError(f"Invalid quarter-note quantity {quarters!r}") from error


def _rename(data: dict, names: dict[str, str]) -> None:
    for authored, internal in names.items():
        if internal in data:
            raise ValueError(
                f"Use {authored!r} instead of {internal!r} in format version 1"
            )
        if authored in data:
            data[internal] = data.pop(authored)


def _ordered_units(data: dict, name: str, *fields: str) -> None:
    if name in data:
        settings = data[name]
        if not isinstance(settings, dict):
            raise ValueError(f"{name!r} requires named fields in format version 1")
        data[name] = [settings[field] for field in fields]


def production_units(data: dict) -> None:
    """Normalise the versioned transposition field for rendering."""
    _rename(data, {"transpose_semitones": "transpose"})


def performance_units(data: dict) -> None:
    """Normalise versioned interpretation fields without changing the DSP."""
    for phrase in data.get("phrases", ()):
        _rename(phrase, {"breath_length_seconds": "breath_length"})
        _ordered_units(phrase, "quiet_vibrato", "extent_semitones", "onset_seconds")
        _ordered_units(
            phrase.get("voice", {}),
            "instability",
            "onset_seconds",
            "ramp_seconds",
            "pitch_cents",
            "level_db",
            "breath",
        )
        tempo = phrase.get("tempo", {})
        _rename(tempo, {"pickup_quarters": "pickup"})
        if "pickup" in tempo:
            tempo["pickup"] = eighths(tempo["pickup"])
        for syllable in phrase.get("syllables", {}).values():
            _rename(
                syllable,
                {"late_seconds": "late", "pitch_slide_semitones": "pitch_slide"},
            )
            _ordered_units(syllable, "vibrato", "extent_semitones", "onset_seconds")
            _ordered_units(
                syllable, "vibrato_fade", "onset_seconds", "duration_seconds"
            )
            _ordered_units(
                syllable,
                "pitch_break",
                "height_semitones",
                "delay_seconds",
                "width_seconds",
            )
    for section in data.get("instrumental_sections", ()):
        _rename(
            section,
            {"duration_quarters": "eighths", "performed_quarters": "performed_eighths"},
        )
        section["eighths"] = eighths(section["eighths"])
        section["performed_eighths"] = eighths(section["performed_eighths"])
    for player in data.get("players", {}).values():
        _rename(
            player,
            {
                "lay_back_seconds": "lay_back",
                "timing_spread_seconds": "timing_spread",
                "roll_spread_seconds": "roll_spread",
                "strum_spread_seconds": "strum_spread",
                "ring_seconds": "ring",
            },
        )
        for note in player.get("overrides", {}).values():
            _rename(note, {"ring_seconds": "ring"})
            for edge in ("start", "end"):
                if edge in note:
                    change = note[edge]
                    if not isinstance(change, dict):
                        raise ValueError(
                            f"Instrument note {edge} needs offset_quarters and offset_seconds"
                        )
                    note[edge] = (
                        eighths(change.get("offset_quarters", 0)),
                        change.get("offset_seconds", 0),
                    )
            controls = note.get("controls", {})
            _rename(controls, {"shape_quarters": "shape"})
            if "shape" in controls:
                controls["shape"] = [
                    (eighths(offset), gain) for offset, gain in controls["shape"]
                ]
    if "footfalls" in data:
        data["footfalls"] = [
            (eighths(hit["at_quarters"]), hit.get("offset_seconds", 0), hit["weight"])
            for hit in data["footfalls"]
        ]
