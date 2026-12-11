"""Render a short arrangement through the same band interface as the full build."""

import json
import wave
from pathlib import Path

import pytest

from concert import ROOT
from concert.band import arrange, render
from concert.band.dsp import SR
from concert.performance.production import Production
from concert.performance.score import build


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


def test_bow_register_voicing_changes_only_the_upper_note(tmp_path):
    """Apply the profile above its threshold and preserve the earlier low note."""
    phrase = {
        "part": "S",
        "kind": "cello",
        "players": 1,
        "notes": [
            {"t": 0.15, "d": 0.25, "m": 36, "dyn": (0.3, 0.5, 0.3)},
            {"t": 1.0, "d": 0.25, "m": 67, "dyn": (0.3, 0.5, 0.3)},
        ],
        "gain": 0.6,
    }
    arrangement = arrange.Arrangement(
        duration=1.8,
        score_lines=[],
        strings=[phrase],
        harp=[],
        whistle=[],
        drones=[],
        feet=[],
    )
    register_voicing = {
        "start_hz": 110,
        "width_hz": 86,
        "distance_reduction": 0.34,
        "brightness_boost": 1.25,
    }
    render.render(arrangement, tmp_path, shift=0, stems=("strings",), stem_name="plain")
    phrase["bow"] = {"register_voicing": register_voicing}
    render.render(
        arrangement, tmp_path, shift=0, stems=("strings",), stem_name="voiced"
    )
    with (
        wave.open(str(tmp_path / "stem_plain.wav"), "rb") as plain,
        wave.open(str(tmp_path / "stem_voiced.wav"), "rb") as voiced,
    ):
        assert plain.readframes(SR // 2) == voiced.readframes(SR // 2)
        assert plain.readframes(plain.getnframes()) != voiced.readframes(
            voiced.getnframes()
        )


def test_band_command_reads_the_saved_score_and_selects_one_stem(
    tmp_path, monkeypatch, capsys
):
    """Check the stage command without repeating instrument synthesis."""
    source = Path(ROOT, "songs/row-home/production.json")
    production = Production.load(source)
    score = build(production=production)
    score["production"] = str(source)
    output = tmp_path / "build"
    output.mkdir()
    (output / "score.json").write_text(json.dumps(score))
    monkeypatch.setattr(render, "ROOT", tmp_path)
    reproduced = []

    def emit(arrangement, directory, *, shift, stems):
        assert directory == output
        assert shift == production.audio["transpose"]
        assert stems == ("harp",)
        reproduced.extend(arrangement.harp)

    monkeypatch.setattr(render, "render", emit)
    render.main(["harp"])
    assert reproduced
    with pytest.raises(SystemExit, match="2"):
        render.main(["missing"])
    assert "Unknown stems: missing" in capsys.readouterr().err
