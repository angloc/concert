"""Render an audio production and its individually cast musicians."""

import argparse
import json
import math
from array import array
from dataclasses import asdict, dataclass
from itertools import groupby
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter

from concert import ROOT
from concert.band import arrange
from concert.band import render as band
from concert.band.dsp import write_wav
from concert.diction import connected
from concert.mix import mix
from concert.performance import formats, perform, remix
from concert.performance import score as score_model
from concert.performance.authoring import at_source
from concert.performance.production import DEFAULT, Production
from concert.performance.resources import resource_roots
from concert.prosody import catalogue
from concert.prosody import edits as prosody_edits
from concert.score.check import Diagnostic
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


def validate(production: Production) -> tuple[Diagnostic, ...]:
    """Check every written part, section and backing tempo before rendering."""
    findings = _written_findings(production)
    validate_references(production)
    return findings


def _written_findings(production: Production) -> tuple[Diagnostic, ...]:
    findings = production.check_scores(whole_cast=True)
    errors = [str(finding) for finding in findings if finding.severity == "error"]
    if errors:
        raise ValueError("\n".join(errors))
    return findings


@dataclass
class BandPlan:
    """Resolved arrangement for grouped and individual stems."""

    group: arrange.Arrangement
    players: dict[str, tuple[str, arrange.Arrangement]]


def validate_references(production: Production) -> BandPlan:
    """Resolve production references without fitting voices or writing audio."""
    source = production.documents.get(
        "production", production.folder / "production.json"
    )
    cue_source = production.path("cues") if "cues" in production.audio else source
    cues = production.data("cues") if "cues" in production.audio else {}
    with at_source(cue_source, "format_version"):
        coordinates = bool(formats.version(cues, cue_source))
    with at_source(production.path("performance"), code="invalid-performance"):
        lead = score_model.build(production=production, include_coordinates=coordinates)
    names = perform.validate_cues(lead, cues, production.vocal_part, cue_source)
    settings = production.audio.get("mix", {})
    mix_cues = [(("fade", i), cue) for i, cue in enumerate(settings.get("fade") or ())]
    if change := settings.get("room_change"):
        mix_cues.append((("room_change", "cue"), change["cue"]))
    for field, cue in mix_cues:
        with at_source(source, "mix", *field, code="invalid-mix-cue"):
            if cue not in names:
                raise ValueError(f"Unknown cue {cue!r}")
    clock = TempoMap(**lead["tempo"])
    players = {}
    for section in production.sections:
        with at_source(
            production.documents.get("song", source),
            "sections",
            section,
            code="invalid-section",
        ):
            if not section_windows(production, lead, [section]):
                raise ValueError(f"Section {section!r} does not select any phrases")
    for name, member in production.cast.items():
        if "instrument" in member:
            with at_source(Path(member["instrument"]), code="invalid-instrument"):
                model = json.loads(Path(member["instrument"]).read_text())
            with at_source(
                production.path("band_performance"),
                "players",
                member["part"],
                code="invalid-player",
            ):
                instrument = arrange.from_score(
                    lead,
                    production=production,
                    player=member | {"model": model},
                    windows=_windows(production, lead, member),
                )
                family = {"bowed": "strings", "pipes": "other"}.get(
                    model["family"], model["family"]
                )
                players[name] = family, instrument
        elif name != production.lead:
            with at_source(Path(member["performance"]), code="invalid-performance"):
                score_model.build(
                    production=production.for_voice(name), shared_clock=clock
                )

    with at_source(source, "audio", code="invalid-arrangement"):
        return BandPlan(arrange.from_score(lead, production=production), players)


@dataclass
class ProductionPlan:
    """Render-ready vocal and instrumental plans on one common clock."""

    lead: str
    voices: dict[str, perform.VoicePlan]
    windows: dict[str, list[tuple[float, float]] | None]
    band: BandPlan
    timings: dict
    edited_lines: list[int]

    @property
    def score(self) -> dict:
        """The lead score supplies the clock and mix settings."""
        return self.voices[self.lead].score


def _phrase_inputs(production: Production) -> dict:
    return {"production": remix.inputs(production), "rules": connected.load()}


def build_plan(
    source: Path,
    production: Production,
    build: Path,
    *,
    strict: bool = False,
    fit: bool = False,
    prosody: Path | None = None,
    editor_score: bool = False,
    fitted_from: Path | None = None,
    from_plan: Path | None = None,
) -> ProductionPlan:
    """Plan the whole cast and publish the resolved inputs and feasibility findings."""
    started = perf_counter()
    findings = _written_findings(production)
    band_plan = validate_references(production)
    edits = prosody_edits.read(prosody, source, production) if prosody else {}
    reuse = None
    if from_plan is not None:
        if len(edits) != 1:
            raise ValueError("--from-plan requires exactly one edited line")
        reuse_file = from_plan / "audition-reuse.json"
        if not reuse_file.is_file():
            raise ValueError(
                "Prepare the reuse directory with an unedited concert-reference plan"
            )
        reuse = json.loads(reuse_file.read_text())
        if reuse["format_version"] != 1 or reuse["inputs"] != _phrase_inputs(
            production
        ):
            raise ValueError("The saved plan has different production inputs or rules")
    lead = production.lead or "voice"
    cast = production.cast or {
        lead: {
            "voice": production.audio["singer"],
            "part": production.audio["voice_part"],
        }
    }
    voices, files = {}, {}
    clock = None
    ready = True
    timings = {"validation_seconds": perf_counter() - started, "voices": {}}
    for name in (lead, *(name for name in cast if name != lead)):
        member = cast[name]
        written = production.check_performer(name) if production.cast else findings
        files[name] = {
            "part": member["part"],
            "written_findings": [str(f) for f in written if f.part == member["part"]],
        }
        if "instrument" in member:
            continue
        selected = production if name == lead else production.for_voice(name)
        relative = Path() if name == lead else Path("cast", name)
        folder = build / relative
        plan, elapsed = perform.prepare_voice(
            source,
            selected,
            folder,
            fit=fit,
            clock=clock,
            edits=edits if name == lead else None,
            fitted_from=fitted_from / relative if fitted_from is not None else None,
            capture_context=editor_score and not edits and name == lead,
            reuse=reuse if name == lead else None,
        )
        if name == lead:
            clock = TempoMap(**plan.score["tempo"])
        voices[name] = plan
        timings["voices"][name] = elapsed
        files[name]["findings"] = str(relative / "plan-check.json")
        if perform.write_voice_plan(plan, folder, strict=strict):
            (folder / "voice-settings.json").write_text(json.dumps(plan.voice_settings))
            files[name].update(
                score=str(relative / "score.json"),
                controls=str(relative / "perf.json"),
                shapes=str(shapes.build_path(relative, plan.score["singer"])),
                voice_settings=str(relative / "voice-settings.json"),
            )
        else:
            ready = False
    voice = voices[lead]
    if "score" not in files[lead]:
        (build / "production-timeline.json").write_text(json.dumps(voice.timeline))
    windows = {
        name: _windows(production, voice.score, member) for name, member in cast.items()
    }
    for name, spans in windows.items():
        files[name]["windows"] = spans
    if editor_score:
        ref = prosody_edits.reference(source)
        (build / "prosody-score.json").write_text(
            json.dumps(
                {
                    "version": 2,
                    "production": ref,
                    "score": catalogue(production, ref),
                    "lines": {},
                }
            )
        )
    (build / "arrangement-plan.json").write_text(
        json.dumps(asdict(band_plan), default=sorted) + "\n"
    )
    edited_lines = [i + 1 for i in edits]
    (build / "resolved-plan.json").write_text(
        json.dumps(
            {
                "format_version": 1,
                "production": str(source.resolve()),
                "lead": lead,
                "duration": voice.score["total"],
                "timeline": "production-timeline.json",
                "arrangement": "arrangement-plan.json",
                "performers": files,
                "ready": ready,
                "edited_lines": edited_lines,
            },
            indent=2,
        )
        + "\n"
    )
    timings["workload"] = {
        "title": voice.score["title"],
        "duration_seconds": voice.score["total"],
        "voices": len(voices),
        "instruments": len(band_plan.players),
    }
    timings["planning_seconds"] = perf_counter() - started
    if not ready:
        raise ValueError("Preflight refused the performance.")
    if editor_score and not edits and voice.phrase_context:
        snapshot = {
            "format_version": 1,
            "inputs": _phrase_inputs(production),
            "context": voice.phrase_context,
            "segments": voice.controls["segs"],
            "shapes": voice.shapes,
            "reductions": voice.reductions,
            "search": voice.search,
        }
        with TemporaryDirectory(dir=build) as temporary:
            path = Path(temporary) / "audition-reuse.json"
            path.write_text(json.dumps(snapshot))
            path.replace(build / path.name)
    return ProductionPlan(lead, voices, windows, band_plan, timings, edited_lines)


def _windows(production, score, member):
    return (
        section_windows(production, score, member["sections"])
        if "sections" in member
        else None
    )


def voice_audio(
    plan: perform.VoicePlan,
    windows: list[tuple[float, float]] | None,
    member: dict,
    *,
    line: int | None = None,
    span: tuple[int, int] | None = None,
) -> array:
    """Render selected preplanned phrases on the common sample clock."""
    perf = sing.prepare(plan.controls, plan.score)
    perf["_shapes"] = plan.shapes
    perf["_line_cfg"] = plan.voice_settings
    lines = [
        item["i"]
        for item in plan.score["lines"]
        if (line is None or item["i"] == line)
        and (
            windows is None or any(start <= item["t0"] < end for start, end in windows)
        )
    ]
    return sing.timeline(perf, lines, offset_ms=member.get("offset_ms", 0), span=span)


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


def _band(production, plan, build, stage, angles, tracks):
    score = plan.score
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
    group = plan.band.group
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
        family, player = plan.band.players[name]
        stem = f"{family}_{name}"
        tracks[name] = stem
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
            position = remix.seat(angle, height=position[2])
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
    roots: tuple[Path, ...] = (),
) -> dict:
    """Render the cast and master its stereo mix in the specified build directory."""
    started = perf_counter()
    rendered_inputs = remix.inputs(production)
    build.mkdir(parents=True, exist_ok=True)
    (build / remix.MANIFEST).unlink(missing_ok=True)
    tracks = {production.lead: "voice"} if production.lead else {}
    plan = build_plan(source, production, build, strict=strict, fit=fit)
    score = plan.score
    lead_started = perf_counter()
    duration = score["total"]
    wet = 10 ** (score["mix"].get("wet_db", 0) / 20)
    angles = {}
    stage = {}
    lead = production.cast.get(production.lead, {})
    path = build / "voice.wav"
    sing.write(path, voice_audio(plan.voices[plan.lead], plan.windows[plan.lead], lead))
    if "stage_degrees" in lead:
        angle = angles["voice"] = lead["stage_degrees"]
        gain, early, late, position = mix.STAGE["voice"]
        stage["voice"] = (
            gain,
            early * wet,
            late * wet,
            position if angle == 0 else remix.seat(angle, 1.6),
        )

    lead_seconds = perf_counter() - lead_started
    band_started = perf_counter()
    replaced = _band(production, plan, build, stage, angles, tracks)
    band_seconds = perf_counter() - band_started
    backing_started = perf_counter()
    for name, member in production.cast.items():
        if name == production.lead or "voice" not in member:
            continue
        windows = plan.windows[name]
        stem = f"voice_{name}"
        tracks[name] = stem
        gain = _backing_stem(
            build / f"stem_{stem}.wav",
            voice_audio(plan.voices[name], windows, member),
            windows,
            duration,
            member.get("level_lufs", -23),
        )
        angle = angles[stem] = member.get("stage_degrees", 0)
        stage[stem] = (gain, 0.42 * wet, 0.42 * wet, remix.seat(angle))

    backing_seconds = perf_counter() - backing_started
    mix_started = perf_counter()
    report = mix.mix_production(
        path,
        build / "mix.wav",
        build,
        extra_stage=stage,
        extra_angles=angles,
        replaced_stems=replaced,
    )
    (build / "report.json").write_text(json.dumps(report, indent=1))
    remix.save(
        source, production, build, roots or resource_roots(), rendered_inputs, tracks
    )
    (build / "stage-timings.json").write_text(
        json.dumps(
            plan.timings
            | {
                "lead_synthesis_seconds": lead_seconds,
                "band_synthesis_seconds": band_seconds,
                "backing_synthesis_seconds": backing_seconds,
                "mix_and_save_seconds": perf_counter() - mix_started,
                "total_seconds": perf_counter() - started,
            },
            indent=2,
        )
        + "\n"
    )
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
                    roots=resource_roots(args.resource_path),
                )
            )
        )
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
