"""Capture, replay and compare the dry vocal synthesis boundary on Linux."""

import argparse
import json
import math
import resource
from hashlib import file_digest
from pathlib import Path
from time import perf_counter

import numpy as np

PCM = np.dtype("<f8")
PEAK_RATIO = 1e-6
RMS_FLOOR_RATIO = 1e-8
RMS_RATIO = 1e-4


def digest(path: Path) -> str:
    """Fingerprint a fixture payload."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def read_json(path: Path) -> dict:
    """Read a fixture or audition metadata document."""
    return json.loads(path.read_text())


def write_json(path: Path, value: dict) -> None:
    """Write deterministic fixture metadata."""
    path.write_text(json.dumps(value, indent=2, allow_nan=False) + "\n")


def synthesise(inputs: dict) -> tuple[dict, np.ndarray, float]:
    """Time the bounded renderer call and return samples and their clock."""
    from concert.diction.opts import LEGATO
    from concert.voice import engine

    if inputs["legato"] != LEGATO:
        raise ValueError("The fixture requires matching BIDE_LEGATO settings")
    controls = inputs["controls"] | {"_voice": {inputs["line_index"]: inputs["voice"]}}
    started = perf_counter()
    first, samples = engine.render_line(
        controls, inputs["line_index"], inputs["settings"], shapes=inputs["shapes"]
    )
    elapsed = perf_counter() - started
    clock = {
        "sample_rate_hz": engine.SR,
        "channel_count": 1,
        "first_sample": first,
        "frames": len(samples),
    }
    return clock, np.asarray(samples, dtype=PCM), elapsed


def capture(build: Path, fixture: Path, line: int | None = None) -> None:
    """Freeze the resolved inputs and the reference output of a dry audition."""
    from concert.diction.opts import FIXES, LEGATO
    from concert.voice import engine, sing

    if LEGATO != FIXES:
        raise ValueError("Capture the reference with default BIDE_LEGATO settings")
    plan = read_json(build / "resolved-plan.json")
    if line is None:
        audition = read_json(build / "audition.json")
        if audition["reused_stems"] or audition["performer"] != plan["lead"]:
            raise ValueError("Capture a dry audition of the lead performer")
        line = audition["line"]
    files = plan["performers"][plan["lead"]]
    score = read_json(build / files["score"])
    if not 1 <= line <= len(score["lines"]):
        raise ValueError("Reference line is outside the lead score")
    line -= 1
    prepared = sing.prepare(read_json(build / files["controls"]), score)
    inputs = {
        "line_index": line,
        "controls": {
            "cr": prepared["cr"],
            **{
                track: prepared[track].tolist()
                for track in ("f0", "db", "tension", "breath")
            },
            **{
                name: [item for item in prepared[name] if item["line"] == line]
                for name in ("segs", "breaths")
            },
        },
        "voice": prepared["_voice"][line],
        "settings": engine.CFG | read_json(build / files["voice_settings"])[str(line)],
        "shapes": read_json(build / files["shapes"]),
        "legato": LEGATO,
    }
    freeze(inputs, fixture)


def freeze(inputs: dict, fixture: Path) -> None:
    """Write explicit synthesis inputs and their Python waveform reference."""
    clock, samples, _ = synthesise(inputs)
    if not np.isfinite(samples).all() or not np.any(samples):
        raise ValueError("Capture requires a finite, non-silent reference")
    fixture.mkdir(parents=True)
    input_path = fixture / "inputs.json"
    write_json(input_path, inputs)
    waveform = fixture / "mono.f64le"
    samples.tofile(waveform)
    write_json(
        fixture / "voice.json",
        clock
        | {
            "inputs_sha256": digest(input_path),
            "waveform_sha256": digest(waveform),
        },
    )


def replay(fixture: Path, output: Path, runs: int) -> None:
    """Render repeated Python passes from the frozen input only."""
    input_path = fixture / "inputs.json"
    if digest(input_path) != read_json(fixture / "voice.json")["inputs_sha256"]:
        raise ValueError("Fixture input checksum mismatch")
    inputs = read_json(input_path)
    output.mkdir(parents=True)
    times = []
    for _ in range(runs):
        clock, samples, elapsed = synthesise(inputs)
        times.append(elapsed)
        waveform = output / "mono.f64le"
        if waveform.exists() and (
            clock != read_json(output / "voice.json")
            or samples.tobytes() != waveform.read_bytes()
        ):
            raise ValueError("Python replay differs between passes")
        samples.tofile(waveform)
        write_json(output / "voice.json", clock)
    write_json(
        output / "timings.json",
        {
            "processor_wall_seconds": times,
            "process_peak_rss_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
        },
    )


def check(fixture: Path, output: Path) -> bool:
    """Check the candidate sample clock, peak error and local RMS errors."""
    manifest = read_json(fixture / "voice.json")
    expected_clock = {
        key: manifest[key]
        for key in ("sample_rate_hz", "channel_count", "first_sample", "frames")
    }
    reference = fixture / "mono.f64le"
    if digest(reference) != manifest["waveform_sha256"]:
        raise ValueError("Fixture waveform checksum mismatch")
    expected = np.fromfile(reference, dtype=PCM)
    if (
        expected.size != expected_clock["frames"]
        or not np.isfinite(expected).all()
        or not np.any(expected)
    ):
        raise ValueError("Invalid reference samples")

    clock = read_json(output / "voice.json")
    if any(clock.get(key) != value for key, value in expected_clock.items()):
        print("FAIL sample clock or channel count differs from the reference")
        return False
    waveform = output / "mono.f64le"
    if waveform.stat().st_size != expected.size * PCM.itemsize:
        print("FAIL waveform byte count differs from the reference")
        return False
    actual = np.fromfile(waveform, dtype=PCM)
    if not np.isfinite(actual).all():
        print("FAIL non-finite samples")
        return False

    reference_peak = float(np.max(np.abs(expected)))
    peak_limit = PEAK_RATIO * reference_peak
    window = expected_clock["sample_rate_hz"] // 10
    with np.errstate(over="ignore"):
        residual = actual - expected
        peak = float(np.max(np.abs(residual)))
        worst = 0.0
        for start in range(0, expected.size, window):
            end = start + window
            signal_rms = math.sqrt(np.mean(expected[start:end] ** 2))
            error_rms = math.sqrt(np.mean(residual[start:end] ** 2))
            limit = max(RMS_FLOOR_RATIO * reference_peak, RMS_RATIO * signal_rms)
            worst = max(worst, error_rms / limit)
    passed = peak <= peak_limit and worst <= 1.0
    verdict = "PASS" if passed else "FAIL"
    print(
        f"{verdict} peak={peak:.3e} (limit {peak_limit:.3e}) worst_window={worst:.3e}×limit"
    )
    return passed


def main() -> int:
    """Run one phase of the vocal reference experiment."""
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    capture_args = commands.add_parser("capture")
    capture_args.add_argument("build", type=Path)
    capture_args.add_argument("fixture", type=Path)
    for name in ("replay", "check"):
        command = commands.add_parser(name)
        command.add_argument("fixture", type=Path)
        command.add_argument("output", type=Path)
        if name == "replay":
            command.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    try:
        if args.command == "capture":
            capture(args.build, args.fixture)
        elif args.command == "replay":
            if args.runs < 1:
                parser.error("--runs must be positive")
            replay(args.fixture, args.output, args.runs)
        else:
            return 0 if check(args.fixture, args.output) else 1
    except (OSError, ValueError, KeyError) as error:
        parser.exit(1, f"{error}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
