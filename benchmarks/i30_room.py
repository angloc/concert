"""Capture, replay and compare the I30 chapel room processor fixtures."""

import argparse
import inspect
import json
import math
import resource
import wave
from hashlib import file_digest
from multiprocessing.pool import ThreadPool
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter
from unittest.mock import patch

import numpy as np

INPUTS = {"early": ("x",), "fdn": ("xL", "xR")}
PCM = np.dtype("<f8")
PEAK_ERROR = 1e-6
RMS_FLOOR = 1e-8
RMS_RATIO = 1e-4


def digest(path: Path) -> str:
    """Fingerprint one fixture file."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def write_json(path: Path, value: object) -> None:
    """Write readable fixture metadata."""
    path.write_text(json.dumps(value, indent=2) + "\n")


def capture(build: Path, fixture: Path, ghost_on: float | None) -> None:
    """Capture the existing mixer calls and its exact floating-point returns."""
    from concert.mix import mix, room
    from concert.performance import remix

    fixture.mkdir(parents=True)
    expected = fixture / "expected"
    expected.mkdir()
    calls = []

    def record(name, processor):
        signature = inspect.signature(processor)

        def run(*args, **kwargs):
            call = signature.bind(*args, **kwargs)
            call.apply_defaults()
            settings = dict(call.arguments)
            stem = f"{len(calls):02d}-{name}"
            inputs = {}
            for key in INPUTS[name]:
                path = fixture / f"{stem}-{key}.f64le"
                np.asarray(settings.pop(key), dtype=PCM).tofile(path)
                inputs[key] = {"file": path.name, "sha256": digest(path)}
            channels = processor(*args, **kwargs)
            output = expected / f"{stem}.f64le"
            np.asarray(channels, dtype=PCM).tofile(output)
            calls.append(
                {
                    "processor": name,
                    "inputs": inputs,
                    "settings": settings,
                    "output": output.name,
                    "frames": len(channels[0]),
                    "sha256": digest(output),
                }
            )
            return channels

        return run

    voice = build / "voice.wav"
    with (
        patch.object(room, "early", record("early", room.early)),
        patch.object(room, "fdn", record("fdn", room.fdn)),
        patch.object(mix.mp, "Pool", lambda workers: ThreadPool(1)),
        TemporaryDirectory(dir=fixture) as scratch,
    ):
        scratch = Path(scratch)
        out = scratch / "mix.wav"
        if (build / remix.MANIFEST).is_file():
            original = remix.load(build)
            remix.verify_stems(build, original)
            sources = original["files"]
            for name in (*sources, "production-timeline.json", "score.json"):
                (scratch / name).symlink_to((build / name).resolve())
            mix.mix_production(voice, out, scratch, saved_stage=original["stage"])
        else:
            with wave.open(str(voice), "rb") as track:
                duration = math.nextafter(
                    track.getnframes() / track.getframerate(), math.inf
                )
            mix.run(
                str(voice),
                str(out),
                build=build,
                duration=duration,
                stage={"voice": mix.STAGE["voice"]},
                ghost_on=ghost_on,
            )
            sources = {voice.name: digest(voice)}
    if not calls:
        raise ValueError("The fixture did not exercise the room processor")
    write_json(
        fixture / "room.json",
        {"sample_rate_hz": mix.SR, "source_wav_sha256": sources, "calls": calls},
    )


def replay(fixture: Path, output: Path, runs: int) -> None:
    """Replay the captured calls in Python and measure processor time."""
    from concert.mix import room

    processors = {"early": room.early, "fdn": room.fdn}

    calls = json.loads((fixture / "room.json").read_text())["calls"]
    prepared = []
    for call in calls:
        args = {}
        for key, item in call["inputs"].items():
            path = fixture / item["file"]
            if digest(path) != item["sha256"]:
                raise ValueError(f"Fixture input checksum mismatch in {path}")
            args[key] = np.fromfile(path, dtype=PCM).tolist()
        prepared.append((call, args))
    output.mkdir(parents=True)
    durations = []
    for _ in range(runs):
        elapsed = 0.0
        for call, args in prepared:
            start = perf_counter()
            channels = processors[call["processor"]](**args, **call["settings"])
            elapsed += perf_counter() - start
            np.asarray(channels, dtype=PCM).tofile(output / call["output"])
            del channels
        durations.append(elapsed)
    write_json(
        output / "timings.json",
        {
            "processor_wall_seconds": durations,
            "process_peak_rss_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
        },
    )


def check(fixture: Path, output: Path) -> bool:
    """Apply the parity gate to every channel of every room call."""
    manifest = json.loads((fixture / "room.json").read_text())
    window = manifest["sample_rate_hz"] // 10
    passed = True
    for call in manifest["calls"]:
        name = call["output"]
        reference = fixture / "expected" / name
        if digest(reference) != call["sha256"]:
            raise ValueError(f"Fixture output checksum mismatch in {reference}")
        frames = call["frames"]
        expected = np.fromfile(reference, dtype=PCM).reshape(2, frames)
        candidate_path = output / name
        if (
            not candidate_path.is_file()
            or candidate_path.stat().st_size != 2 * frames * PCM.itemsize
        ):
            print(f"{name} FAIL missing output or wrong frame count")
            passed = False
            continue
        actual = np.fromfile(candidate_path, dtype=PCM).reshape(2, frames)
        if not np.isfinite(actual).all():
            print(f"{name} FAIL non-finite samples")
            passed = False
            continue
        for side, ref, sample in zip(("L", "R"), expected, actual, strict=True):
            residual = sample - ref
            peak = np.max(np.abs(residual))
            worst_window = 0.0
            for start in range(0, frames, window):
                end = start + window
                signal_rms = math.sqrt(np.mean(ref[start:end] ** 2))
                error_rms = math.sqrt(np.mean(residual[start:end] ** 2))
                limit = max(RMS_FLOOR, RMS_RATIO * signal_rms)
                worst_window = max(worst_window, error_rms / limit)
            ok = peak <= PEAK_ERROR and worst_window <= 1.0
            passed &= ok
            verdict = "PASS" if ok else "FAIL"
            print(
                f"{name} {side} {verdict} peak={peak:.3e} worst_window={worst_window:.3e}×limit"
            )
    return passed


def main() -> int:
    """Run one phase of the Python reference experiment on Linux."""
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    capture_args = commands.add_parser("capture")
    capture_args.add_argument("build", type=Path)
    capture_args.add_argument("fixture", type=Path)
    capture_args.add_argument("--ghost-on", type=float)
    replay_args = commands.add_parser("replay")
    replay_args.add_argument("fixture", type=Path)
    replay_args.add_argument("output", type=Path)
    replay_args.add_argument("--runs", type=int, default=3)
    check_args = commands.add_parser("check")
    check_args.add_argument("fixture", type=Path)
    check_args.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.command == "capture":
        capture(args.build, args.fixture, args.ghost_on)
    elif args.command == "replay":
        if args.runs < 1:
            parser.error("--runs must be positive")
        replay(args.fixture, args.output, args.runs)
    else:
        return 0 if check(args.fixture, args.output) else 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
