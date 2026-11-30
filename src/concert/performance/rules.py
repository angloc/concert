"""Translate vocal notation and mood into timing, dynamics and voice colour."""

import math
from collections.abc import Callable
from dataclasses import dataclass
from fractions import Fraction
from statistics import median

from concert.score.model import Chord, Note, Part, Position

WEIGHTS = {
    "phrase_arch": 1.0,
    "final_ritard": 0.055,
    "punctuation": 0.012,
    "duration_contrast": 0.008,
    "high_loud": 0.18,
    "melodic_charge": 0.12,
}
ARC_FIELDS = ("start", "peak", "end", "peak_at", "scoop", "fall")
TEMPO_FIELDS = ("pickup_stretch", "body_stretch", "final_stretch", "rest_stretch")
DYNAMICS = {
    "ppp": 0.20,
    "pp": 0.29,
    "p": 0.41,
    "mp": 0.48,
    "mf": 0.56,
    "f": 0.66,
    "ff": 0.77,
    "fff": 0.86,
}


@dataclass(frozen=True)
class PhraseRules:
    """Rule results in score order, ready for the tempo and voice planners."""

    arc: list[float]
    colour: str
    stretches: list[float]
    high_loud: float
    charge: list[float]
    overrides: int


class RuleSet:
    """Read the score evidence once and resolve each phrase under its mood preset."""

    def __init__(
        self,
        performance: dict,
        part: Part,
        chords: tuple[Chord, ...],
        at: Callable[[Position], float],
        scales: dict[str, float],
    ) -> None:
        self._performance = performance
        self._at = at
        self._scales = scales
        self._dynamics = sorted(
            (at(m.position), DYNAMICS[m.value])
            for m in part.marks
            if m.kind == "dynamic" and m.value in DYNAMICS
        )
        self._wedges = sorted(
            (at(m.position), at(m.end), 1 if m.kind == "crescendo" else -1)
            for m in part.marks
            if m.kind in {"crescendo", "diminuendo"} and m.end is not None
        )
        self._punctuation = {
            m.position: 1.0 if m.kind == "breath-mark" else 2.0
            for m in part.marks
            if m.kind in {"breath-mark", "caesura", "fermata"}
        }

        def metric(position: Position) -> tuple[int, str, Fraction]:
            return position.bar, position.suffix, position.beat

        self._metric = metric
        self._harmony = sorted((metric(chord.position), chord.root) for chord in chords)
        self._keys = sorted(
            (at(m.position), int(key[0]) * 7 + (9 if key[1:] == ["minor"] else 0))
            for m in part.marks
            if m.kind == "key"
            if (key := m.value.split()) and key[0].lstrip("-").isdigit()
        )

    def phrase(self, phrase: dict, entries: list[tuple[Note, dict]]) -> PhraseRules:
        """Resolve rule values and apply the phrase's explicit overrides."""
        name = phrase.get("preset", phrase["mood"])
        preset = self._performance.get("mood_presets", {}).get(name, {})
        overrides = self._performance["rules"].get("weights", {})
        weights = WEIGHTS | overrides | preset.get("weights", {})
        weights = {
            name: value * self._scales.get(name, 1) for name, value in weights.items()
        }
        colour = phrase.get(
            "colour", preset.get("colour", next(iter(self._performance["colour"])))
        )
        durations = [sum(n["d"] for n in syl["notes"]) for _, syl in entries]
        start = self._at(entries[0][0].position)
        last = self._at(entries[-1][0].position)
        end = last + durations[-1]
        level = next((v for pos, v in reversed(self._dynamics) if pos <= start), 0.45)
        wedge = next(
            (direction for a, b, direction in self._wedges if a < end and b > start), 0
        )
        arch = weights["phrase_arch"]
        # The three envelope levels are fractions of the voice's dynamic range.
        arc = {
            "start": level,
            "peak": level + arch * (0.13 + 0.03 * wedge),
            "end": level + arch * (0.045 * wedge - 0.035),
            "peak_at": 0.39 + 0.05 * wedge,
            "scoop": 0.7,
            "fall": 0.45,
        }
        explicit_arc = phrase.get("arc", {})
        if isinstance(explicit_arc, list):
            arc.update(zip(ARC_FIELDS, explicit_arc, strict=True))
        else:
            arc.update(explicit_arc)
        tempo = phrase.get("tempo", {})
        typical_duration = median(durations)
        pickup = tempo.get("pickup", 0)
        stretches = []
        charge = []
        for index, (note, syl) in enumerate(entries):
            length = durations[index]
            if self._at(note.position) - start < pickup:
                stretch = tempo.get("pickup_stretch", 1)
            elif index == len(entries) - 1:
                stretch = tempo.get(
                    "final_stretch", 1 + weights["final_ritard"] * min(1, length / 2)
                )
            else:
                stretch = tempo.get("body_stretch", 1)
            punctuation = max(
                self._punctuation.get(note.position, 0),
                0.5 if syl["text"].endswith((",", ";", ":")) else 0,
                1.0 if syl["text"].endswith((".", "!", "?")) else 0,
            )
            stretch += weights["punctuation"] * punctuation
            # A bounded logarithmic contrast treats doubled and halved notes symmetrically.
            contrast = max(-1, min(1, math.log2(length / typical_duration)))
            stretch += weights["duration_contrast"] * contrast
            stretches.append(max(0.25, stretch))

            position = self._at(note.position)
            tonic = next((p for at, p in reversed(self._keys) if at <= position), 0)
            metric_position = self._metric(note.position)
            root = next(
                (p for at, p in reversed(self._harmony) if at <= metric_position), tonic
            )
            fifths = (int(note.pitch - root) * 7) % 12
            charge.append(weights["melodic_charge"] * min(fifths, 12 - fifths))

        return PhraseRules(
            [arc[name] for name in ARC_FIELDS],
            colour,
            stretches,
            weights["high_loud"],
            charge,
            len(explicit_arc) + len(tempo.keys() & set(TEMPO_FIELDS)),
        )
