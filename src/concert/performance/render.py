"""Render an audio production and its individually cast musicians."""

import argparse
import json
import math
from array import array
from itertools import groupby
from pathlib import Path

from concert import ROOT
from concert.band import arrange
from concert.band import render as band
from concert.band.dsp import write_wav
from concert.mix import mix
from concert.performance import perform
from concert.performance.production import DEFAULT, Production
from concert.tempo import TempoMap
from concert.voice import shapes, sing
from concert.voice.persona import transpose


def section_windows(
    production: Production, score: dict, sections: list[str]
) -> list[tuple[float, float]]:
    """Resolve song-local sections against the performed lead phrases."""
    phrases = production.data("performance")["phrases"]
    anchors = {
        phrase["start"] + marker: line[edge]
        for phrase, line in zip(phrases, score["lines"], strict=True)
        for marker, edge in (("", "t0"), ("@end", "t1"))
    }
    spans = []
    try:
        for name in sections:
            for selection in production.sections[name]:
                if isinstance(selection, dict):

                    def matches(line, selection=selection):
                        return all(
                            line[key] == value for key, value in selection.items()
                        )

                    for selected, group in groupby(score["lines"], key=matches):
                        if selected:
                            lines = list(group)
                            spans.append((lines[0]["t0"], lines[-1]["t1"]))
                else:
                    start, end = selection
                    spans.append((anchors[start], anchors[end]))
    except KeyError as error:
        raise ValueError(
            f"Unknown section or phrase anchor {error.args[0]!r}"
        ) from error
    merged = []
    for start, end in sorted(spans):
        if end <= start:
            raise ValueError(f"Section ends before it starts: {start}–{end}")
        if merged and start <= merged[-1][1]:
            merged[-1] = merged[-1][0], max(end, merged[-1][1])
        else:
            merged.append((start, end))
    return merged


def _plan(source, production, build, strict, fit, *, clock=None):
    args = ["--production", str(source), "--out", str(build)]
    if strict:
        args.append("--strict")
    if fit:
        args.append("--fit")
    perform.main(args, production=production, shared_clock=clock)
    return json.loads((build / "score.json").read_text())


def _windows(production, score, member):
    return (
        section_windows(production, score, member["sections"])
        if "sections" in member
        else None
    )


def _voice(build, windows, member):
    perf = sing.load(True, build=build)
    singer = perf["_score"]["singer"]
    perf["_shapes"] = json.loads(shapes.build_path(build, singer).read_text())
    lines = [
        line["i"]
        for line in perf["_score"]["lines"]
        if windows is None or any(start <= line["t0"] < end for start, end in windows)
    ]
    return sing.timeline(perf, lines, offset_ms=member.get("offset_ms", 0))


def _backing_stem(path, samples, windows, duration, level):
    active = array("d")
    for start, end in windows if windows is not None else [(0, duration)]:
        active.extend(samples[int(start * sing.SR) : int(end * sing.SR)])
    measured = mix.loudness([active])[0] if active else -99
    gain = 10 ** ((level - measured) / 20) / math.sqrt(2)
    samples = array("d", (value * gain for value in samples[: int(duration * sing.SR)]))
    headroom = min(1, 0.95 / max(max(samples), -min(samples), 1e-9))
    write_wav(str(path), [samples, samples], gain=headroom)
    return 1 / headroom


def _seat(angle, radius=2.8, height=1.6):
    radians = math.radians(angle)
    return (4 + radius * math.sin(radians), 4.4 + radius * math.cos(radians), height)


def _band(production, score, build, stage, angles):
    players = {
        name: member
        for name, member in production.cast.items()
        if "instrument" in member
    }
    individual = len({member["part"] for member in players.values()}) != len(
        players
    ) or any(
        "stage_degrees" in member or "sections" in member for member in players.values()
    )
    shift = transpose(score)
    group = arrange.from_score(score, production=production)
    if not individual:
        band.render(group, build, shift=shift)
        return set()
    effects = arrange.Arrangement(
        group.duration, group.score_lines, [], [], [], [], group.feet
    )
    band.render(effects, build, shift=shift, stems=("other",), write_events=False)
    events = band.events(effects)
    wet = 10 ** (score["mix"].get("wet_db", 0) / 20)
    loudness = 10 ** (score["mix"].get("band_db", 0) / 20)
    for name, member in players.items():
        model = json.loads(Path(member["instrument"]).read_text())
        family = {"bowed": "strings", "pipes": "other"}.get(
            model["family"], model["family"]
        )
        player = arrange.from_score(
            score,
            production=production,
            player=member | {"model": model},
            windows=_windows(production, score, member),
        )
        stem = f"{family}_{name}"
        band.render(
            player,
            build,
            shift=shift,
            stems=(family,),
            stem_name=stem,
            write_events=False,
        )
        for event, values in band.events(player).items():
            events[event].extend(values)
        gain, early, late, position = mix.STAGE[family]
        angle = member.get(
            "stage_degrees", (score["mix"].get("stage_degrees") or {}).get(family)
        )
        if angle is not None:
            angles[stem] = angle
        if "stage_degrees" in member:
            position = _seat(angle, height=position[2])
        stage[stem] = (gain * loudness, early * wet, late * wet, position)
    (build / "events.json").write_text(
        json.dumps(
            {
                "footfalls": sorted(events["footfalls"]),
                "whistle": sorted(events["whistle"], key=lambda event: event[0]),
                "harp": sorted(events["harp"], key=lambda event: event[0]),
            }
        )
    )
    return set(mix.STEMS + mix.ADDITIONAL_STEMS) - {"other"}


def render(
    source: Path,
    production: Production,
    build: Path,
    *,
    strict: bool = False,
    fit: bool = False,
) -> dict:
    """Render the cast and master its stereo mix in the specified build directory."""
    build.mkdir(parents=True, exist_ok=True)
    score = _plan(source, production, build, strict, fit)
    duration = score["total"]
    wet = 10 ** (score["mix"].get("wet_db", 0) / 20)
    angles = {}
    stage = {}
    lead = production.cast.get(production.lead, {})
    path = build / "voice.wav"
    sing.write(path, _voice(build, _windows(production, score, lead), lead))
    if "stage_degrees" in lead:
        angle = angles["voice"] = lead["stage_degrees"]
        gain, early, late, position = mix.STAGE["voice"]
        stage["voice"] = (
            gain,
            early * wet,
            late * wet,
            position if angle == 0 else _seat(angle, 1.6),
        )

    replaced = _band(production, score, build, stage, angles)
    for name, member in production.cast.items():
        if name == production.lead or "voice" not in member:
            continue
        folder = build / "cast" / name
        _plan(
            source,
            production.for_voice(name),
            folder,
            strict,
            fit,
            clock=TempoMap(**score["tempo"]),
        )
        windows = _windows(production, score, member)
        stem = f"voice_{name}"
        gain = _backing_stem(
            build / f"stem_{stem}.wav",
            _voice(folder, windows, member),
            windows,
            duration,
            member.get("level_lufs", -23),
        )
        angle = angles[stem] = member.get("stage_degrees", 0)
        stage[stem] = (gain, 0.42 * wet, 0.42 * wet, _seat(angle))

    report = mix.mix_production(
        path,
        build / "mix.wav",
        build,
        extra_stage=stage,
        extra_angles=angles,
        replaced_stems=replaced,
    )
    (build / "report.json").write_text(json.dumps(report, indent=1))
    return report


def main(argv: list[str] | None = None) -> None:
    """Render a complete production from the command line."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--production", type=Path, default=DEFAULT)
    parser.add_argument("--out", type=Path, default=Path(ROOT, "build"))
    parser.add_argument("--resource-path", type=Path, action="append", default=[])
    parser.add_argument("--strict", action="store_true")
    parser.add_argument(
        "--fit", action="store_true", help="refit the cast's vowel shapes"
    )
    args = parser.parse_args(argv)
    try:
        production = Production.load(args.production, resource_paths=args.resource_path)
        print(
            json.dumps(
                render(
                    args.production,
                    production,
                    args.out,
                    strict=args.strict,
                    fit=args.fit,
                )
            )
        )
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
