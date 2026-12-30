"""Compare the dry vocal synthesis boundary on Linux."""

import math
from pathlib import Path

import numpy as np
from fixture_io import PCM, digest, read_json

PEAK_RATIO = 1e-6
RMS_FLOOR_RATIO = 1e-8
RMS_RATIO = 1e-4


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
