"""Play instrumental notation through the shared production clock."""

import json
from pathlib import Path

import pytest

from concert import ROOT
from concert.band import arrange
from concert.performance.production import Production


def test_plays_written_dynamics_roll_and_harmonic_on_the_shared_clock(tmp_path):
    (tmp_path / "harp.abc").write_text(
        'X:1\nT:Part\nM:3/4\nL:1/4\nV:H name="Harp"\nK:C\n'
        "[V:H]\n!p!!arpeggio![CE] !f!!harmonic!G z |\n"
    )
    (tmp_path / "performance.json").write_text(
        json.dumps(
            {
                "players": {
                    "Harp": {
                        "lay_back": 0.02,
                        "roll_spread": 0.1,
                        "overrides": {"1:1:67": {"ring": 0.5}},
                    }
                }
            }
        )
    )
    production = Production(
        tmp_path,
        {
            "arrangement": "harp.abc",
            "performance": "performance.json",
            "instruments": {
                "Harp": str(Path(ROOT, "instruments/lever-harp/model.json"))
            },
        },
    )
    performed = {
        "total": 5.0,
        "lines": [],
        "tempo": {"positions": [0, 6], "times": [0, 3]},
    }
    band = arrange.from_score(performed, production=production)
    low, high, harmonic = band.harp
    assert [low[1], high[1], harmonic[1]] == [60, 64, 67]
    assert [low[0], high[0], harmonic[0]] == pytest.approx([0.02, 0.12, 1.02])
    assert harmonic[2] > high[2]
    assert harmonic[3:] == ("harm", 0.5)
    assert band.overrides == {"Harp": 1}


def test_second_production_plays_during_the_instrumental_passage(tmp_path, plan_shapes):
    from concert.performance import perform

    path = Path(ROOT, "songs/row-home/production.json")
    plan_shapes(tmp_path, "baritone")
    perform.main(["--production", str(path), "--out", str(tmp_path)])
    played = json.loads((tmp_path / "score.json").read_text())
    timeline = json.loads((tmp_path / "production-timeline.json").read_text())
    production = Production.load(path)
    band = arrange.from_score(played, production=production)

    assert played["singer"] == "baritone"
    assert band.duration == timeline["duration"] == 10
    assert timeline["cues"]["second-row"] == timeline["words"][1]["t0"]
    assert timeline["cues"]["interlude"] == pytest.approx(4)
    assert any(4 < onset < 6 for onset, *_ in band.harp)
    assert band.overrides == {"Harp": 0}
