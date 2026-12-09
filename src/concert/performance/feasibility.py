"""Measure timing pressure and vowel target attainment before synthesis."""

import argparse
import json
import math
import sys
from collections import defaultdict
from pathlib import Path

from concert.performance.perform import OFF, OFF_CLUSTER, ON, ON_CLUSTER
from concert.voice import gest
from concert.voice.fit import SC
from concert.voice.shapes import build_path

OPEN_DIAMETER_CM = 1.0
MIN_OPEN_MS = 50
CONSONANT_FLOOR = 0.70
MAX_TARGET_ERROR = 0.35
CONSTRICTIONS = ("cTT", "cTD", "cLI", "cLD")
VowelCache = dict[tuple, tuple[int, dict]]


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


def _vowel(
    trajectory: gest.Score, segments: list[dict], i: int, cache: VowelCache | None
) -> tuple[int, dict]:
    nucleus = segments[i]
    start, end = nucleus["t0"], nucleus["t1"]
    following = segments[i + 1] if i + 1 < len(segments) else None
    target, glide = gest.vowel_targets(trajectory.sh, nucleus, following, None)
    count = round((end - start) * 1000)
    tracks = (*gest.BODY, *CONSTRICTIONS)
    key = None
    if cache is not None and count > 0:
        first, last = start + 0.5 / 1000, start + (count - 0.5) / 1000
        key = (
            start,
            end,
            tuple(target[k] for k in gest.BODY),
            None if glide is None else tuple(glide[k] for k in gest.BODY),
            tuple(trajectory.T[k].window_key(first, last) for k in tracks),
        )
        if key in cache:
            opened, errors = cache[key]
            return opened, errors.copy()
    times = [start + (j + 0.5) / 1000 for j in range(count)]
    samples = {k: trajectory.T[k].sample(times) for k in tracks}
    open_at = [
        j
        for j in range(len(times))
        if min(samples[k][j] for k in CONSTRICTIONS) >= OPEN_DIAMETER_CM
    ]
    if glide is None:
        errors = {"nucleus": _target_error(samples, open_at, target)}
    else:
        middle = (start + end) / 2
        first = [j for j in open_at if times[j] < middle]
        second = [j for j in open_at if times[j] >= middle]
        errors = {
            "nucleus": _target_error(samples, first, target),
            "glide": _target_error(samples, second, glide),
        }
    if key is not None and cache is not None:
        cache[key] = len(open_at), errors.copy()
    return len(open_at), errors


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


def shortfalls(row: dict) -> dict[str, float]:
    """Express each flagged deficit in units of its threshold."""
    sustained = row.get("carrier_ms", row["open_ms"])
    time_flag = "carrier-time" if "carrier_ms" in row else "open-time"
    duration = max(0, MIN_OPEN_MS - sustained) / MIN_OPEN_MS
    target = sum(
        max(0, value - MAX_TARGET_ERROR) / MAX_TARGET_ERROR
        for value in row["target_error"].values()
        if value is not None
    )
    consonants = sum(
        max(0, item["floor_ms"] - item["duration_ms"]) / item["floor_ms"]
        for item in row["consonants"]
    )
    measured = {
        time_flag: duration,
        "vowel-target": target,
        "consonant-floor": consonants,
    }
    return {flag: measured[flag] for flag in row["flags"]}


def measure(
    perf: dict, score: dict, shapes: dict, *, vowel_cache: VowelCache | None = None
) -> list[dict]:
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
        nuclei = [(i, g) for i, g in enumerate(segments) if g["role"] == "nuc"]
        for i, nucleus in sorted(nuclei, key=lambda item: item[1]["syl"]):
            si = nucleus["syl"]
            syllable = by_syllable[li, si]
            carrier_ms = None
            if nucleus.get("syllabic"):
                carrier = next(g for g in syllable if g["role"] == "off")
                carrier_ms = max(0, round(1000 * (carrier["t1"] - carrier["t0"])))
                open_ms, error = None, {}
            else:
                open_ms, error = _vowel(trajectory, segments, i, vowel_cache)
            consonants = _consonants(syllable)
            flags = []
            if carrier_ms is not None and carrier_ms < MIN_OPEN_MS:
                flags.append("carrier-time")
            if open_ms is not None and open_ms < MIN_OPEN_MS:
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
                    **({"carrier_ms": carrier_ms} if carrier_ms is not None else {}),
                }
            )
    return rows


def report_shortfalls(
    rows: list[dict], search: dict[int, dict[int, dict]], build: Path, *, strict: bool
) -> bool:
    """Write unresolved syllables and print their ranked remedies before synthesis."""
    report = []
    severity = "error" if strict else "warning"
    for row in rows:
        deficits = shortfalls(row)
        if not deficits:
            continue
        line, syl = row["line"], row["syl"]
        diagnostic = search.get(line, {}).get(syl, {})
        remedies = [
            *diagnostic.get("remedies", []),
            {
                "rule": "change-timing",
                "what": "Review the note or phrase timing and run preflight again",
                "requires_consent": True,
            },
        ]
        reason = (
            "The search found no further permitted improvement"
            if line in search
            else "Compromise search is disabled"
        )
        report.append(
            row
            | {
                "deficits": deficits,
                "attempts": diagnostic.get("attempts", []),
                "reason": reason,
                "remedies": remedies,
            }
        )
        flags = ", ".join(
            f"{flag} ({value:.0%} of threshold)" for flag, value in deficits.items()
        )
        ranked = ", ".join(
            f"{item['rule']} ({item['source']}, cost {item['cost']:g})"
            if "cost" in item
            else item["rule"]
            for item in remedies
        )
        print(
            f"Preflight {severity}, line {line + 1}, syllable {syl + 1}, "
            f"{row['word']!r} [{row['ph']}]: {flags}. {reason}. "
            f"Remedies requiring consent: {ranked}.",
            file=sys.stderr,
        )
    path = build / "plan-check.json"
    path.write_text(json.dumps(report, indent=2) + "\n")
    if report:
        print(f"Preflight details: {path}", file=sys.stderr)
    return bool(report)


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
    shapes = json.loads(build_path(build, score["singer"]).read_text())
    rows = measure(perf, score, shapes)
    (build / "feasibility.json").write_text(json.dumps(rows, indent=2) + "\n")
