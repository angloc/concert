"""Measure paired RAVDESS song takes without saving audio or individual results."""

import hashlib
from collections.abc import Iterator
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

ACTORS = tuple(i for i in range(1, 25) if i != 18)
FEATURES = [
    "span_ms",
    "rise_ms",
    "decay_ms",
    "rms_db",
    "spread_db",
    "band1_db",
    "band2_db",
    "band4_db",
    "pitch_cents",
    "iqr_cents",
    "periodicity",
]
GROUPS = np.repeat(np.arange(4), [3, 2, 3, 3])


def timbre(x: np.ndarray, minimum: int = 10) -> list[float]:
    """Pool 60 ms frames within the span, using a periodicity gate for pitch only."""
    frames = np.lib.stride_tricks.sliding_window_view(x, 720)[::240]
    frames = frames - frames.mean(axis=1, keepdims=True)
    corr = np.fft.irfft(abs(np.fft.rfft(frames, 1440)) ** 2)[:, :173]
    corr /= np.maximum(corr[:, :1], 1e-16)
    peaks = (corr[:, 20:172] > corr[:, 19:171]) & (corr[:, 20:172] >= corr[:, 21:173])
    lag = np.argmax(peaks * corr[:, 20:172], axis=1) + 20
    strength = corr[np.arange(len(lag)), lag]
    good = strength >= 0.55
    if good.sum() < minimum:
        return [np.nan] * 3
    cents = 1200 * np.log2(12000 / lag[good] / 440)
    return [
        np.median(cents),
        np.ptp(np.percentile(cents, [25, 75])),
        np.median(strength),
    ]


def balance(frames: np.ndarray, level: np.ndarray) -> list[float]:
    """Pool frame levels and spectral power ratios."""
    volume = [
        10 * np.log10(np.mean(frames**2)),
        np.ptp(np.percentile(level, [10, 90])),
    ]
    power = (abs(np.fft.rfft(frames * np.hanning(480))) ** 2).sum(axis=0)
    bands = [
        10 * np.log10(power[k : 2 * k].sum() / power[1:10].sum()) for k in (10, 20, 40)
    ]
    return volume + bands


def measure(samples: np.ndarray, threshold: int) -> list[float]:
    """Summarise a phrase, excluding exterior silence using a relative threshold."""
    x = samples.astype(float) / 32768
    frames = x[: len(x) // 480 * 480].reshape(-1, 480)
    level = 10 * np.log10(np.maximum((frames**2).mean(axis=1), 1e-16))
    active = np.flatnonzero(level >= level.max() - threshold)
    loud = np.flatnonzero(level >= level.max() - 6)
    times = [active[-1] - active[0] + 1, loud[0] - active[0], active[-1] - loud[-1]]
    trimmed = frames[active[0] : active[-1] + 1].ravel()
    return [
        *(np.array(times) * 10),
        *balance(frames[active], level[active]),
        *timbre(resample_poly(trimmed, 1, 4)),
    ]


DIGEST = "44a88d82a06ab00ab0b21382f75d54fc2be9c8fab48e5e4fde7d3ac271f236e5"


def recordings(root: Path) -> Iterator[tuple[tuple[int, ...], np.ndarray]]:
    """Read the fixed non-neutral inventory and verify its digest on exhaustion."""
    seen = set()
    digest = hashlib.sha256()
    for a, t, e, r, i in np.ndindex((len(ACTORS), 2, 5, 2, 2)):
        actor = ACTORS[a]
        path = (
            root
            / f"Actor_{actor:02}"
            / f"03-02-{e + 2:02}-{i + 1:02}-{t + 1:02}-{r + 1:02}-{actor:02}.wav"
        )
        fingerprint = hashlib.sha256(path.read_bytes()).digest()
        if fingerprint in seen:
            raise ValueError(f"duplicate {path.name}")
        seen.add(fingerprint)
        digest.update(fingerprint)
        rate, samples = wavfile.read(path)
        if (
            rate != 48000
            or samples.dtype != np.int16
            or samples.ndim != 1
            or not samples.any()
            or samples.min() == -32768
            or samples.max() == 32767
        ):
            raise ValueError(f"unsupported, silent or clipped {path.name}")
        yield (a, t, e, r, i), samples
    if digest.hexdigest() != DIGEST:
        raise ValueError("unexpected recording inventory")


def contrasts(root: Path) -> tuple[np.ndarray, str]:
    """Return threshold, actor, text, emotion, repeat and feature axes, plus the verified digest."""
    takes = np.empty((2, len(ACTORS), 2, 5, 2, 2, len(FEATURES)))
    for (a, t, e, r, i), samples in recordings(root):
        for j, threshold in enumerate((35, 25)):
            takes[j, a, t, e, r, i] = measure(samples, threshold)
    if not np.isfinite(takes).all():
        raise ValueError("non-finite measurements")
    return takes[..., 1, :] - takes[..., 0, :], DIGEST
