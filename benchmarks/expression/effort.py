"""Compare spectral centroids in published VocalSet tables without using audio."""

import csv
import hashlib
import re
import sys
from collections import defaultdict
from collections.abc import Iterator
from pathlib import Path

import numpy as np

TABLES = {
    "data_manifest.csv": "d854826abfad6174c52c4c7cb391dc156a97b23756d709d675409e681a964f83",
    "spectral_features.csv": "2eb6f51854ddcd6b04b24bd48a34d04d482ca83314d48443389a9ca9f703c2d6",
}
Rows = dict[str, dict[str, float]]


def read_tables(root: Path) -> Rows:
    """Require the exact release and a one-to-one filename join."""
    data: Rows = {}
    for name, digest in TABLES.items():
        raw = (root / name).read_bytes()
        if hashlib.sha256(raw).hexdigest() != digest:
            raise ValueError(name)
        seen = set()
        for row in csv.DictReader(raw.decode().splitlines()):
            key = row["file_name"]
            if key in seen:
                raise ValueError(key)
            seen.add(key)
            data.setdefault(key, {}).update(
                {
                    k: float(row[k])
                    for k in (
                        "n_sound",
                        "total_duration_s",
                        "duration_s",
                        "f0_median_hz",
                        "centroid_hz",
                    )
                    if k in row
                }
            )
        if len(seen) != 2688 or seen != data.keys():
            raise ValueError("inconsistent inventory")
    return data


def contrasts(data: Rows) -> Iterator[tuple[str, str, bool, float]]:
    """Compare matched dynamic labels, retaining a flag for comparable performances."""
    for name, loud in data.items():
        match = re.fullmatch(
            r"([mf][0-9]+)_(?:scales|arpeggios|arepggios)_[cf]_(fast|slow)_forte_[aeiou]",
            name,
        )
        soft = data.get(name.replace("_forte_", "_piano_"))
        if match and soft:
            pitch = loud["f0_median_hz"] / soft["f0_median_hz"]
            duration = loud["total_duration_s"] / soft["total_duration_s"]
            keep = (
                loud["n_sound"] == soft["n_sound"] > 0
                and 2 ** (-1 / 12) <= pitch <= 2 ** (1 / 12)
                and 1 / 1.1 <= duration <= 1.1
                and all(
                    abs(t["duration_s"] - t["total_duration_s"]) <= 0.1
                    for t in (loud, soft)
                )
            )
            yield match[1], match[2], keep, loud["centroid_hz"] - soft["centroid_hz"]


def report(root: Path) -> None:
    """Summarise singer medians and resample singers with equal weight."""
    data = read_tables(root)
    row = {
        key.split("_")[0]
        for key in data
        if key.endswith("_row_straight")
        and key.replace("_straight", "_vibrato") in data
    }
    print("Row straight/vibrato singers", len(row))
    print(
        "Duration discrepancies",
        sum(abs(t["duration_s"] - t["total_duration_s"]) > 0.1 for t in data.values()),
    )
    pairs = list(contrasts(data))
    for group in ("all", "screened", "fast", "slow"):
        by_singer = defaultdict(list)
        for singer, tempo, keep, delta in pairs:
            if group == "all" or (keep and group in ("screened", tempo)):
                by_singer[singer].append(delta)
        shifts = np.array([np.median(v) for v in by_singer.values()])
        samples = np.random.default_rng(32).choice(shifts, (10000, len(shifts)))
        print(
            group,
            sum(map(len, by_singer.values())),
            len(shifts),
            sum(shifts > 0),
            np.median(shifts),
            np.percentile(np.median(samples, axis=1), [2.5, 97.5]),
        )


if __name__ == "__main__":
    report(Path(sys.argv[1]))
