"""Compare the I30 chapel room processor fixtures."""

import math
from pathlib import Path

import numpy as np
from fixture_io import PCM, digest, read_json

INPUTS = {"early": ("x",), "fdn": ("xL", "xR")}
PEAK_ERROR = 1e-6
RMS_FLOOR = 1e-8
RMS_RATIO = 1e-4


def check(fixture: Path, output: Path) -> bool:
    """Apply the parity gate to every channel of every room call."""
    manifest = read_json(fixture / "room.json")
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
