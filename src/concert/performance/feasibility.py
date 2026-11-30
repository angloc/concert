"""Measure timing pressure and vowel target attainment before synthesis."""

import argparse
import json
import math
from collections import defaultdict
from pathlib import Path

from concert.performance.perform import OFF, OFF_CLUSTER, ON, ON_CLUSTER
from concert.voice import gest
from concert.voice.fit import SC

OPEN_DIAMETER_CM = 1.0
MIN_OPEN_MS = 50
CONSONANT_FLOOR = 0.70
MAX_TARGET_ERROR = 0.35
CONSTRICTIONS = ("cTT", "cTD", "cLI", "cLD")


def _target_error(samples: dict, indices: list[int], target: dict) -> float | None:
    error = min(
        (
            math.sqrt(
                sum(((samples[k][i] - target[k]) / SC[k]) ** 2 for k in gest.BODY)
                / len(gest.BODY)
            )
            for i in indices
        ),
        default=None,
    )
    return None if error is None else round(error, 4)


def _vowel(trajectory: gest.Score, segments: list[dict], i: int) -> tuple[int, dict]:
    nucleus = segments[i]
    start, end = nucleus["t0"], nucleus["t1"]
    following = segments[i + 1] if i + 1 < len(segments) else None
    target, glide = gest.vowel_targets(trajectory.sh, nucleus, following, None)
    times = [start + (j + 0.5) / 1000 for j in range(round((end - start) * 1000))]
    samples = {k: trajectory.T[k].sample(times) for k in (*gest.BODY, *CONSTRICTIONS)}
    open_at = [
        j
        for j in range(len(times))
        if min(samples[k][j] for k in CONSTRICTIONS) >= OPEN_DIAMETER_CM
    ]
    if glide is None:
        return len(open_at), {"nucleus": _target_error(samples, open_at, target)}
    middle = (start + end) / 2
    first = [j for j in open_at if times[j] < middle]
    second = [j for j in open_at if times[j] >= middle]
    return len(open_at), {
        "nucleus": _target_error(samples, first, target),
        "glide": _target_error(samples, second, glide),
    }


def _consonants(segments: list[dict]) -> list[dict]:
    result = []
    for role, nominal, factors in (("on", ON, ON_CLUSTER), ("off", OFF, OFF_CLUSTER)):
        cluster = [segment for segment in segments if segment["role"] == role]
        for segment in cluster:
            phone = segment["ph"]
            duration = (segment["t1"] - segment["t0"]) * 1000
            floor = (
                nominal[phone] * factors[min(3, len(cluster))] * CONSONANT_FLOOR * 1000
            )
            result.append(
                {
                    "ph": phone,
                    "role": role,
                    "duration_ms": round(duration, 1),
                    "floor_ms": round(floor, 1),
                }
            )
    return result


def measure(perf: dict, score: dict, shapes: dict) -> list[dict]:
    """Return measurements and provisional timing flags in score syllable order."""
    by_line = defaultdict(list)
    by_syllable = defaultdict(list)
    for segment in perf["segs"]:
        li, si = segment["line"], segment["syl"]
        by_line[li].append(dict(segment))
        by_syllable[li, si].append(segment)
    rows = []
    for line in score["lines"]:
        li = line["i"]
        segments = by_line[li]
        trajectory = gest.Score(segments, perf, shapes)
        for i, nucleus in enumerate(segments):
            if nucleus["role"] != "nuc":
                continue
            si = nucleus["syl"]
            open_ms, error = _vowel(trajectory, segments, i)
            consonants = _consonants(by_syllable[li, si])
            flags = []
            if open_ms < MIN_OPEN_MS:
                flags.append("open-time")
            if any(
                value is not None and value > MAX_TARGET_ERROR
                for value in error.values()
            ):
                flags.append("vowel-target")
            if any(c["duration_ms"] < c["floor_ms"] for c in consonants):
                flags.append("consonant-floor")
            rows.append(
                {
                    "line": li,
                    "syl": si,
                    "word": line["syl"][si]["word"],
                    "ph": nucleus["ph"],
                    "open_ms": open_ms,
                    "target_error": error,
                    "consonants": consonants,
                    "flags": flags,
                }
            )
    return rows


def main(argv: list[str] | None = None) -> None:
    """Read a build's plan and fitted shapes and write feasibility.json beside them."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "build",
        type=Path,
        help="directory with the vocal plan and fitted singer shapes",
    )
    args = parser.parse_args(argv)
    build = args.build
    perf = json.loads((build / "perf.json").read_text())
    score = json.loads((build / "score.json").read_text())
    shapes = json.loads((build / score["singer"] / "shapes.json").read_text())
    rows = measure(perf, score, shapes)
    (build / "feasibility.json").write_text(json.dumps(rows, indent=2) + "\n")
