"""Estimate repeatability at word scale without assuming phone alignments."""

import sys
from pathlib import Path

import numpy as np
from measure import ACTORS, GROUPS, balance, measure, recordings, timbre
from scipy.signal import resample_poly
from study import fit, folds, overlap, repeat_loss


def endpoints(samples: np.ndarray) -> tuple[np.ndarray, int]:
    """Measure the two score-end windows with three alternative placements."""
    x = samples.astype(float) / 32768
    frames = x[: len(x) // 480 * 480].reshape(-1, 480)
    energy = (frames**2).mean(axis=1)
    level = 10 * np.log10(energy.clip(min=1e-16))
    active = np.flatnonzero(
        np.convolve((level >= level.max() - 25).astype(int), np.ones(7), mode="same")
        >= 5
    )
    first, last = active[0], active[-1] + 1
    values = np.full((3, 2, len(GROUPS)), np.nan)
    for shift, offset in enumerate((0, -4, 4)):
        for word, (start, end) in enumerate(((first, first + 26), (last - 45, last))):
            if start + offset < 0 or end + offset > len(frames):
                continue
            sl = slice(start + offset, end + offset)
            e = energy[sl]
            if not e.sum():
                continue
            cdf = np.cumsum(e) / e.sum()
            lo, hi = np.searchsorted(cdf, [0.1, 0.9])
            timing = [
                10 * lo,
                10 * (hi - lo),
                10 * np.average(np.arange(len(e)), weights=e),
            ]
            values[shift, word] = (
                timing
                + balance(frames[sl], level[sl])
                + timbre(resample_poly(frames[sl].ravel(), 1, 4), 3)
            )
    return values, 10 * (last - first)


def evaluate(
    label: str,
    data: np.ndarray,
    valid: np.ndarray,
    groups: np.ndarray,
    source: np.ndarray | None = None,
) -> None:
    """Train on other singers, text and mode, optionally transferring a different basis."""
    counts = valid.sum(axis=(1, 2))
    print(label, valid.sum(), np.count_nonzero(counts), counts.min(), counts.max())
    if valid.sum() < 100 or np.count_nonzero(counts) < 15:
        print("insufficient matched coverage")
        return
    loss = np.zeros((len(data), len(groups) + 3))
    for train, test in folds(len(data)):
        observed = data[test][valid[test]]
        if not len(observed):
            continue
        training = data if source is None else source
        phrase = training.shape[-1] != len(groups)
        mean, _, scale, _, v = fit(
            training[train] if phrase else training[train][valid[train]],
            GROUPS if phrase else groups,
        )
        if phrase:
            mean, scale = mean[3:], scale[3:]
            v = np.linalg.qr(v[: len(groups), 3:].T)[0].T
        loss[test[0]] += repeat_loss((observed - mean) / scale, v)
    rng = np.random.default_rng(3216)
    sampled = loss[rng.integers(len(data), size=(2000, len(data)))].sum(axis=1)
    gains = 100 * (1 - sampled / sampled[:, :1])
    total = loss.sum(axis=0)
    print("gain", np.round(100 * (1 - total / total[0]), 2))
    print("interval", np.round(np.percentile(gains, [2.5, 97.5], axis=0), 2))
    print(
        "one minus two",
        np.round(np.percentile(gains[:, 1] - gains[:, 2], [2.5, 97.5]), 2),
    )
    if source is None:
        centre, noise, scale, s, v = fit(data[valid], groups)
        stability = [
            overlap(
                v,
                fit(data[valid & (np.arange(len(data))[:, None, None] != a)], groups)[
                    -1
                ],
            )
            for a in range(len(data))
        ]
        print("overlap", np.round(np.mean(stability, axis=0), 3))
        print("spectrum", np.round(100 * s**2 / (s @ s), 2))
        if label.startswith("base"):
            print("mean, noise, scale, PC1 and PC2")
            print(
                np.round(
                    np.column_stack(
                        [
                            centre,
                            noise,
                            scale,
                            (v[:2] * scale).T * s[:2] / np.sqrt(valid.sum() - 1),
                        ]
                    ),
                    3,
                )
            )


def run(root: Path) -> None:
    """Report matched coverage, local fits, alignment sensitivity and transfer."""
    shape = (len(ACTORS), 2, 5, 2, 2)
    windows = np.empty((*shape, 3, 2, len(GROUPS)))
    phrase = np.empty((*shape, len(GROUPS)))
    spans = []
    for key, samples in recordings(root):
        windows[key], duration = endpoints(samples)
        spans.append(duration)
        phrase[key] = measure(samples, 35)
    print(
        "span ms p10/50/90",
        np.percentile(spans, [10, 50, 90]),
        "over 300 ms from score",
        np.sum(abs(np.array(spans) - 2400) > 300),
    )
    valid = np.isfinite(windows).all(axis=(3, 4, 5, 6, 7))
    x = windows[:, :, :, :, 1] - windows[:, :, :, :, 0]
    pitch = abs(x[..., 0, :, 8])
    print(
        "pitch >100 cents",
        np.sum(pitch[valid] > 100, axis=(0, 1)),
        "of",
        2 * valid.sum(),
    )
    ok = (pitch <= 100).all(axis=(3, 4))
    for shift, label in enumerate(("base", "early", "late")):
        first, last = x[..., shift, 0, :], x[..., shift, 1, :]
        for name, z in [("first", first), ("last", last), ("difference", last - first)]:
            evaluate(label + " " + name, z, valid, GROUPS)
            if shift == 0:
                evaluate("pitch " + name, z, valid & ok, GROUPS)
                evaluate("equal " + name, z, valid, np.arange(len(GROUPS)))
                evaluate(
                    "no level " + name, z[..., GROUPS != 1], valid, GROUPS[GROUPS != 1]
                )
                if name != "difference":
                    evaluate(
                        "other position to " + name,
                        z,
                        valid,
                        GROUPS,
                        last if name == "first" else first,
                    )
                    evaluate(
                        "phrase to " + name,
                        z[..., 3:],
                        valid,
                        GROUPS[3:],
                        phrase[:, :, :, :, 1] - phrase[:, :, :, :, 0],
                    )


if __name__ == "__main__":
    run(Path(sys.argv[1]))
