"""Render a short arrangement through the same band interface as the full build."""

import json
import wave

import pytest

from concert.band import arrange, render
from concert.band.dsp import SR


def test_render_short_arrangement(tmp_path):
    arrangement = arrange.Arrangement(
        duration=0.8,
        score_lines=[],
        harp=[(0.05, 60, 0.5, "harm", 0.18), (0.25, 60, 0.5, "pluck", 0.2)],
        strings=[
            {
                "part": "S",
                "kind": "violin",
                "players": 2,
                "notes": [{"t": 0.25, "d": 0.2, "m": 67, "dyn": (0.3, 0.5, 0.3)}],
                "gain": 0.6,
            }
        ],
        whistle=[[{"t": 0.25, "d": 0.22, "m": 67, "b": (0.4, 0.6, 0.3)}]],
        drones=[
            {"t0": 0, "t1": 0.35, "seed": 3, "shape": ((0, 0.8), (0.35, 0)), "peak": 1}
        ],
        feet=[(0.3, 0.5)],
    )
    render.render(arrangement, tmp_path, shift=2)

    for name in ("harp", "strings", "whistle", "other"):
        with wave.open(str(tmp_path / f"stem_{name}.wav"), "rb") as stem:
            assert (stem.getnchannels(), stem.getframerate(), stem.getnframes()) == (
                2,
                SR,
                int(arrangement.duration * SR),
            )
            assert any(stem.readframes(stem.getnframes()))
    events = json.loads((tmp_path / "events.json").read_text())
    assert events["whistle"] == [[0.25, 0.22, 67]]
    assert events["footfalls"] == [0.3]
    assert events["harp"] == [[0.05, 60, 0.5, "harm"], [0.25, 60, 0.5, "pluck"]]


def test_danny_boy_arrangement_follows_the_supplied_score():
    from concert.performance import score

    original = score.build()
    shifted = score.build()
    for line in shifted["lines"]:
        line["t1"] += 1
        for syllable in line["syl"]:
            for note in syllable["notes"]:
                note["t"] += 1

    first = arrange.from_score(original)
    second = arrange.from_score(shifted)
    assert first.harp[:26] == second.harp[:26]
    assert [t for t, _ in second.feet] == pytest.approx([t + 1 for t, _ in first.feet])
    assert arrange.from_score(original) == first
