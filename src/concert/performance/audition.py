"""Render a selected phrase with optional verified accompaniment."""

import json
import math
import wave
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter

from concert.mix import mix
from concert.performance import remix, render
from concert.performance.production import Production
from concert.voice import sing


def _cut(source: Path, output: Path, span: tuple[int, int]) -> None:
    with wave.open(str(source), "rb") as track:
        if track.getframerate() != sing.SR:
            raise ValueError(f"{source}: expected a Concert stem at {sing.SR} Hz")
        start, end = span
        track.setpos(min(start, track.getnframes()))
        pcm = track.readframes(end - start)
        pcm = pcm.ljust(
            (end - start) * track.getnchannels() * track.getsampwidth(), b"\0"
        )
        with wave.open(str(output), "wb") as clip:
            clip.setparams(track.getparams())
            clip.writeframes(pcm)


def run(
    source: Path,
    production: Production,
    build: Path,
    out: Path,
    *,
    line: int | None,
    performer: str | None,
    prosody: Path | None,
    from_render: Path | None,
    strict: bool,
    fit: bool,
    from_plan: Path | None = None,
) -> dict:
    """Write one line's audio and an account of the reused inputs."""
    started = perf_counter()
    if out.suffix.lower() != ".wav":
        raise ValueError("Audition output must be a .wav file")
    if from_plan is not None:
        if fit or from_render is not None:
            raise ValueError(
                "--from-plan uses its saved fit and produces a dry audition"
            )
        if any(
            path.resolve().is_relative_to(from_plan.resolve()) for path in (build, out)
        ):
            raise ValueError("Write the audition outside the saved plan directory")
    if from_render is not None and out.resolve().is_relative_to(from_render.resolve()):
        raise ValueError("Write the audition outside the completed render directory")
    original = remix.load(from_render) if from_render is not None else None
    if original is not None and original["inputs"] != remix.inputs(production):
        raise ValueError("The completed render has different score or cast inputs")
    selected = performer or production.lead or "voice"
    if (prosody is not None or original is not None) and selected != (
        production.lead or "voice"
    ):
        raise ValueError("An editor or accompanied audition selects the lead performer")
    if original is not None:
        remix.verify_stems(from_render, original)
    plan = render.build_plan(
        source,
        production,
        build,
        strict=strict,
        fit=fit,
        prosody=prosody,
        fitted_from=from_render,
        from_plan=from_plan,
    )
    if selected not in plan.voices:
        raise ValueError(f"Unknown vocal performer {selected!r}")
    if line is None:
        if len(plan.edited_lines) != 1:
            raise ValueError(
                "Select --line N when the document does not edit exactly one line"
            )
        line = plan.edited_lines[0]
    if from_plan is not None and [line] != plan.edited_lines:
        raise ValueError("--from-plan auditions the edited line")
    voice = plan.voices[selected]
    if not 1 <= line <= len(voice.score["lines"]):
        raise ValueError(f"Line must be between 1 and {len(voice.score['lines'])}")
    phrase = voice.score["lines"][line - 1]
    windows = plan.windows[selected]
    if windows is not None and not any(
        start <= phrase["t0"] < end for start, end in windows
    ):
        raise ValueError(f"{selected} is silent on line {line}")
    member = production.cast.get(selected, {})
    offset = member.get("offset_ms", 0) / 1000
    segments = [seg for seg in voice.controls["segs"] if seg["line"] == line - 1]
    breaths = [
        breath["t0"]
        for breath in voice.controls["breaths"]
        if breath["line"] == line - 1
    ]
    start = min(phrase["t0"], segments[0]["t0"], *breaths) + offset - 0.12
    end = max(phrase["t1"], segments[-1]["t1"]) + offset + 0.45
    span = (
        max(0, math.floor(start * sing.SR)),
        min(math.ceil(end * sing.SR), math.ceil(voice.controls["total"] * sing.SR)),
    )
    if span[1] <= span[0]:
        raise ValueError(
            f"{selected} falls outside the production clock on line {line}"
        )
    t0 = perf_counter()
    samples = render.voice_audio(voice, windows, member, line=line - 1, span=span)
    synthesis = perf_counter() - t0
    reused = {}
    out.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix=".concert-audition-", dir=out.parent) as dirname:
        folder = Path(dirname)
        path = folder / "audition.wav"
        if original is None:
            sing.write(path, samples)
        else:
            lead = folder / "voice.wav"
            sing.write(lead, samples)
            for name, digest in original["files"].items():
                if name != "voice.wav":
                    _cut(from_render / name, folder / name, span)
                    reused[name] = digest
            stage = original["stage"]
            mix.run(
                str(lead),
                str(path),
                build=folder,
                duration=(span[1] - span[0]) / sing.SR,
                stage=stage["stage"],
                stage_degrees=stage["angles"],
                room_enabled=False,
            )
        path.replace(out)
    report = {
        "performer": selected,
        "line": line,
        "file": str(out.resolve()),
        "start_seconds": span[0] / sing.SR,
        "end_seconds": span[1] / sing.SR,
        "reused_stems": reused,
        "synthesis_seconds": synthesis,
        "time_to_wav_seconds": perf_counter() - started,
    }
    if from_plan is not None:
        report["replanned_lines"] = voice.phrase_context["replanned_lines"]
    (build / "audition.json").write_text(json.dumps(report, indent=2) + "\n")
    (build / "stage-timings.json").write_text(
        json.dumps(plan.timings | report, indent=2) + "\n"
    )
    return report
