"""The score-to-performance interface with connected speech and timing options."""

import json
import os
import subprocess
import sys


def test_connected_speech_retains_a_nucleus_per_score_syllable(tmp_path):
    generate = """
import json
from concert.performance import perform, score

sc = perform.linger(score.build())
segs = perform.segments(sc)
tr = perform.tracks(sc, segs)
print(json.dumps({
    "syllables": [len(line["syl"]) for line in sc["lines"]],
    "nuclei": [[g["line"], g["syl"], g["t0"], g["t1"]] for g in segs if g["role"] == "nuc"],
    "reductions": perform.REDLOG,
    "has_pitch": max(tr["f0"]) > 300,
}))
"""
    settings = {
        "reduce": True,
        "keepcons": True,
        "comma": True,
        "cons": True,
        "finallen": 2,
        "pitch": True,
        "level": True,
    }
    result = subprocess.run(
        [sys.executable, "-c", generate],
        cwd=tmp_path,
        env=dict(os.environ, BIDE_LEGATO=json.dumps(settings)),
        check=True,
        capture_output=True,
        text=True,
    )
    performance = json.loads(result.stdout)
    assert performance["has_pitch"]
    assert performance["reductions"]
    assert [(line, syl) for line, syl, _, _ in performance["nuclei"]] == [
        (line, syl)
        for line, count in enumerate(performance["syllables"])
        for syl in range(count)
    ]
    assert all(end > start for _, _, start, end in performance["nuclei"])


def test_peace_has_a_short_catch_breath_before_until():
    from concert.performance import perform, score

    sc = perform.linger(score.build())
    segs = perform.segments(sc)
    line = sc["lines"][15]
    peace = next(
        i for i, syllable in enumerate(line["syl"]) if syllable["word"] == "peace"
    )
    coda = next(
        g
        for g in segs
        if g["line"] == line["i"] and g["syl"] == peace and g["role"] == "off"
    )
    onset = next(g for g in segs if g["line"] == line["i"] and g["syl"] == peace + 1)
    assert 0.15 <= onset["t0"] - coda["t1"] <= 0.18
    assert any(
        b["line"] == line["i"] and coda["t1"] < b["t0"] < b["t1"] < onset["t0"]
        for b in perform.breaths(sc, segs)
    )
