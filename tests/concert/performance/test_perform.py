"""The score-to-performance interface with connected speech and timing options."""

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

from concert import ROOT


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


def test_shared_timeline_tracks_tempo_and_performed_word_occurrences():
    from concert.band import arrange
    from concert.performance import perform, score

    def resolve(bpm, late=None):
        written = score.build(bpm=bpm)
        sung = perform.linger(written, late=late)
        segments = perform.segments(sung)
        cues = json.loads(Path(ROOT, "songs", "danny-boy", "cues.json").read_text())
        cues |= {
            "downbeat": {"beat": [0, 3]},
            "first": {"word": "the", "occurrence": 1, "edge": "onset"},
            "second": {"word": "the", "occurrence": 2, "edge": "end"},
            "fixed": {"elapsed": 4.0},
        }
        timeline = perform.production_timeline(written, segments, cues)
        return timeline, written, arrange.from_score(written)

    original, written, band = resolve(69)
    slower, slow_score, slow_band = resolve(60)
    delayed, _, _ = resolve(69, {(0, "the", 0): 0.1})

    assert original["origin"] == 0
    assert original["duration"] == written["total"] == band.duration
    assert slower["duration"] > original["duration"]
    assert slower["cues"]["fixed"] == original["cues"]["fixed"] == 4
    assert slower["cues"]["downbeat"] > original["cues"]["downbeat"]
    assert round(original["cues"]["downbeat"], 4) == written["lines"][0]["syl"][3]["t"]
    assert round(slower["cues"]["downbeat"], 4) == slow_score["lines"][0]["syl"][3]["t"]
    assert slow_band.harp[26][0] - band.harp[26][0] == pytest.approx(
        slower["cues"]["downbeat"] - original["cues"]["downbeat"], abs=0.0001
    )
    for cue in ("interlude", "outro", "ghost-line", "fade-start", "fade-end"):
        assert slower["cues"][cue] == pytest.approx(original["cues"][cue] * 69 / 60)
    assert slow_band.harp[0][0] > band.harp[0][0]
    assert slow_band.whistle[0][0]["t"] > band.whistle[0][0]["t"]
    assert slow_band.whistle[1][0]["t"] > band.whistle[1][0]["t"]
    assert delayed["cues"]["downbeat"] == original["cues"]["downbeat"]
    assert delayed["cues"]["first"] > original["cues"]["first"]
    assert delayed["cues"]["second"] == original["cues"]["second"]
    first, second, *_ = [word for word in original["words"] if word["w"] == "the"]
    assert original["cues"]["first"] == first["t0"]
    assert original["cues"]["second"] == second["t1"]
    assert original["cues"]["second"] > original["cues"]["first"]
