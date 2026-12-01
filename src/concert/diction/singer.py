"""Resolve a cast voice's capabilities and the settings used by the renderer."""

import json
from dataclasses import dataclass
from functools import cache
from pathlib import Path

from concert import ROOT
from concert.voice.tract import L0

DEFAULT = "baritone"


@dataclass(frozen=True)
class VocalRange:
    """Inclusive low and high pitches in MIDI semitones."""

    low: int
    high: int


@dataclass(frozen=True)
class Profile:
    """Acoustic targets and declared capabilities of a voice."""

    pitch_range: VocalRange
    comfortable_range: VocalRange
    register_transitions: tuple[VocalRange, ...]
    formants_hz: dict[str, tuple[float, ...]]
    tract_length_cm: float
    vibrato_rate_hz: tuple[float, float]
    vibrato_extent_cents: tuple[float, float]
    breath_noise_ratio: float
    agility_semitones_per_second: float

    @property
    def tract_scale(self) -> float:
        """Scale the renderer's reference tract to this voice."""
        return round(self.tract_length_cm / L0, 12)


@cache
def describe(name: str) -> Profile:
    """Return the measurable profile and capability targets for a named voice."""
    data = _profile(name)
    return Profile(
        pitch_range=VocalRange(*data["pitch_range_midi"]),
        comfortable_range=VocalRange(*data["comfortable_range_midi"]),
        register_transitions=tuple(
            VocalRange(*bounds) for bounds in data["register_transitions_midi"]
        ),
        formants_hz={
            sound: tuple(entry["formants"]) for sound, entry in targets(name).items()
        },
        tract_length_cm=data["tract_length_cm"],
        vibrato_rate_hz=tuple(data["vibrato_rate_hz"]),
        vibrato_extent_cents=tuple(data["vibrato_extent_cents"]),
        breath_noise_ratio=data["breath_noise_ratio"],
        agility_semitones_per_second=data["agility_semitones_per_second"],
    )


def load(name: str) -> dict:
    """Translate the profile into the renderer's control settings."""
    data = _profile(name)
    profile = describe(name)
    return dict(
        data["model_defaults"],
        K=profile.tract_scale,
        nv=profile.breath_noise_ratio,
        mic=data.get("mic", 0),
    )


def permissions(name: str) -> dict[str, str]:
    """Load the singer's vocal compromise permissions."""
    return _profile(name).get("permissions", {})


def targets(name: str) -> dict:
    """Read each sound's actual formant targets and the fitter's posture prior."""
    return json.loads(Path(ROOT, "singers", name, "targets.json").read_text())


@cache
def _profile(name: str) -> dict:
    return json.loads(Path(ROOT, "singers", name, "profile.json").read_text())
