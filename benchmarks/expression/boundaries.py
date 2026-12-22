"""Audit English word boundaries and repeated line timing in JamendoLyrics."""

import csv
import hashlib
import subprocess
import sys
from collections import Counter, defaultdict
from itertools import pairwise
from pathlib import Path

import imageio_ffmpeg
import numpy as np


def lines(root: Path, stem: str) -> list[tuple[tuple[str, ...], np.ndarray]]:
    """Read only complete lines and require a timestamp for each word."""
    words = (root / "lyrics" / f"{stem}.words.txt").read_text().lower().splitlines()
    result = []
    line = []
    times = []
    with (root / "annotations" / "words" / f"{stem}.csv").open() as f:
        for word, row in zip(words, csv.DictReader(f), strict=True):
            start, end, last = map(
                float, (row["word_start"], row["word_end"], row["line_end"])
            )
            if not 0 <= start < end or (times and start < times[-1][0]):
                raise ValueError(f"invalid timing in {stem}")
            line.append(word.strip())
            times.append((start, end))
            if np.isfinite(last):
                if abs(last - end) > 0.001:
                    raise ValueError("inconsistent line end")
                result.append((tuple(line), np.asarray(times)))
                line, times = [], []
    if line:
        raise ValueError("unterminated line")
    return result


def envelope(path: Path) -> np.ndarray:
    """Return the 10 ms RMS envelope of the entire mixed track."""
    audio = subprocess.check_output(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-v",
            "error",
            "-i",
            str(path),
            "-ar",
            "8000",
            "-ac",
            "1",
            "-f",
            "f32le",
            "-",
        ]
    )
    samples = np.frombuffer(audio, dtype="<f4")
    frames = samples[: len(samples) // 80 * 80].reshape(-1, 80)
    return np.sqrt(np.mean(frames**2, axis=1))


def similarity(env: np.ndarray, a: np.ndarray, b: np.ndarray) -> float:
    """Compare line energy envelopes allowing up to 100 ms annotation jitter."""
    starts = np.rint([a[0, 0] * 100, b[0, 0] * 100]).astype(int)
    n = int(100 * min(x[-1, 1] - x[0, 0] for x in (a, b))) - 20
    if n < 20:
        raise ValueError("short line")
    i, j = starts
    return max(
        np.corrcoef(env[i + 10 : i + 10 + n], env[j + k : j + k + n])[0, 1]
        for k in range(21)
    )


def audit(root: Path) -> None:
    """Count usable repetitions, shared boundaries and spelling candidates."""
    digest = hashlib.sha256((root / "JamendoLyrics.csv").read_bytes())
    count = Counter()
    errors = []
    with (root / "JamendoLyrics.csv").open() as f:
        for row in csv.DictReader(f):
            if row["Language"] != "English":
                continue
            count["English"] += 1
            if row["LicenseType"] not in {"BY", "BY-SA", "BY-NC", "BY-NC-SA"}:
                continue
            stem = Path(row["Filepath"]).stem
            for file in (
                root / "annotations" / "words" / f"{stem}.csv",
                root / "lyrics" / f"{stem}.words.txt",
                root / "mp3" / row["Filepath"],
            ):
                digest.update(hashlib.sha256(file.read_bytes()).digest())
            audio = envelope(root / "mp3" / row["Filepath"])
            phrases = defaultdict(list)
            local = Counter()
            for words, time in lines(root, stem):
                if time[-1, 1] > len(audio) / 100 + 0.05:
                    raise ValueError("annotation beyond recording")
                local["words"] += len(words)
                local["lines"] += 1
                gaps = time[1:, 0] - time[:-1, 1]
                local["shared"] += int(np.sum(abs(gaps) <= 0.001))
                local["overlap"] += int(np.sum(gaps < -0.001))
                for x, y in pairwise(words):
                    if x.endswith("nd"):
                        local["nd"] += 1
                        if y.startswith("f"):
                            local["nd_f"] += 1
                        if y[0] in "aeiou":
                            local["nd_vowel"] += 1
                if len(words) >= 3:
                    phrases[words].append(time)
            for instances in phrases.values():
                if len(instances) < 2:
                    continue
                local["repeat"] += 1
                a, b = instances[:2]
                da, db = (t[-1, 1] - t[0, 0] for t in (a, b))
                if abs(db / da - 1) > 0.1:
                    continue
                local["matched"] += 1
                if similarity(audio, a, b) >= 0.95:
                    local["similar"] += 1
                    continue
                errors.extend(
                    abs((a[1:, 0] - a[0, 0]) / da - (b[1:, 0] - b[0, 0]) / db)
                )
            print(row["Artist"], dict(local))
            count.update(local)
    if (
        digest.hexdigest()
        != "96ad8e93442827bcb77ed8d33c01470ecf89a2e8d9713123ce147a3c5f1b5664"
    ):
        raise ValueError("unexpected JamendoLyrics inventory")
    print(dict(count))
    if errors:
        print(
            "onsets, absolute offsets as % of line p50/p90",
            len(errors),
            np.percentile(errors, [50, 90]) * 100,
        )


if __name__ == "__main__":
    audit(Path(sys.argv[1]))
