"""Compare full contrast bases by prediction of a second sung take."""

import sys
from collections.abc import Iterator
from pathlib import Path

import numpy as np
from measure import FEATURES, GROUPS, contrasts


def fit(data: np.ndarray, groups: np.ndarray) -> tuple[np.ndarray, ...]:
    """Fit a scaled basis entirely within a training partition."""
    rows = data.reshape(-1, 2, len(groups))
    x = rows.mean(axis=1)
    mean = x.mean(axis=0)
    noise = np.sqrt(np.mean(((rows[:, 0] - rows[:, 1]) / 2) ** 2, axis=0))
    scale = np.maximum(x.std(axis=0, ddof=1), noise) * np.sqrt(
        np.bincount(groups)[groups]
    )
    _, s, v = np.linalg.svd((x - mean) / scale, full_matrices=False)
    # Fix the arbitrary sign of each axis at its largest absolute loading.
    v *= np.sign(v[np.arange(len(v)), np.argmax(abs(v), axis=1)])[:, None]
    return mean, noise, scale, s, v


def folds(
    n: int,
) -> Iterator[tuple[tuple[np.ndarray, int, slice], tuple[int, int, slice]]]:
    """Hold out a singer and exclude both the test text and mode from training."""
    for a, t, m in np.ndindex(n, 2, 2):
        major, minor = slice(0, 2), slice(2, 5)
        test, train = (major, minor) if m == 0 else (minor, major)
        yield (np.arange(n) != a, 1 - t, train), (a, t, test)


def prediction(data: np.ndarray, groups: np.ndarray) -> np.ndarray:
    """Sum symmetric repeat prediction loss by held-out actor for every rank."""
    d = len(groups)
    loss = np.zeros((len(data), d + 3))
    for train, test in folds(len(data)):
        mean, _, scale, _, v = fit(data[train], groups)
        z = (data[test] - mean) / scale
        projected = z @ v.T
        # At rank k keep k observed coordinates and set the rest to the training mean.
        base = (projected**2).sum()
        delta = ((projected - projected[:, ::-1]) ** 2 - projected**2).sum(axis=(0, 1))
        row = loss[test[0]]
        row[: d + 1] += np.r_[base, base + np.cumsum(delta)]
        for j, rotation in enumerate(
            (np.eye(2), np.array([[1, 1], [-1, 1]]) / np.sqrt(2))
        ):
            coords = projected[:, :, :2] @ rotation
            chosen = np.argmax(abs(coords), axis=-1, keepdims=True)
            contribution = coords**2 - 2 * coords * coords[:, ::-1]
            row[d + 1 + j] += (
                base + np.take_along_axis(contribution, chosen, axis=-1).sum()
            )
    return loss


def overlap(v: np.ndarray, other: np.ndarray) -> np.ndarray:
    """Mean squared cosine of principal angles for every nested subspace."""
    common = ((v @ other.T) ** 2).cumsum(axis=0).cumsum(axis=1)
    return common.diagonal() / np.arange(1, len(v) + 1)


def report(data: np.ndarray, groups: np.ndarray, labels: list[str]) -> None:
    """Print aggregate diagnostics only. Bootstrap unit is the singer."""
    rng = np.random.default_rng(3216)
    n = len(data)
    mean, noise, scale, s, v = fit(data, groups)
    raw = np.linalg.svd(
        data.mean(axis=-2).reshape(-1, len(groups)) / scale, compute_uv=False
    )
    print("centred %", np.round(100 * s**2 / (s @ s), 2))
    print("uncentred %", np.round(100 * raw**2 / (raw @ raw), 2))
    print("singular values", np.round(s, 3))
    print("feature, mean, half-difference RMS, scale, first two +1 SD movements")
    movements = (v[:2] * scale).T * s[:2] / np.sqrt(data.size // (2 * len(groups)) - 1)
    actors = data.mean(axis=(1, 2, 3))
    draws = rng.integers(n, size=(2000, n))
    for name, row in zip(
        labels, np.column_stack((mean, noise, scale, movements)), strict=True
    ):
        print(name, *row.round(3))
    print(
        "actor bootstrap mean interval",
        np.percentile(actors[draws].mean(axis=1), [2.5, 97.5], axis=0).round(3),
    )
    agreement = np.prod(data / scale, axis=3).sum(axis=(1, 2, 3))
    signs = rng.choice([-1, 1], size=(2000, n))
    print(
        "positive repeat agreement, sign null p",
        (1 + np.sum(signs @ agreement >= agreement.sum())) / 2001,
    )
    stable = np.mean(
        [overlap(v, fit(np.delete(data, i, axis=0), groups)[-1]) for i in range(n)],
        axis=0,
    )
    loss = prediction(data, groups)
    sums = loss.sum(axis=0)
    sampled = loss[draws].sum(axis=1)
    limits = np.percentile(100 * (1 - sampled / sampled[:, :1]), [2.5, 97.5], axis=0)
    gaps = 100 * (sampled[:, 2:4] - sampled[:, 1:2]) / sampled[:, :1]
    print(
        "exploratory rank 1 minus 2 and 3, interval in points",
        np.percentile(gaps, [2.5, 97.5], axis=0).round(2),
    )
    print("rank, improvement %, interval, overlap")
    for i, x in enumerate(100 * (1 - sums / sums[0])):
        print(
            i if i <= len(v) else ("single", "rotated")[i - len(v) - 1],
            round(x, 2),
            *limits[:, i].round(2),
            round(stable[i - 1], 3) if 0 < i <= len(v) else "-",
        )


def main(root: Path) -> None:
    """Analyse the four registered variants on the pinned recording inventory."""
    data, digest = contrasts(root)
    print("input", digest)
    if digest != "44a88d82a06ab00ab0b21382f75d54fc2be9c8fab48e5e4fde7d3ac271f236e5":
        raise ValueError("unexpected recording inventory")
    for title, threshold, groups in [
        ("primary", 0, GROUPS),
        ("equal features", 0, np.arange(len(GROUPS))),
        ("without level", 0, GROUPS),
        ("25 dB", 1, GROUPS),
    ]:
        print(title)
        keep = GROUPS != 1 if title == "without level" else np.ones(len(GROUPS), bool)
        report(data[threshold][..., keep], groups[keep], list(np.array(FEATURES)[keep]))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
