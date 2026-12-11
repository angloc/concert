"""Play written instrumental parts on the production tempo map."""

import random
from collections import defaultdict
from dataclasses import dataclass, field, replace
from fractions import Fraction
from itertools import groupby

from concert.performance.production import Production
from concert.score.model import Note, Part, Position
from concert.tempo import TempoMap

DYNAMICS = {
    "ppp": 0.18,
    "pp": 0.24,
    "p": 0.30,
    "mp": 0.42,
    "mf": 0.55,
    "f": 0.72,
    "ff": 0.88,
    "fff": 1.0,
}


@dataclass
class Arrangement:
    """Timed parts, player settings and the vocal notes used for harp damping."""

    duration: float
    score_lines: list[dict]
    harp: list[tuple[float, int, float, str, float | None]]
    strings: list[dict]
    whistle: list[list[dict]]
    drones: list[dict]
    feet: list[tuple[float, float]]
    harp_tuning: float = 0.0
    sympathetic_strings: tuple[int, ...] = ()
    damp_pitch_classes: frozenset[int] = frozenset()
    overrides: dict[str, int] = field(default_factory=dict)
    guitar: list[tuple[float, float, float, float]] = field(default_factory=list)
    bodhran: list[tuple[float, float, bool, float]] = field(default_factory=list)


@dataclass(frozen=True)
class _Entry:
    note: Note
    beat: Fraction
    anchor: str
    dynamic: float
    marks: frozenset[str]
    override: dict
    pizzicato: bool

    @property
    def pitch(self) -> int:
        return int(self.note.pitch)

    def time(self, clock: TempoMap, *, end: bool = False) -> float:
        beat = (self.beat + (self.note.duration if end else 0)) * 2
        name = "end" if end else "start"
        offset, correction = self.override.get(name, (0, 0))
        return round(clock.at(float(beat) + offset), 12) + correction


def _entries(
    part: Part, overrides: dict, *, unpitched: bool, versioned: bool
) -> list[_Entry]:
    def written_at(position: Position) -> Fraction:
        return part.bar_starts[position.label] + position.beat

    marks = defaultdict(list)
    for mark in part.marks:
        marks[mark.position].append(mark)
    directions = iter(
        sorted(
            (mark for mark in part.marks if mark.kind == "string-technique"),
            key=lambda mark: written_at(mark.position),
        )
    )
    direction = next(directions, None)
    techniques = {}
    entries: list[_Entry] = []
    ties: dict[tuple, int] = {}
    dynamics = defaultdict(lambda: DYNAMICS["mp"])
    slurs = defaultdict(int)
    seen = set()
    for note in sorted(part.notes, key=lambda n: written_at(n.position)):
        if note.rest:
            continue
        pitch = note.pitch
        if (unpitched and pitch is not None) or (
            not unpitched and (pitch is None or pitch.denominator != 1)
        ):
            expected = "an unpitched hit" if unpitched else "a semitone pitch"
            raise ValueError(
                f"{part.name}: expected {expected} at {note.position.anchor}"
            )
        while direction is not None and written_at(direction.position) <= written_at(
            note.position
        ):
            techniques[direction.staff, direction.voice] = direction
            direction = next(directions, None)
        voice = (note.staff, note.voice)
        technique = max(
            (
                mark
                for key in ((note.staff, None), voice)
                if (mark := techniques.get(key)) is not None
            ),
            key=lambda mark: written_at(mark.position),
            default=None,
        )
        kinds = {"slur"} if slurs[voice] else set()
        for mark in marks[note.position]:
            if mark.staff != note.staff or mark.voice not in (None, note.voice):
                continue
            if mark.pitch not in (None, note.pitch):
                continue
            if mark.kind == "slur":
                if mark.value == "start":
                    slurs[voice] += 1
                elif mark.value == "stop":
                    slurs[voice] = max(0, slurs[voice] - 1)
            else:
                kinds.add(mark.kind)
            if mark.kind == "dynamic" and mark.value in DYNAMICS:
                dynamics[note.staff] = DYNAMICS[mark.value]

        tie = (*voice, note.pitch)
        if note.tie in ("continue", "stop"):
            index = ties[tie]
            original = entries[index]
            entries[index] = replace(
                original,
                note=replace(
                    original.note, duration=original.note.duration + note.duration
                ),
            )
            if note.tie == "stop":
                del ties[tie]
            continue
        if note.tie == "start":
            ties[tie] = len(entries)
        pitch_key = str(int(pitch)) if pitch is not None else "unpitched"
        anchor = note.position.anchor if versioned else note.position.legacy_anchor
        key = f"{anchor}:{pitch_key}"
        if key in overrides:
            seen.add(key)
        entries.append(
            _Entry(
                note,
                written_at(note.position),
                anchor,
                dynamics[note.staff],
                frozenset(kinds),
                overrides.get(key, {}),
                technique is not None and technique.value == "pizz",
            )
        )
    if stray := overrides.keys() - seen:
        raise ValueError(
            f"{part.name}: overrides without score notes: {', '.join(sorted(stray))}"
        )
    return entries


def _harp(entries: list[_Entry], clock: TempoMap, settings: dict) -> list[tuple]:
    rolls = []
    for _, notes in groupby(entries, key=lambda entry: entry.beat):
        notes = list(notes)
        spread = (
            settings.get("roll_spread", 0.055)
            if any("arpeggiate" in note.marks for note in notes)
            else 0.0
        )
        for rank, note in enumerate(notes):
            onset = note.time(clock) + settings.get("lay_back", 0)
            onset += (rank - (len(notes) - 1) * settings.get("roll_centre", 0)) * spread
            rolls.append((note, onset))
    rng = random.Random(settings.get("seed", 0))
    ordered = sorted(
        enumerate(rolls), key=lambda pair: pair[1][0].override.get("order", pair[0])
    )
    result = []
    for _, (note, onset) in ordered:
        spec = note.override
        velocity = spec.get("velocity", note.dynamic)
        onset += rng.gauss(0, settings.get("timing_spread", 0))
        variation = rng.gauss(0, settings.get("velocity_spread", 0))
        velocity = spec.get("final_velocity", velocity + variation)
        result.append(
            (
                onset,
                note.pitch,
                max(0.08, min(0.95, velocity)),
                spec.get("kind", "harm" if "harmonic" in note.marks else "pluck"),
                spec.get("ring", settings.get("ring")),
            )
        )
    return result


def _guitar(
    entries: list[_Entry], clock: TempoMap, settings: dict, instrument: dict
) -> list[tuple[float, float, float, float]]:
    strokes = []
    tuning = instrument.get("tuning_cents", 0) / 100
    for _, group in groupby(entries, key=lambda entry: entry.beat):
        chord = list(group)
        spread = (
            settings.get("strum_spread", 0.018)
            if any("arpeggiate" in note.marks for note in chord)
            else 0.0
        )
        upstroke = any("up-bow" in note.marks for note in chord)
        chord.sort(key=lambda note: note.pitch, reverse=upstroke)
        damped = any("staccato" in note.marks for note in chord)
        for rank, note in enumerate(chord):
            start = note.time(clock)
            onset = start + settings.get("lay_back", 0) + rank * spread
            duration = note.time(clock, end=True) - start
            if damped:
                duration *= 0.4
            duration = max(0.02, duration - rank * spread)
            strokes.append((onset, note.pitch + tuning, note.dynamic, duration))
    return strokes


def _bodhran(
    entries: list[_Entry], clock: TempoMap, settings: dict, instrument: dict
) -> list[tuple[float, float, bool, float]]:
    hits = []
    for entry in entries:
        velocity = min(1.0, entry.dynamic * (1.32 if "accent" in entry.marks else 1.0))
        hits.append(
            (
                entry.time(clock) + settings.get("lay_back", 0),
                velocity,
                "staccato" in entry.marks,
                instrument["resonance_hz"],
            )
        )
    return hits


def _phrases(entries: list[_Entry], settings: dict) -> list[tuple[dict, list[_Entry]]]:
    starts = settings.get("phrases", {})
    phrases = []
    for entry in entries:
        anchor = entry.anchor
        if anchor in starts or not phrases:
            phrases.append((starts.get(anchor, {}), []))
        phrases[-1][1].append(entry)
    return phrases


def _sustained(
    entries: list[_Entry],
    clock: TempoMap,
    settings: dict,
    instrument: dict,
) -> list:
    bowed = instrument["family"] == "bowed"
    envelope = "dyn" if bowed else "b"
    phrases = []
    for phrase, written in _phrases(entries, settings):
        notes = []
        separate_next = False
        for entry in written:
            t = entry.time(clock)
            dynamic = entry.dynamic
            controls = {envelope: (dynamic * 0.8, dynamic, dynamic * 0.8)}
            duration = entry.time(clock, end=True) - t
            if "slur" in entry.marks and not separate_next:
                controls["slur" if bowed else "tongue"] = bowed
            if bowed:
                staccato = "staccato" in entry.marks
                if staccato:
                    duration *= 0.5
                    controls.update(att=0.05, rel=0.08)
                if entry.pizzicato:
                    controls["pizzicato"] = True
                if "open-string" in entry.marks:
                    controls["open_string"] = True
                if "down-bow" in entry.marks:
                    controls["bow"] = -1
                elif "up-bow" in entry.marks:
                    controls["bow"] = 1
                separate_next = staccato or entry.pizzicato
                if separate_next or "bow" in controls:
                    controls.pop("slur", None)
            controls.update(entry.override.get("controls", {}))
            controls[envelope] = tuple(controls[envelope])
            if "duration_precision" in entry.override:
                duration = round(duration, entry.override["duration_precision"])
            tuning = instrument.get("tuning_cents", 0)
            pitch = entry.pitch + tuning / 100 if tuning else entry.pitch
            notes.append(dict(t=t, d=duration, m=pitch, **controls))
        if bowed:
            phrases.append(
                {
                    "part": settings["seat"],
                    "kind": instrument["body"],
                    "players": phrase.get("players", settings.get("players", 1)),
                    "notes": notes,
                    "gain": phrase.get("gain", settings.get("gain", 1.0)),
                    "order": phrase.get("order", len(phrases)),
                    **{
                        key: instrument[key]
                        for key in ("bow", "body_scale")
                        if key in instrument
                    },
                }
            )
        else:
            phrases.append(notes)
    return phrases


def _pipes(
    entries: list[_Entry], clock: TempoMap, settings: dict, instrument: dict
) -> list[dict]:
    drones = []
    for _, chord in groupby(entries, key=lambda entry: entry.beat):
        chord = list(chord)
        first = chord[0]
        t = first.time(clock)
        end = first.time(clock, end=True)
        pitches = sorted(note.pitch for note in chord)
        controls = first.override.get("controls", {})
        drones.append(
            {
                "t0": t,
                "t1": end,
                "notes": [
                    (pitches[i] + detune, gain)
                    for i, detune, gain in instrument["voices"]
                ],
                "peak": controls.get("peak", first.dynamic),
                "seed": controls.get("seed", settings.get("seed", 0) + len(drones)),
                "shape": [(0, 0)]
                + [
                    (round(clock.at(float(first.beat * 2) + offset) - t, 4), gain)
                    for offset, gain in controls.get("shape", ())
                ]
                if "shape" in controls
                else [(0, 0), ((end - t) * 0.25, 1), (end - t, 0)],
            }
        )
    return drones


def from_score(
    sc: dict,
    *,
    production: Production | None = None,
    player: dict | None = None,
    windows: list[tuple[float, float]] | None = None,
) -> Arrangement:
    """Resolve the selected arrangement scores, instruments and player settings."""
    selected = production or Production.load()
    band = Arrangement(sc["total"], sc["lines"], [], [], [], [], [])
    if selected.arrangement is None:
        return band
    clock = TempoMap(**sc["tempo"])
    performance = selected.performance(
        "band_performance" if "band_performance" in selected.audio else "performance"
    )
    for part in selected.arrangement.parts:
        settings = performance.get("players", {}).get(part.name, {})
        if player is not None and part.name != player["part"]:
            continue
        if selected.cast and part.name not in selected.audio["instruments"]:
            continue
        instrument = (
            selected.instrument(part.name) if player is None else player["model"]
        )
        overrides = settings.get("overrides", {})
        band.overrides[part.name] = len(overrides)
        family = instrument["family"]
        entries = _entries(
            part,
            overrides,
            unpitched=family == "bodhran",
            versioned="format_version" in performance,
        )
        if windows is not None:
            entries = [
                entry
                for entry in entries
                if any(start <= entry.time(clock) < end for start, end in windows)
            ]
        match family:
            case "guitar":
                band.guitar.extend(_guitar(entries, clock, settings, instrument))
            case "bodhran":
                band.bodhran.extend(_bodhran(entries, clock, settings, instrument))
            case "harp":
                band.harp.extend(_harp(entries, clock, settings))
                band.harp_tuning = instrument["tuning_cents"]
                band.sympathetic_strings = tuple(
                    instrument.get("sympathetic_strings", ())
                )
                band.damp_pitch_classes = frozenset(
                    settings.get("damp_pitch_classes", [])
                )
            case "bowed":
                band.strings.extend(_sustained(entries, clock, settings, instrument))
            case "whistle":
                band.whistle.extend(_sustained(entries, clock, settings, instrument))
            case "pipes":
                band.drones.extend(_pipes(entries, clock, settings, instrument))
            case family:
                raise ValueError(f"{part.name}: unknown instrument family {family!r}")
    band.strings.sort(key=lambda phrase: phrase.pop("order"))
    if player is None:
        band.feet.extend(
            (round(clock.at(beat), 12) + offset, weight)
            for beat, offset, weight in performance.get("footfalls", [])
        )
    return band
