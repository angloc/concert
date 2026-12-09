"""Render a short arrangement through the same band interface as the full build."""

import json
import wave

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
                "kind": "cello",
                "players": 2,
                "notes": [{"t": 0.25, "d": 0.2, "m": 67, "dyn": (0.3, 0.5, 0.3)}],
                "gain": 0.6,
            }
        ],
        whistle=[
            [
                {"t": 0.25, "d": 0.22, "m": 67, "b": 0.5, "slide": -80, "cut": 2},
                {"t": 0.47, "d": 0.18, "m": 69, "b": (0.4, 0.6, 0.3), "tongue": False},
            ]
        ],
        drones=[
            {
                "t0": 0,
                "t1": 0.35,
                "seed": 3,
                "shape": ((0, 0.8), (0.35, 0)),
                "peak": 1,
                "notes": [(51, 1)],
            }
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
    assert events["whistle"] == [[0.25, 0.22, 67], [0.47, 0.18, 69]]
    assert events["footfalls"] == [0.3]
    assert events["harp"] == [[0.05, 60, 0.5, "harm"], [0.25, 60, 0.5, "pluck"]]
