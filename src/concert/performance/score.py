"""Apply a performance tempo map and lexicon to a written vocal score."""

import math
from itertools import pairwise

from concert.diction import lexicon, singer
from concert.performance.authoring import at_source
from concert.performance.production import Production
from concert.performance.rules import RuleSet
from concert.score.model import Note, Part, Position
from concert.tempo import TempoMap
from concert.voice.gest import DIPH


def _vocal_syllables(part: Part) -> list[tuple[Note, dict]]:
    syllables = []
    for note in part.notes:
        if note.rest:
            continue
        lyric = next((lyric for lyric in note.lyrics if lyric.text), None)
        if lyric is not None:
            continues = lyric.syllabic in ("begin", "middle")
            syl = {
                "word": lyric.text.strip(",.;:!?") + ("-" if continues else ""),
                "text": lyric.text,
                "notes": [],
            }
            syllables.append((note, syl))
        elif not syllables or not (note.tie or note.lyrics):
            raise ValueError(f"Vocal note at {note.position.anchor} has no lyric")
        else:
            syl = syllables[-1][1]
        duration = float(note.duration * 2)
        if note.tie in ("continue", "stop"):
            syl["notes"][-1]["d"] += duration
        else:
            if note.pitch is None or note.pitch.denominator != 1:
                raise ValueError(f"Expected a semitone pitch at {note.position.anchor}")
            syl["notes"].append({"midi": int(note.pitch), "d": duration})
    return syllables


def _set_phones(
    syllables: list[dict], words: dict[str, list[str]], accent: dict
) -> list[str]:
    display = []
    pieces = []
    previous_links = False
    for syllable in syllables:
        pieces.append(syllable)
        if syllable["word"].endswith("-"):
            continue
        word = "".join(s["word"].rstrip("-") for s in pieces)
        sounds = lexicon.sung(word, words, accent)
        if previous_links and sounds[0][0] in lexicon.VOWEL_PHONES:
            sounds[0].insert(0, accent.get("r_optional", "R"))
        previous_links = lexicon.links_r(words[word.lower()], accent) and pieces[-1][
            "text"
        ][-1:] not in (",", ".", ";", ":", "!", "?")
        if len(sounds) != len(pieces):
            raise ValueError(f"{word!r}: expected {len(pieces)} sung syllables")
        for piece, phones in zip(pieces, sounds, strict=True):
            piece["ph"] = phones
        display.append("".join(s.pop("text") for s in pieces))
        pieces.clear()
    if pieces:
        raise ValueError("A phrase ends inside a word")
    return display


def build(
    *,
    bpm: float | None = None,
    production: Production | None = None,
    rule_scales: dict[str, float] | None = None,
    include_notation: bool = False,
    include_coordinates: bool = False,
    shared_clock: TempoMap | None = None,
) -> dict:
    """Resolve vocal timing and optionally include written positions for authoring."""
    production = production or Production.load()
    written = production.score
    part = production.vocal_part
    perf = production.performance()
    glide_advance = perf.get("glide_advance_ms", {})
    if not isinstance(glide_advance, dict) or any(
        phone not in DIPH
        or type(value) not in (int, float)
        or not math.isfinite(value)
        or value < 0
        for phone, value in glide_advance.items()
    ):
        raise ValueError(
            "glide_advance_ms must map diphthongs to non-negative milliseconds"
        )
    lex, accent = production.lexicon, production.accent
    if bpm is None:
        bpm = float(
            next(
                mark.value
                for voice in (part, written.parts[0])
                for mark in voice.marks
                if mark.kind == "tempo"
            )
        )
    eighth = 60.0 / bpm / 2.0

    syllables = _vocal_syllables(part)
    versioned = "format_version" in perf

    def authored_anchor(position: Position) -> str:
        return position.anchor if versioned else position.legacy_anchor

    starts = {
        authored_anchor(note.position): i for i, (note, _) in enumerate(syllables)
    }
    phrases = perf["phrases"]
    indices = []
    source = production.path("performance")
    for i, phrase in enumerate(phrases):
        with at_source(source, "phrases", i, "start", code="invalid-phrase"):
            start = phrase["start"]
            if start not in starts:
                if versioned:
                    part.resolve_anchor(start)
                raise ValueError(
                    f"{part.name}: no sung syllable at phrase start {start!r}"
                )
            indices.append(starts[start])
    indices.append(len(syllables))
    if not phrases or indices[0] != 0 or any(a >= b for a, b in pairwise(indices)):
        raise ValueError("Phrase starts must cover the vocal part in score order")

    spans = []
    lines = []
    bars = []
    line_positions = []
    sections = {}
    position = 0.0
    instrumental = {
        section.get("before"): section
        for section in perf.get("instrumental_sections", [])
    }
    if versioned:
        phrase_starts = {phrase["start"] for phrase in phrases}
        for i, section in enumerate(perf.get("instrumental_sections", ())):
            if "before" in section and section["before"] not in phrase_starts:
                with at_source(
                    source, "instrumental_sections", i, "before", code="invalid-section"
                ):
                    raise ValueError(f"No phrase starts at {section['before']!r}")
    written_positions = {key: at * 2 for key, at in part.bar_starts.items()}
    coordinate_knots = [(0.0, 0.0)]

    bar_starts = {
        float(written_positions[bar.start.label]): bar.number for bar in part.bars
    }

    def advance(beats: float, duration: float) -> None:
        nonlocal position
        spans.append((beats, duration))
        position += beats

    def add_section(section: dict) -> None:
        sections[section["name"]] = position
        length = section["eighths"]
        duration = section["performed_eighths"] * eighth
        if "cadence_stretch" in section:
            first = eighth * section["cadence_stretch"]
            advance(1, first)
            advance(length - 1, duration - first)
        else:
            advance(length, duration)

    def written_at(p: Position) -> float:
        return float(written_positions[p.label] + p.beat * 2)

    metres = sorted(
        (written_at(mark.position), mark.staff, mark.value)
        for mark in part.marks
        if include_notation and mark.kind == "metre"
    )

    rules = (
        RuleSet(perf, part, written.chord_line, written_at, rule_scales or {})
        if "rules" in perf
        else None
    )
    remaining = 0
    first_bars = {}
    for i, phrase in enumerate(phrases):
        start = phrase["start"]
        if start in instrumental:
            add_section(instrumental[start])
        verse = phrase["verse"]
        tempo = phrase.get("tempo", {})
        line_positions.append(position)
        entries = syllables[indices[i] : indices[i + 1]]
        interpretation = rules.phrase(phrase, entries) if rules else None
        rest_stretch = tempo.get("rest_stretch", 1)
        if interpretation:
            remaining += interpretation.overrides
        origin = written_at(entries[0][0].position)
        if include_coordinates:
            coordinate_knots.append((origin, position))
        first_bars.setdefault(verse, entries[0][0].position.bar)
        pieces = [syl for _, syl in entries]
        syllable_settings = phrase.get("syllables", {})
        if versioned:
            for anchor in sorted(
                syllable_settings.keys() - {note.position.anchor for note, _ in entries}
            ):
                with at_source(
                    source, "phrases", i, "syllables", anchor, code="invalid-syllable"
                ):
                    part.resolve_anchor(anchor)
                    raise ValueError(
                        f"{part.name}: no sung syllable at {anchor!r} in phrase {start}"
                    )
        text = _set_phones(pieces, lex, accent)
        elapsed = 0.0
        word_settings = dict(phrase.get("words", {}))
        for j, (written_note, syllable) in enumerate(entries):
            anchor = authored_anchor(written_note.position)
            if (j == 0 or not pieces[j - 1]["word"].endswith("-")) and (
                settings := word_settings.pop(anchor, None)
            ):
                syllable["word_settings"] = settings
            syllable["interpretation"] = syllable_settings.get(anchor, {})
            relative = written_at(written_note.position) - origin
            if relative > elapsed:
                rest = relative - elapsed
                advance(rest, rest * eighth * rest_stretch)
                elapsed = relative
            if interpretation:
                stretch = interpretation.stretches[j]
                syllable["melodic_charge"] = interpretation.charge[j]
            elif elapsed < tempo["pickup"]:
                stretch = tempo["pickup_stretch"]
            elif j == len(entries) - 1:
                stretch = tempo["final_stretch"]
            else:
                stretch = tempo["body_stretch"]
            # Preserve the film's bar markers at unsplit note onsets.
            for note in syllable["notes"]:
                if (bar := bar_starts.get(origin + elapsed)) is not None:
                    bars.append(
                        {
                            "line": i,
                            "bar": bar - first_bars[verse],
                            "t": position,
                            "verse": verse,
                        }
                    )
                note["t"] = position
                advance(note["d"], note["d"] * eighth * stretch)
                elapsed += note["d"]
        if word_settings:
            anchor = next(iter(word_settings))
            with at_source(source, "phrases", i, "words", anchor, code="invalid-word"):
                raise ValueError(
                    f"Word settings in phrase {start} must start a word: {anchor}"
                )
        spellings = phrase.get("display_spellings", {})
        arc = interpretation.arc if interpretation else phrase["arc"]
        colour = interpretation.colour if interpretation else phrase["colour"]
        if colour not in perf["colour"]:
            preset = phrase.get("preset", phrase["mood"])
            fields = (
                ("phrases", i, "colour")
                if "colour" in phrase
                else ("mood_presets", preset, "colour")
            )
            with at_source(source, *fields, code="invalid-colour"):
                raise ValueError(f"Unknown voice colour {colour!r}")
        lines.append(
            {
                "i": i,
                "verse": verse,
                "text": " ".join(spellings.get(word, word) for word in text),
                "mood": phrase["mood"],
                "color": colour,
                "dyn": phrase.get("dynamics", arc[:3]),
                "arc": arc,
                **({"high_loud": interpretation.high_loud} if interpretation else {}),
                "t0": line_positions[-1],
                "t1": position,
                "syl": pieces,
                "persona": perf.get("personas", {}).get(start, {}),
                **{
                    name: phrase[name]
                    for name in (
                        "breath_length",
                        "breath_depth",
                        "quiet_vibrato",
                        "voice",
                        "swell_peak",
                        "permissions",
                    )
                    if name in phrase
                },
            }
        )
        if include_notation:
            note = entries[0][0]
            first_note = note.position
            vocal_metres = [
                (at, value) for at, staff, value in metres if staff in (0, note.staff)
            ]
            first_bar = float(written_positions[first_note.label])
            end = origin + elapsed
            lines[-1]["notation"] = {
                "beats": (end - first_bar) / 2,
                "bars": [
                    [
                        label,
                        (float(at) - first_bar) / 2,
                        next(
                            (
                                value
                                for tick, value in reversed(vocal_metres)
                                if tick <= at
                            ),
                            "",
                        ),
                    ]
                    for label, at in written_positions.items()
                    if first_bar <= at < end
                ],
                "starts": [
                    (written_at(note.position) - first_bar) / 2 for note, _ in entries
                ],
            }
        if include_coordinates:
            coordinate_knots.append((origin + elapsed, position))
        if i + 1 < len(phrases) and phrases[i + 1]["start"] not in instrumental:
            next_start = written_at(syllables[indices[i + 1]][0].position)
            rest = next_start - origin - elapsed
            if rest:
                advance(rest, rest * eighth * rest_stretch)
    if None in instrumental:
        add_section(instrumental[None])

    clock = TempoMap.from_spans(spans)
    if shared_clock is not None:
        if abs(clock.positions[-1] - shared_clock.positions[-1]) > 1e-8:
            raise ValueError("Vocal part has a different metric duration from the lead")
        clock = shared_clock
    for line in lines:
        for edge in ("t0", "t1"):
            line[edge] = round(clock.at(line[edge]), 4)
        if (voice := line.get("voice")) and (instability := voice.get("instability")):
            voice["instability"] = [line["t0"] + instability[0], *instability[1:]]
        for syllable in line["syl"]:
            for note in syllable["notes"]:
                start = clock.at(note["t"])
                note["d"] = round(clock.at(note["t"] + note["d"]) - start, 4)
                note["t"] = round(start, 4)
            syllable["t"] = syllable["notes"][0]["t"]
            if fade := syllable["interpretation"].get("vibrato_fade"):
                syllable["interpretation"] = dict(
                    syllable["interpretation"],
                    vibrato_fade=[syllable["t"] + fade[0], fade[1]],
                )
            syllable["d"] = round(sum(note["d"] for note in syllable["notes"]), 4)
    for bar in bars:
        bar["t"] = clock.at(bar["t"])
    report = {}
    if rules:
        report["remaining"] = remaining
        if baseline := perf["rules"].get("baseline"):
            report["baseline"] = baseline
            report["replaced"] = baseline["overrides"] - remaining
    return {
        **(
            {
                "written_clock": [
                    *coordinate_knots,
                    (
                        float(sum(b.duration for b in part.bars) * 2),
                        clock.positions[-1],
                    ),
                ]
            }
            if include_coordinates
            else {}
        ),
        **({"rule_report": report} if rules else {}),
        **({"glide_advance_ms": glide_advance} if glide_advance else {}),
        "title": written.title,
        "bpm": bpm,
        "singer": production.audio["singer"],
        "singer_permissions": singer.permissions(production.audio["singer"]),
        "permissions": perf.get("permissions", {}),
        "transpose": production.audio.get("transpose", 0),
        "mix": production.audio.get("mix", {}),
        "colour": perf["colour"],
        "tempo": {"positions": clock.positions, "times": clock.times},
        "line_positions": line_positions,
        "sections": sections,
        "total": round(clock.times[-1], 4),
        "lines": lines,
        "bars": bars,
    }
