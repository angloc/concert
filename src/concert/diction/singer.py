"""Resolve a cast voice's capabilities and the settings used by the renderer."""

import json
from dataclasses import dataclass
from functools import cache
from itertools import pairwise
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
    tract_contour: tuple[tuple[float, float], ...] = ()
    variation_seed: int = 0
    register_rd_delta: float = 0

    @property
    def tract_scale(self) -> float:
        """Scale the renderer's reference tract to this voice."""
        return round(self.tract_length_cm / L0, 12)


@cache
def describe(name: str) -> Profile:
    """Return the measurable profile and capability targets for a named voice."""
    data = _profile(name)
    contour = tuple(tuple(point) for point in data.get("tract_area_cm2", ()))
    if contour and (
        contour[0][0] != 0
        or contour[-1][0] != 1
        or any(area <= 0 for _, area in contour)
        or any(left[0] >= right[0] for left, right in pairwise(contour))
    ):
        raise ValueError(
            f"{name}: tract areas need positive values at increasing positions from 0 to 1"
        )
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
        tract_contour=contour,
        variation_seed=data.get("variation_seed", 0),
        register_rd_delta=data.get("register_rd_delta", 0),
    )


def load(name: str) -> dict:
    """Translate the profile into the renderer's control settings."""
    data = _profile(name)
    profile = describe(name)
    settings = dict(
        data["model_defaults"],
        K=profile.tract_scale,
        nv=profile.breath_noise_ratio,
        mic=data.get("mic", 0),
    )

    if profile.tract_contour:
        settings["tract_contour"] = profile.tract_contour
    if profile.variation_seed:
        settings["variation_seed"] = profile.variation_seed
    if profile.register_rd_delta:
        transition = profile.register_transitions[0]
        settings["register_rd"] = (
            transition.low,
            transition.high,
            profile.register_rd_delta,
        )
    return settings


def permissions(name: str) -> dict[str, str]:
    """Load the singer's vocal compromise permissions."""
    return _profile(name).get("permissions", {})


def targets(name: str) -> dict:
    """Read each sound's actual formant targets and the fitter's posture prior."""
    data = json.loads(profile_path(name).with_name("targets.json").read_text())
    if "posture_priors" not in data:
        return data
    priors = targets(data["posture_priors"])
    return {
        sound: {"formants": frequencies, "prior": priors[sound]["prior"]}
        for sound, frequencies in data["formants_hz"].items()
    }


@cache
def _profile(name: str) -> dict:
    return json.loads(profile_path(name).read_text())


def profile_path(name: str) -> Path:
    """Locate a bundled profile or an explicitly resolved profile file."""
    path = Path(name)
    return path if path.is_absolute() else Path(ROOT, "singers", name, "profile.json")
